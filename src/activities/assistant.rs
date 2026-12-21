//! assistant.rs — the island's thin client for the assistant engine.
//!
//! The engine is a separate process (`Assistant.Host.exe`) reached over the
//! local named pipe `\\.\pipe\DynamicAssistant.v1`; the wire contract is
//! `../windows-assistant/docs/ipc-contract.md` (read-only from here). The
//! island never links engine code: it writes one UTF-8 JSON object per line
//! and parses the lines the engine writes back.
//!
//! Two threads per connection (decision: `docs/assistant-decisions.md`): one
//! thread cannot block in `ReadFile` and in `recv()` at the same time without
//! polling, so the reader owns the pipe reads and posts [`WM_APP_ASSISTANT`],
//! while a writer thread drains the outbound queue. The `HANDLE` sits in an
//! [`Arc`] closed by whichever thread finishes last, so it is never closed
//! underneath a blocking call.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, HANDLE, HWND, LPARAM, WIN32_ERROR,
    WPARAM,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_ATTRIBUTE_NORMAL, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ,
    FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Threading::{
    CreateEventW, ResetEvent, WaitForSingleObject, CREATE_NO_WINDOW, INFINITE,
};
use windows::Win32::System::Time::SystemTimeToTzSpecificLocalTime;
use windows::Win32::System::IO::{GetOverlappedResult, OVERLAPPED};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::json::{self, Json};
use crate::log;
use crate::settings;

/// Posted to the island window whenever the worker has events to drain.
pub const WM_APP_ASSISTANT: u32 = WM_APP + 56;

/// The engine's pipe (contract §"Pipe"). Local only, current user only.
pub const PIPE_NAME: &str = "\\\\.\\pipe\\DynamicAssistant.v1";

/// The host's file name, exactly as the contract names it.
const ENGINE_EXE: &str = "Assistant.Host.exe";

/// One `ReadFile` call — as large as the contract's pipe buffers.
const READ_CHUNK: usize = 64 * 1024;
/// A line longer than this is not a message we will ever understand; stop
/// reading rather than grow without bound.
const MAX_LINE: usize = 256 * 1024;

/// How hard to try to reach the engine. Production is the brief's cadence
/// (five tries, at least a second apart); tests inject their own so a missing
/// engine does not cost them five seconds.
#[derive(Clone, Copy)]
struct Policy {
    attempts: u32,
    backoff: Duration,
}

const PRODUCTION: Policy = Policy {
    attempts: 5,
    backoff: Duration::from_secs(1),
};

/// Where the host executable comes from.
enum Host {
    /// `assistantHost` in settings.json, then `TASKBAR_ISLAND_ASSISTANT_HOST`,
    /// then `Assistant.Host.exe` beside the island (production).
    Discover,
    /// Exactly what a test says. `None` means "this machine has no engine".
    // Constructed only by tests; production goes through `Discover`.
    #[allow(dead_code)]
    Fixed(Option<PathBuf>),
}

/// Everything one connection attempt needs. Production fills it in once; a
/// test swaps the pipe name and turns discovery off.
struct Config {
    pipe: String,
    host: Host,
    policy: Policy,
}

// ---------------------------------------------------------------------------
// The wire
// ---------------------------------------------------------------------------

/// The six pill states the engine can report (contract §"Engine → client").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineState {
    Idle,
    Listening,
    Thinking,
    Working,
    Done,
    Error,
}

impl EngineState {
    fn parse(value: &str) -> Option<EngineState> {
        match value {
            "idle" => Some(EngineState::Idle),
            "listening" => Some(EngineState::Listening),
            "thinking" => Some(EngineState::Thinking),
            "working" => Some(EngineState::Working),
            "done" => Some(EngineState::Done),
            "error" => Some(EngineState::Error),
            _ => None,
        }
    }

    /// The contract's spelling, for the log.
    pub fn as_str(self) -> &'static str {
        match self {
            EngineState::Idle => "idle",
            EngineState::Listening => "listening",
            EngineState::Thinking => "thinking",
            EngineState::Working => "working",
            EngineState::Done => "done",
            EngineState::Error => "error",
        }
    }

    /// Step 5.4: what the compact pill shows for this state (design: rest
    /// with "Ask your PC", a wave while the engine works, a green check on
    /// done). Pure, so the whole state -> picture rule is unit-testable.
    pub fn pill_spec(self) -> PillSpec {
        match self {
            EngineState::Idle => PillSpec::REST,
            EngineState::Listening => PillSpec {
                value: "Listening",
                wave: true,
                claims: true,
                done: false,
                failed: false,
            },
            EngineState::Thinking => PillSpec {
                value: "Thinking",
                wave: true,
                claims: true,
                done: false,
                failed: false,
            },
            EngineState::Working => PillSpec {
                value: "Working",
                wave: true,
                claims: true,
                done: false,
                failed: false,
            },
            EngineState::Done => PillSpec {
                value: "Done",
                wave: false,
                claims: true,
                done: true,
                failed: false,
            },
            EngineState::Error => PillSpec {
                value: "Failed",
                wave: false,
                claims: true,
                done: false,
                failed: true,
            },
        }
    }
}

/// One picture the assistant pill can be in. `None` (never connected) and
/// `Idle` are the same rest state, so the pill costs nothing at rest: it only
/// competes for the pill slot when the engine is actually doing something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PillSpec {
    /// Right-aligned value text (`""` keeps the label alone).
    pub value: &'static str,
    /// A travelling wave runs under the words.
    pub wave: bool,
    /// The pill claims a slot in `state::pill_priority`.
    pub claims: bool,
    /// Green check tile instead of the assistant glyph.
    pub done: bool,
    /// Amber tile: the turn failed.
    pub failed: bool,
}

impl PillSpec {
    /// The resting pill: no claim, no wave, "Ask your PC".
    pub const REST: PillSpec = PillSpec {
        value: "Ask your PC",
        wave: false,
        claims: false,
        done: false,
        failed: false,
    };
}

/// The pill for an engine state that may not exist yet (no connection).
pub fn pill_spec_of(state: Option<EngineState>) -> PillSpec {
    state.map_or(PillSpec::REST, EngineState::pill_spec)
}

/// What a recent-command row's button does (Step 5.5).
///
/// `Undo` is offered only for the action-log id the engine itself handed us
/// in `done.undo` — the contract says nothing else about undoability, so any
/// older row honestly offers `Again` (the same sentence, sent again) rather
/// than a button that would answer `not_undoable`. `Open`/`View` from the
/// mock cannot be honest yet: a history item carries no file path and no
/// capture, so they are a contract request, not a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowAction {
    Undo,
    Again,
}

/// The action for one history row: the live undo handle wins, everything
/// else repeats. Pure, so the whole rule is unit-testable.
pub fn row_action(item: &HistoryItem, undo_handle: Option<&str>) -> RowAction {
    if undo_handle.is_some_and(|handle| handle == item.id) {
        RowAction::Undo
    } else {
        RowAction::Again
    }
}

/// One history row's time column, `HH:MM` on this machine's clock.
///
/// The engine stamps rows with the `u` format (`2026-12-21 18:10:00Z` =
/// UTC); showing UTC on a taskbar in IST would be a lie, so the timestamp is
/// converted with the local time zone before it is formatted. Anything that
/// does not parse shows an honest `--:--` rather than a guessed time.
pub fn row_time(time: &str) -> String {
    match parse_u_time(time) {
        Some((y, mo, d, h, min)) => local_hhmm(y, mo, d, h, min).unwrap_or_else(|| "--:--".into()),
        None => "--:--".into(),
    }
}

/// Parse the engine's `"u"` timestamp (`YYYY-MM-DD HH:MM:SSZ`) into its
/// parts. Strict on shape and range: a changed wire format must fall back to
/// `--:--`, never render garbage in the time column.
fn parse_u_time(time: &str) -> Option<(i32, u32, u32, u32, u32)> {
    let bytes = time.as_bytes();
    if bytes.len() < 16
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b' '
        || bytes[13] != b':'
    {
        return None;
    }
    let num = |range: std::ops::Range<usize>| time.get(range)?.parse::<u32>().ok();
    let year = num(0..4)? as i32;
    let month = num(5..7)?;
    let day = num(8..10)?;
    let hour = num(11..13)?;
    let min = num(14..16)?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || min > 59 {
        return None;
    }
    Some((year, month, day, hour, min))
}

/// UTC parts -> `HH:MM` on the local clock. `SystemTimeToTzSpecificLocalTime`
/// with no `TIME_ZONE_INFORMATION` uses this machine's zone; a failure (a
/// broken zone, a rejected `SYSTEMTIME`) returns `None` so the caller can
/// show `--:--` instead of the wrong hour.
fn local_hhmm(year: i32, month: u32, day: u32, hour: u32, min: u32) -> Option<String> {
    use windows::Win32::Foundation::SYSTEMTIME;
    let utc = SYSTEMTIME {
        wYear: year as u16,
        wMonth: month as u16,
        wDay: day as u16,
        wDayOfWeek: 0, // ignored as input; the zone conversion recomputes it
        wHour: hour as u16,
        wMinute: min as u16,
        wSecond: 0,
        wMilliseconds: 0,
    };
    let mut local = SYSTEMTIME {
        wYear: 0,
        wMonth: 0,
        wDay: 0,
        wDayOfWeek: 0,
        wHour: 0,
        wMinute: 0,
        wSecond: 0,
        wMilliseconds: 0,
    };
    // SAFETY: plain by-value structs; no pointers escape the call.
    unsafe { SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).ok()? };
    Some(format!("{:02}:{:02}", local.wHour, local.wMinute))
}

/// One row of a `choose` list.
#[derive(Debug, Clone, PartialEq)]
pub struct ChoiceItem {
    pub number: i32,
    pub title: String,
    pub subtitle: Option<String>,
    pub kind: String,
}

/// One action-log row from a `history` reply.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryItem {
    pub id: String,
    pub time: String,
    pub utterance: String,
    pub tool: String,
    pub text: String,
    pub status: String,
    pub category: String,
}

/// Everything the engine can tell the island, plus the two connection
/// outcomes the island has to react to.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The `ready` greeting: the handshake is complete and we may write.
    Ready,
    /// `state`: what the pill should be showing.
    State(EngineState),
    /// `say`: a short interim utterance.
    Say { text: String, cloud: bool },
    /// `done`: the turn finished; `undo` is the action-log id when undoable.
    Done {
        id: String,
        text: String,
        undo: Option<String>,
    },
    /// `error`: the turn failed; `next` always says what to do instead.
    Error {
        id: String,
        code: String,
        text: String,
        next: String,
    },
    /// `choose`: a numbered list waiting for a `choice` reply.
    Choose { id: String, items: Vec<ChoiceItem> },
    /// `confirm.request`: a summary waiting for a `confirm` reply.
    Confirm {
        id: String,
        summary: String,
        items: Vec<String>,
    },
    /// `history`: the reply to `history.get`.
    History(Vec<HistoryItem>),
    /// The pipe broke or the engine exited.
    Disconnected,
    /// No engine could be reached; the island offers a click to retry.
    EngineNotFound,
}

fn text_of(value: &Json, key: &str) -> String {
    value
        .get(key)
        .and_then(Json::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn opt_text_of(value: &Json, key: &str) -> Option<String> {
    value.get(key).and_then(Json::as_str).map(str::to_owned)
}

impl Event {
    /// Parse one engine line. `None` for a line that is not JSON, carries no
    /// `type`, or names a type this build does not know — an unknown line
    /// must never break the island.
    fn from_line(line: &str) -> Option<Event> {
        let value = json::parse(line).ok()?;
        let kind = value.get("type")?.as_str()?;
        let id = value
            .get("id")
            .and_then(Json::as_str)
            .unwrap_or_default()
            .to_owned();
        match kind {
            "ready" => Some(Event::Ready),
            "state" => Some(Event::State(EngineState::parse(
                value.get("state")?.as_str()?,
            )?)),
            "say" => Some(Event::Say {
                text: text_of(&value, "text"),
                cloud: value.get("cloud").and_then(Json::as_bool).unwrap_or(false),
            }),
            "done" => Some(Event::Done {
                id,
                text: text_of(&value, "text"),
                undo: opt_text_of(&value, "undo"),
            }),
            "error" => Some(Event::Error {
                id,
                code: text_of(&value, "code"),
                text: text_of(&value, "text"),
                next: text_of(&value, "next"),
            }),
            "choose" => {
                let items = value
                    .get("items")
                    .and_then(Json::as_array)
                    .unwrap_or_default()
                    .iter()
                    .map(|item| ChoiceItem {
                        number: item.get("number").and_then(Json::as_i32).unwrap_or(0),
                        title: text_of(item, "title"),
                        subtitle: opt_text_of(item, "subtitle"),
                        kind: text_of(item, "kind"),
                    })
                    .collect();
                Some(Event::Choose { id, items })
            }
            "confirm.request" => {
                let items = value
                    .get("items")
                    .and_then(Json::as_array)
                    .unwrap_or_default()
                    .iter()
                    .map(|item| item.as_str().unwrap_or_default().to_owned())
                    .collect();
                Some(Event::Confirm {
                    id,
                    summary: text_of(&value, "summary"),
                    items,
                })
            }
            "history" => {
                let items = value
                    .get("items")
                    .and_then(Json::as_array)
                    .unwrap_or_default()
                    .iter()
                    .map(|item| HistoryItem {
                        id: text_of(item, "id"),
                        time: text_of(item, "time"),
                        utterance: text_of(item, "utterance"),
                        tool: text_of(item, "tool"),
                        text: text_of(item, "text"),
                        status: text_of(item, "status"),
                        category: text_of(item, "category"),
                    })
                    .collect();
                Some(Event::History(items))
            }
            _ => None,
        }
    }
}

/// Island → engine. The card (Step 5.5) builds these; the handshake builds
/// [`Outbound::Hello`]. The writer thread turns them into lines.
#[allow(dead_code)] // every variant but `Hello` is built by the card in Step 5.5
#[derive(Debug, Clone, PartialEq)]
pub enum Outbound {
    Hello,
    Submit {
        id: String,
        text: String,
        source: String,
    },
    Confirm {
        id: String,
        approve: bool,
    },
    Choice {
        id: String,
        number: i32,
    },
    Cancel {
        id: String,
    },
    Undo {
        id: String,
        action_id: String,
    },
    HistoryGet {
        filter: String,
        limit: i32,
    },
    HistoryClear,
    HistoryPause {
        on: bool,
    },
    SettingsSet {
        offline_only: bool,
    },
}

impl Outbound {
    fn kind(&self) -> &'static str {
        match self {
            Outbound::Hello => "hello",
            Outbound::Submit { .. } => "submit",
            Outbound::Confirm { .. } => "confirm",
            Outbound::Choice { .. } => "choice",
            Outbound::Cancel { .. } => "cancel",
            Outbound::Undo { .. } => "undo",
            Outbound::HistoryGet { .. } => "history.get",
            Outbound::HistoryClear => "history.clear",
            Outbound::HistoryPause { .. } => "history.pause",
            Outbound::SettingsSet { .. } => "settings.set",
        }
    }

    /// One contract line: `type` first (System.Text.Json's polymorphic reader
    /// wants it there), then `v`, then the payload.
    fn to_line(&self) -> String {
        let mut fields: Vec<(String, Json)> = vec![
            ("type".to_owned(), Json::Str(self.kind().to_owned())),
            ("v".to_owned(), Json::Num(1.0)),
        ];
        match self {
            Outbound::Hello | Outbound::HistoryClear => {}
            Outbound::Submit { id, text, source } => {
                fields.push(("id".to_owned(), Json::Str(id.clone())));
                fields.push(("text".to_owned(), Json::Str(text.clone())));
                fields.push(("source".to_owned(), Json::Str(source.clone())));
            }
            Outbound::Confirm { id, approve } => {
                fields.push(("id".to_owned(), Json::Str(id.clone())));
                fields.push(("approve".to_owned(), Json::Bool(*approve)));
            }
            Outbound::Choice { id, number } => {
                fields.push(("id".to_owned(), Json::Str(id.clone())));
                fields.push(("number".to_owned(), Json::Num(*number as f64)));
            }
            Outbound::Cancel { id } => {
                fields.push(("id".to_owned(), Json::Str(id.clone())));
            }
            Outbound::Undo { id, action_id } => {
                fields.push(("id".to_owned(), Json::Str(id.clone())));
                fields.push(("actionId".to_owned(), Json::Str(action_id.clone())));
            }
            Outbound::HistoryGet { filter, limit } => {
                fields.push(("filter".to_owned(), Json::Str(filter.clone())));
                fields.push(("limit".to_owned(), Json::Num(*limit as f64)));
            }
            Outbound::HistoryPause { on } => {
                fields.push(("on".to_owned(), Json::Bool(*on)));
            }
            Outbound::SettingsSet { offline_only } => {
                fields.push(("offlineOnly".to_owned(), Json::Bool(*offline_only)));
            }
        }
        json::to_string(&Json::Obj(fields))
    }
}

// ---------------------------------------------------------------------------
// The pipe
// ---------------------------------------------------------------------------

/// The island's end of the engine pipe, opened `FILE_FLAG_OVERLAPPED`.
///
/// Not a style choice: a *synchronous* handle serializes `ReadFile` and
/// `WriteFile`, so a reader blocked waiting for engine output would freeze
/// every write behind it and deadlock the pair (measured on this machine —
/// `tests::synchronous_pipe_io_serializes_read_and_write`). With overlapped
/// I/O both operations can be pending at once; each direction therefore gets
/// its own manual-reset event, which only its own thread ever waits on.
///
/// The reader and the writer each hold one [`Arc`], so the three handles
/// close only once both are done — never underneath a blocking call.
struct Pipe {
    handle: HANDLE,
    read_event: HANDLE,
    write_event: HANDLE,
}

impl Pipe {
    /// The client's end: `CreateFileW` against the engine's pipe, plus one
    /// completion event per direction. The Win32 code comes back so the
    /// caller can log why it failed.
    fn open(name: &str) -> Result<Pipe, WIN32_ERROR> {
        let wide = wide(name);
        // SAFETY: `wide` is NUL-terminated and outlives the call; every other
        // argument is a constant or a null pointer the API accepts.
        let handle = unsafe {
            CreateFileW(
                PCWSTR(wide.as_ptr()),
                GENERIC_READ.0 | GENERIC_WRITE.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL | FILE_FLAG_OVERLAPPED,
                None,
            )
        }
        .map_err(|error| WIN32_ERROR(win32_code(&error)))?;
        match Pipe::with_events(handle) {
            Ok(pipe) => Ok(pipe),
            Err(code) => {
                // SAFETY: freshly opened and not yet handed to anyone.
                let _ = unsafe { CloseHandle(handle) };
                Err(code)
            }
        }
    }

    /// Two unnamed manual-reset events, initially non-signaled.
    fn with_events(handle: HANDLE) -> Result<Pipe, WIN32_ERROR> {
        // SAFETY: unnamed events; `None::<&PCWSTR>` gives them no name.
        let read_event = unsafe { CreateEventW(None, true, false, None::<&PCWSTR>) }
            .map_err(|error| WIN32_ERROR(win32_code(&error)))?;
        match unsafe { CreateEventW(None, true, false, None::<&PCWSTR>) } {
            Ok(write_event) => Ok(Pipe {
                handle,
                read_event,
                write_event,
            }),
            Err(error) => {
                // SAFETY: ours alone, nothing is waiting on it yet.
                let _ = unsafe { CloseHandle(read_event) };
                Err(WIN32_ERROR(win32_code(&error)))
            }
        }
    }

    /// One read of up to `buf.len()` bytes. `Some(0)` means the engine closed
    /// the pipe, `None` an error — either way the connection is over.
    fn read_chunk(&self, buf: &mut [u8]) -> Option<usize> {
        let mut overlapped = OVERLAPPED {
            hEvent: self.read_event,
            ..OVERLAPPED::default()
        };
        // SAFETY: manual-reset event, cleared before the operation starts so
        // a completion from the previous read can never satisfy this wait.
        unsafe { ResetEvent(self.read_event) }.ok()?;
        let mut read = 0u32;
        // SAFETY: `buf` outlives the operation; this `Pipe` keeps the handle
        // open; only this reader waits on `read_event`.
        let pending = match unsafe {
            ReadFile(
                self.handle,
                Some(buf),
                Some(&mut read as *mut u32),
                Some(&mut overlapped),
            )
        } {
            Ok(()) => false,
            Err(error) if win32_code(&error) == ERROR_IO_PENDING.0 => true,
            Err(error) => {
                // The normal end of a connection: the engine exited.
                log::log(&format!(
                    "assistant: pipe closed ({:#x})",
                    win32_code(&error)
                ));
                return None;
            }
        };
        if pending {
            // SAFETY: a valid event that only this thread waits on.
            unsafe { WaitForSingleObject(self.read_event, INFINITE) };
        }
        // The byte count of a synchronous completion is not trustworthy, so
        // ask the finished operation either way.
        // SAFETY: `overlapped` is the one this call just completed.
        if unsafe { GetOverlappedResult(self.handle, &overlapped, &mut read, false) }.is_err() {
            log::log("assistant: read failed after completion");
            return None;
        }
        Some(read as usize)
    }

    /// Write one line, newline included. `false` when the engine is gone.
    fn write_line(&self, line: &str) -> bool {
        let mut bytes = Vec::with_capacity(line.len() + 1);
        bytes.extend_from_slice(line.as_bytes());
        bytes.push(b'\n');
        let mut sent = 0usize;
        while sent < bytes.len() {
            let mut overlapped = OVERLAPPED {
                hEvent: self.write_event,
                ..OVERLAPPED::default()
            };
            // SAFETY: only the writer waits on this event; clearing it first
            // keeps a stale completion from ending the wait early.
            if unsafe { ResetEvent(self.write_event) }.is_err() {
                return false;
            }
            let mut written = 0u32;
            // SAFETY: the buffer outlives the operation and this `Pipe` keeps
            // the handle open for as long as any thread holds it.
            let pending = match unsafe {
                WriteFile(
                    self.handle,
                    Some(&bytes[sent..]),
                    Some(&mut written as *mut u32),
                    Some(&mut overlapped),
                )
            } {
                Ok(()) => false,
                Err(error) if win32_code(&error) == ERROR_IO_PENDING.0 => true,
                Err(_) => return false,
            };
            if pending {
                // SAFETY: a valid event that only this thread waits on.
                unsafe { WaitForSingleObject(self.write_event, INFINITE) };
            }
            // SAFETY: `overlapped` is the one this call just completed.
            let done =
                unsafe { GetOverlappedResult(self.handle, &overlapped, &mut written, false) };
            if done.is_err() || written == 0 {
                return false;
            }
            sent += written as usize;
        }
        true
    }
}

impl Drop for Pipe {
    fn drop(&mut self) {
        // SAFETY: every other Arc to this pipe is already gone, so no thread
        // can be inside a call on these handles any more.
        let _ = unsafe { CloseHandle(self.read_event) };
        let _ = unsafe { CloseHandle(self.write_event) };
        let _ = unsafe { CloseHandle(self.handle) };
    }
}

// SAFETY: kernel handles are process-wide, so owning one on another thread is
// ordinary Win32 practice (the media worker does the same with its HWND).
// `Sync` only lets the reader and the writer each read their own fields out
// of a shared `Pipe`; the two never touch the same operation or event.
unsafe impl Send for Pipe {}
unsafe impl Sync for Pipe {}

/// NUL-terminated UTF-16 for the Win32 string APIs.
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The Win32 code inside a `windows` error (the low 16 bits of the HRESULT),
/// the same extraction `engines::output` uses.
fn win32_code(error: &windows::core::Error) -> u32 {
    error.code().0 as u32 & 0xFFFF
}

/// Splits the byte stream into `\n`-terminated lines, keeping the tail of a
/// partially read line between reads.
struct LineReader {
    carry: Vec<u8>,
}

impl LineReader {
    fn new() -> LineReader {
        LineReader { carry: Vec::new() }
    }

    /// Blocking read of the next line. `read` supplies the next chunk of the
    /// stream and returns `None` when the connection is over; a line that
    /// grows past [`MAX_LINE`] also ends it — either way we stop reading
    /// rather than grow without bound.
    fn next_line(&mut self, mut read: impl FnMut(&mut [u8]) -> Option<usize>) -> Option<String> {
        loop {
            if let Some(end) = self.carry.iter().position(|byte| *byte == b'\n') {
                let line: Vec<u8> = self.carry.drain(..=end).collect();
                return Some(String::from_utf8_lossy(&line[..end]).into_owned());
            }
            if self.carry.len() > MAX_LINE {
                return None;
            }
            let mut buf = [0u8; READ_CHUNK];
            let count = read(&mut buf)?;
            if count == 0 {
                return None;
            }
            self.carry.extend_from_slice(&buf[..count]);
        }
    }
}

// ---------------------------------------------------------------------------
// Connecting
// ---------------------------------------------------------------------------

/// Resolve the engine host: `assistantHost` in settings.json →
/// `TASKBAR_ISLAND_ASSISTANT_HOST` → `Assistant.Host.exe` beside the island.
/// `None` means "this machine has no engine".
fn host_path() -> Option<PathBuf> {
    if let Some(path) = settings_host() {
        return Some(path);
    }
    if let Ok(value) = std::env::var("TASKBAR_ISLAND_ASSISTANT_HOST") {
        let value = value.trim();
        if !value.is_empty() {
            return Some(PathBuf::from(value));
        }
    }
    let island = std::env::current_exe().ok()?;
    let sibling = island.parent()?.join(ENGINE_EXE);
    sibling.is_file().then_some(sibling)
}

/// The `assistantHost` key of settings.json, when it names a path.
fn settings_host() -> Option<PathBuf> {
    let text = std::fs::read_to_string(settings::settings_path()).ok()?;
    let value = json::parse(&text).ok()?;
    let path = value.get("assistantHost")?.as_str()?;
    let path = path.trim();
    (!path.is_empty()).then(|| PathBuf::from(path))
}

/// Start the engine host. `--parent-pid` ties its lifetime to the island so
/// the engine never outlives us; a second instance exits 2 ("already
/// running"), which is fine — the engine we want is then up.
fn launch(executable: &Path) -> std::io::Result<std::process::Child> {
    std::process::Command::new(executable)
        .arg("--parent-pid")
        .arg(std::process::id().to_string())
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()
}

/// Reach the engine: try what is already up, start the host if we know where
/// it is, then retry with at least a second between tries. Runs on the worker
/// thread — the UI thread never waits for this.
fn connect(config: &Config) -> Result<Pipe, WIN32_ERROR> {
    let executable = match &config.host {
        Host::Discover => host_path(),
        Host::Fixed(path) => path.clone(),
    };

    // First try: the engine may already be up (started by hand, or by an
    // island session that has not exited yet).
    let mut last = match Pipe::open(&config.pipe) {
        Ok(pipe) => return Ok(pipe),
        Err(code) => code,
    };

    // Nothing to start and nothing to wait for: report it now instead of
    // sleeping out the whole backoff.
    let Some(executable) = executable else {
        return Err(last);
    };

    if let Err(error) = launch(&executable) {
        log::log(&format!(
            "assistant: could not start {}: {error}",
            executable.display()
        ));
        return Err(last);
    }

    for _ in 1..config.policy.attempts {
        thread::sleep(config.policy.backoff);
        match Pipe::open(&config.pipe) {
            Ok(pipe) => return Ok(pipe),
            Err(code) => last = code,
        }
    }
    Err(last)
}

/// Hand one event to the UI thread: queue it, then wake the window.
fn notify(hwnd: HWND, events: &Sender<Event>, event: Event) {
    if events.send(event).is_ok() {
        // SAFETY: `hwnd` is the island window and outlives every worker.
        let _ = unsafe { PostMessageW(Some(hwnd), WM_APP_ASSISTANT, WPARAM(0), LPARAM(0)) };
    }
}

/// Drains the outbound queue into the pipe. Ends when the UI drops its sender
/// (the connection is over) or a write fails (the engine is).
fn writer_loop(pipe: Arc<Pipe>, outbound: Receiver<String>) {
    while let Ok(line) = outbound.recv() {
        if !pipe.write_line(&line) {
            log::log("assistant: write failed, engine gone");
            break;
        }
    }
}

/// Runs on its own thread: reach the engine, complete the handshake, then
/// read until the engine goes away. Never on the UI thread.
fn connect_loop(hwnd: HWND, config: Config, events: Sender<Event>, outbound: Receiver<String>) {
    let pipe = match connect(&config) {
        Ok(pipe) => pipe,
        Err(code) => {
            log::log(&format!("assistant: engine not found (win32 {})", code.0));
            notify(hwnd, &events, Event::EngineNotFound);
            return; // `outbound` drops here: no writer was ever started
        }
    };
    let pipe = Arc::new(pipe);
    let mut lines = LineReader::new();

    // Contract: the engine's `ready` greeting must be read before our first
    // write, or an unbuffered pipe deadlocks both sides.
    let greeting = match lines.next_line(|buf| pipe.read_chunk(buf)) {
        Some(line) => line,
        None => {
            log::log("assistant: engine closed before its greeting");
            notify(hwnd, &events, Event::Disconnected);
            return;
        }
    };
    match Event::from_line(&greeting) {
        Some(event) => notify(hwnd, &events, event),
        None => log::log("assistant: unexpected greeting from engine"),
    }

    // ... and only now may we write: the handshake's `hello`.
    if !pipe.write_line(&Outbound::Hello.to_line()) {
        log::log("assistant: could not send hello");
        notify(hwnd, &events, Event::Disconnected);
        return;
    }

    let writer = thread::Builder::new()
        .name("assistant-writer".into())
        .spawn({
            let pipe = Arc::clone(&pipe);
            move || writer_loop(pipe, outbound)
        });
    if let Err(error) = writer {
        log::log(&format!("assistant: writer thread failed: {error}"));
        notify(hwnd, &events, Event::Disconnected);
        return;
    }

    // This thread becomes the reader for the rest of the connection; the
    // writer thread runs beside it on its own event (see `Pipe`).
    while let Some(line) = lines.next_line(|buf| pipe.read_chunk(buf)) {
        if let Some(event) = Event::from_line(&line) {
            notify(hwnd, &events, event);
        }
    }
    notify(hwnd, &events, Event::Disconnected);
}

// ---------------------------------------------------------------------------
// The island's end
// ---------------------------------------------------------------------------

/// The island's end of one engine connection. Held by the UI thread; every
/// method here is non-blocking.
pub struct Assistant {
    events: Receiver<Event>,
    /// Line queue for the writer thread. `None` once the connection is over —
    /// dropping it is also what lets that thread end.
    outbound: Option<Sender<String>>,
}

impl Assistant {
    /// Start a connection attempt on a worker thread and return immediately.
    /// The engine is never started just by launching the island: the first
    /// assistant rail click is what pays for it.
    pub fn start(hwnd: HWND) -> Assistant {
        Assistant::spawn(
            hwnd,
            Config {
                pipe: PIPE_NAME.to_owned(),
                host: Host::Discover,
                policy: PRODUCTION,
            },
        )
    }

    fn spawn(hwnd: HWND, config: Config) -> Assistant {
        // `HWND` is a raw pointer and therefore not `Send`: hand the value to
        // the worker the way the media worker does and rebuild it there.
        let notify = hwnd.0 as isize;
        let (events_tx, events_rx) = mpsc::channel();
        let (outbound_tx, outbound_rx) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name("assistant-connect".into())
            .spawn(move || connect_loop(HWND(notify as *mut _), config, events_tx, outbound_rx));
        if let Err(error) = spawned {
            log::log(&format!("assistant: connect thread failed: {error}"));
        }
        Assistant {
            events: events_rx,
            outbound: Some(outbound_tx),
        }
    }

    /// Everything the worker has queued since the last call. Called from the
    /// `WM_APP_ASSISTANT` handler; never blocks.
    pub fn drain(&mut self) -> Vec<Event> {
        let mut pending = Vec::new();
        while let Ok(event) = self.events.try_recv() {
            pending.push(event);
        }
        let over = pending
            .iter()
            .any(|event| matches!(event, Event::Disconnected | Event::EngineNotFound));
        if over {
            self.outbound = None;
        }
        pending
    }

    /// Queue one line for the writer thread. Silently drops once the
    /// connection is gone; the card shows that state itself.
    #[allow(dead_code)] // the assistant card builds these in Step 5.5
    pub fn send(&mut self, message: Outbound) {
        let queued = match self.outbound.as_ref() {
            Some(outbound) => outbound.send(message.to_line()).is_ok(),
            // Already disconnected: nothing to write to.
            None => return,
        };
        if !queued {
            self.outbound = None;
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Instant;

    use windows::Win32::Foundation::ERROR_PIPE_CONNECTED;
    use windows::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, NAMED_PIPE_MODE, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE,
        PIPE_WAIT,
    };

    static SEQUENCE: AtomicU32 = AtomicU32::new(0);

    /// A pipe name no other test — and never a real engine — collides with.
    fn unique_pipe() -> String {
        format!(
            "\\\\.\\pipe\\DynamicAssistant.test.{}.{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        )
    }

    /// Step 5.4: the compact pill's picture for every state the engine can
    /// report, plus the two "no engine yet" cases.
    #[test]
    fn pill_spec_covers_every_engine_state() {
        // No connection and Idle are the same resting pill: it claims
        // nothing, so an idle engine can never steal the pill from music.
        assert_eq!(pill_spec_of(None), PillSpec::REST);
        assert_eq!(pill_spec_of(Some(EngineState::Idle)), PillSpec::REST);
        assert_eq!(PillSpec::REST.value, "Ask your PC");
        let rest = pill_spec_of(None);
        assert!(!rest.claims && !rest.wave && !rest.done && !rest.failed);

        // Every phase that is actually doing something waves and claims it.
        for state in [
            EngineState::Listening,
            EngineState::Thinking,
            EngineState::Working,
        ] {
            let spec = pill_spec_of(Some(state));
            assert!(spec.claims, "{state:?} must claim the pill");
            assert!(spec.wave, "{state:?} must wave");
            assert!(!spec.done && !spec.failed);
            assert!(!spec.value.is_empty());
        }

        // Done swaps in the green check and stops waving...
        let done = pill_spec_of(Some(EngineState::Done));
        assert_eq!(
            done,
            PillSpec {
                value: "Done",
                wave: false,
                claims: true,
                done: true,
                failed: false,
            }
        );
        // ...and a failed turn is honest about it.
        let failed = pill_spec_of(Some(EngineState::Error));
        assert!(failed.claims && failed.failed && !failed.done && !failed.wave);
        assert_eq!(failed.value, "Failed");
    }

    /// Step 5.5: a row offers `Undo` only for the id the engine itself
    /// declared undoable in `done.undo`; every other row offers `Again`.
    #[test]
    fn row_action_follows_the_live_undo_handle() {
        let item = HistoryItem {
            id: "log-7".into(),
            time: String::new(),
            utterance: String::new(),
            tool: String::new(),
            text: String::new(),
            status: "ok".into(),
            category: "system".into(),
        };
        // No handle (fresh connection, or the turn was not undoable).
        assert_eq!(row_action(&item, None), RowAction::Again);
        // A handle for a different action never lights up this row.
        assert_eq!(row_action(&item, Some("log-8")), RowAction::Again);
        // The live handle marks exactly its own row.
        assert_eq!(row_action(&item, Some("log-7")), RowAction::Undo);
        // Empty ids must not match each other.
        let empty = HistoryItem {
            id: String::new(),
            ..item.clone()
        };
        assert_eq!(row_action(&empty, Some("log-7")), RowAction::Again);
        assert_eq!(row_action(&empty, Some("")), RowAction::Undo);
    }

    /// Step 5.5: the time column parses the engine's `u` stamp strictly and
    /// always renders `HH:MM` on the local clock (the zone depends on the
    /// machine, so the shape is pinned, not the hour).
    #[test]
    fn row_time_reads_the_engines_u_format() {
        assert_eq!(
            parse_u_time("2026-12-21 18:10:00Z"),
            Some((2026, 12, 21, 18, 10))
        );
        assert_eq!(parse_u_time("yesterday evening"), None);
        assert_eq!(parse_u_time(""), None);
        assert_eq!(parse_u_time("2026-13-21 18:10:00Z"), None); // no month 13
        assert_eq!(parse_u_time("2026-12-21 25:10:00Z"), None); // no hour 25
        assert_eq!(parse_u_time("2026-12-2x 18:10:00Z"), None); // not digits
        let shown = row_time("2026-12-21 18:10:00Z");
        assert_eq!(shown.len(), 5, "always HH:MM, got {shown:?}");
        assert_eq!(&shown[2..3], ":");
        assert!(shown.chars().all(|c| c.is_ascii_digit() || c == ':'));
        assert_eq!(row_time("nope"), "--:--");
    }

    /// Tests never have a window to post to; the events arrive by channel.
    fn headless() -> HWND {
        HWND(std::ptr::null_mut())
    }

    fn fast_policy() -> Policy {
        Policy {
            attempts: 1,
            backoff: Duration::from_millis(1),
        }
    }

    /// Drain until every event in `wants` has turned up (in any order). The UI
    /// is woken by `PostMessage` instead, so only tests poll — and never
    /// faster than 10 ms. The whole batch is kept even once one want matches,
    /// so two events that arrive together are both reported.
    fn await_events(assistant: &mut Assistant, wants: &[Event]) -> Vec<Event> {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut seen = Vec::new();
        loop {
            seen.extend(assistant.drain());
            if wants.iter().all(|want| seen.contains(want)) {
                return seen;
            }
            if Instant::now() >= deadline {
                panic!("timed out waiting for {wants:?}; saw {seen:?}");
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// `await_events` for the single-event case.
    fn await_event(assistant: &mut Assistant, want: &Event) -> Vec<Event> {
        await_events(assistant, std::slice::from_ref(want))
    }

    /// A plain blocking read for the fake engine. Its handle is synchronous
    /// and the server performs one operation at a time, so it never needs the
    /// client's overlapped path (the client's two threads do — see `Pipe`).
    fn sync_read(handle: HANDLE, buf: &mut [u8]) -> Option<usize> {
        let mut read = 0u32;
        // SAFETY: `buf` outlives the call and the test owns the handle until
        // the engine thread is done with it.
        match unsafe { ReadFile(handle, Some(buf), Some(&mut read as *mut u32), None) } {
            Ok(()) => Some(read as usize),
            // The client closed its end, or the test is over: either way the
            // engine stops reading.
            Err(_) => None,
        }
    }

    /// One line out to the client, newline included. `false` when the client
    /// has gone away.
    fn sync_write(handle: HANDLE, line: &str) -> bool {
        let mut bytes = Vec::with_capacity(line.len() + 1);
        bytes.extend_from_slice(line.as_bytes());
        bytes.push(b'\n');
        let mut sent = 0usize;
        while sent < bytes.len() {
            let mut written = 0u32;
            // SAFETY: the buffer outlives the call and the client keeps its
            // end of the pipe open.
            let ok = unsafe {
                WriteFile(
                    handle,
                    Some(&bytes[sent..]),
                    Some(&mut written as *mut u32),
                    None,
                )
            };
            if ok.is_err() || written == 0 {
                return false;
            }
            sent += written as usize;
        }
        true
    }

    /// A stand-in for `Assistant.Host.exe`: accepts one client, sends the
    /// greeting the contract requires, records the handshake line, reports one
    /// pill state, then records the next line (the test's `submit`) and closes.
    /// The pipe is created here, before the client is started, so the client's
    /// first attempt cannot race the server's `CreateNamedPipeW`.
    /// Returns the accept thread and the channel of lines the client sent.
    fn spawn_fake_engine(name: &str) -> (thread::JoinHandle<()>, Receiver<String>) {
        let wide = wide(name);
        // SAFETY: the buffer is NUL-terminated and outlives the call.
        let created = unsafe {
            CreateNamedPipeW(
                PCWSTR(wide.as_ptr()),
                PIPE_ACCESS_DUPLEX,
                NAMED_PIPE_MODE(PIPE_TYPE_BYTE.0 | PIPE_READMODE_BYTE.0 | PIPE_WAIT.0),
                1,
                64 * 1024,
                64 * 1024,
                0,
                None,
            )
        };
        assert!(!created.is_invalid(), "CreateNamedPipeW failed for {name}");
        // A kernel handle is not `Send`: hand the value to the thread by value.
        let raw = created.0 as isize;
        let label = name.to_owned();
        let (seen_tx, seen_rx) = mpsc::channel();
        let handle = thread::spawn(move || {
            let pipe = HANDLE(raw as *mut _);

            // SAFETY: blocking wait for our client. ERROR_PIPE_CONNECTED means
            // it attached between the two calls, which is still connected.
            if let Err(error) = unsafe { ConnectNamedPipe(pipe, None) } {
                assert_eq!(
                    win32_code(&error),
                    ERROR_PIPE_CONNECTED.0,
                    "ConnectNamedPipe failed for {label}: {error:?}"
                );
            }

            // The contract's greeting, written as soon as the client attaches.
            assert!(sync_write(pipe, r#"{"v":1,"type":"ready"}"#));

            let mut lines = LineReader::new();
            // The handshake line the client may only write after reading it.
            let handshake = lines
                .next_line(|buf| sync_read(pipe, buf))
                .expect("client sent its handshake");
            let _ = seen_tx.send(handshake);

            // One pill state, as the engine sends during a turn.
            assert!(sync_write(
                pipe,
                r#"{"v":1,"type":"state","state":"working"}"#
            ));

            // Whatever the card sends next; then go away so the client's
            // reader reports `Disconnected` instead of hanging forever.
            if let Some(next) = lines.next_line(|buf| sync_read(pipe, buf)) {
                let _ = seen_tx.send(next);
            }
            // SAFETY: the client's reader is the only other user of this
            // instance and it only reads.
            let _ = unsafe { CloseHandle(pipe) };
        });
        (handle, seen_rx)
    }

    /// Every engine → client message from the contract, as the engine writes it.
    #[test]
    fn every_contract_line_parses() {
        assert_eq!(
            Event::from_line(r#"{"v":1,"type":"ready"}"#),
            Some(Event::Ready)
        );
        assert_eq!(
            Event::from_line(r#"{"v":1,"type":"state","state":"working"}"#),
            Some(Event::State(EngineState::Working))
        );
        assert_eq!(
            Event::from_line(r#"{"v":1,"type":"say","text":"Opening Bluetooth.","cloud":false}"#),
            Some(Event::Say {
                text: "Opening Bluetooth.".into(),
                cloud: false
            })
        );
        assert_eq!(
            Event::from_line(
                r#"{"v":1,"type":"done","id":"a1","text":"Opened Bluetooth.","undo":"log-7"}"#
            ),
            Some(Event::Done {
                id: "a1".into(),
                text: "Opened Bluetooth.".into(),
                undo: Some("log-7".into()),
            })
        );
        assert_eq!(
            Event::from_line(
                r#"{"v":1,"type":"error","id":"a2","code":"no_tool","text":"Nothing matched.","next":"Try \"open <page> settings\"."}"#
            ),
            Some(Event::Error {
                id: "a2".into(),
                code: "no_tool".into(),
                text: "Nothing matched.".into(),
                next: "Try \"open <page> settings\".".into(),
            })
        );
        assert_eq!(
            Event::from_line(
                r#"{"v":1,"type":"choose","id":"c1","items":[{"number":1,"title":"a report.pdf","subtitle":null,"kind":"file"}]}"#
            ),
            Some(Event::Choose {
                id: "c1".into(),
                items: vec![ChoiceItem {
                    number: 1,
                    title: "a report.pdf".into(),
                    subtitle: None,
                    kind: "file".into(),
                }],
            })
        );
        assert_eq!(
            Event::from_line(
                r#"{"v":1,"type":"confirm.request","id":"b1","summary":"Wi-Fi will be turned off.","items":["Wi-Fi"]}"#
            ),
            Some(Event::Confirm {
                id: "b1".into(),
                summary: "Wi-Fi will be turned off.".into(),
                items: vec!["Wi-Fi".into()],
            })
        );
        assert_eq!(
            Event::from_line(
                r#"{"v":1,"type":"history","items":[{"id":"log-1","time":"10:04","utterance":"wifi off","tool":"settings","text":"Wi-Fi is off.","status":"ok","category":"system"}]}"#
            ),
            Some(Event::History(vec![HistoryItem {
                id: "log-1".into(),
                time: "10:04".into(),
                utterance: "wifi off".into(),
                tool: "settings".into(),
                text: "Wi-Fi is off.".into(),
                status: "ok".into(),
                category: "system".into(),
            }]))
        );
    }

    /// Why the client opens its pipe `FILE_FLAG_OVERLAPPED` (see `Pipe`): a
    /// *synchronous* handle serializes `ReadFile` and `WriteFile`, so a reader
    /// blocked waiting for engine output freezes every write behind it. With
    /// the reader pending, this writer must not get its line out — the
    /// overlapped client in `connects_greets_and_reads_a_state_line` is the
    /// mirror image of this and does.
    #[test]
    fn synchronous_pipe_io_serializes_read_and_write() {
        let name = unique_pipe();
        let server_wide = wide(&name);
        // Created here so the client's first attempt cannot race the server.
        // SAFETY: NUL-terminated buffer that outlives the call.
        let server = unsafe {
            CreateNamedPipeW(
                PCWSTR(server_wide.as_ptr()),
                PIPE_ACCESS_DUPLEX,
                NAMED_PIPE_MODE(PIPE_TYPE_BYTE.0 | PIPE_READMODE_BYTE.0 | PIPE_WAIT.0),
                1,
                64 * 1024,
                64 * 1024,
                0,
                None,
            )
        };
        assert!(!server.is_invalid());
        let server_raw = server.0 as isize;
        let acceptor = thread::spawn(move || {
            let handle = HANDLE(server_raw as *mut _);
            // SAFETY: blocking wait for our client; ERROR_PIPE_CONNECTED means
            // it attached between the two calls, which is still connected.
            if let Err(error) = unsafe { ConnectNamedPipe(handle, None) } {
                assert_eq!(win32_code(&error), ERROR_PIPE_CONNECTED.0);
            }
            // Never read: the client's reader stays blocked until we close.
            thread::sleep(Duration::from_millis(900));
            let _ = unsafe { CloseHandle(handle) };
        });

        // The client end, deliberately synchronous (no FILE_FLAG_OVERLAPPED).
        let mut client = None;
        for _ in 0..200 {
            let client_wide = wide(&name);
            // SAFETY: NUL-terminated buffer that outlives the call.
            let opened = unsafe {
                CreateFileW(
                    PCWSTR(client_wide.as_ptr()),
                    GENERIC_READ.0 | GENERIC_WRITE.0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    None,
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL,
                    None,
                )
            };
            if let Ok(handle) = opened {
                client = Some(handle);
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let client = client.expect("client connects");
        let client_raw = client.0 as isize;

        let reader_started = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = Arc::clone(&reader_started);
        let reader = thread::spawn(move || {
            flag.store(true, Ordering::SeqCst);
            let handle = HANDLE(client_raw as *mut _);
            let mut buf = [0u8; 64];
            let mut read = 0u32;
            // SAFETY: blocking until the server writes or closes.
            let _ = unsafe { ReadFile(handle, Some(&mut buf), Some(&mut read as *mut u32), None) };
        });
        while !reader_started.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(1));
        }
        thread::sleep(Duration::from_millis(300)); // let the reader block

        let (done_tx, done_rx) = mpsc::channel();
        let writer = thread::spawn(move || {
            let handle = HANDLE(client_raw as *mut _);
            let _ = sync_write(handle, "ping");
            let _ = done_tx.send(());
        });
        // Serialization: the write cannot complete while the read is pending.
        let wrote = done_rx.recv_timeout(Duration::from_millis(400)).is_ok();
        assert!(
            !wrote,
            "a synchronous handle let WriteFile run beside a pending ReadFile"
        );
        // The server closes at ~900 ms, which unblocks the reader and then
        // the writer, so neither join hangs.
        let _ = reader.join();
        let _ = writer.join();
        acceptor.join().unwrap();
    }

    /// A line we cannot use is ignored, never a panic.
    #[test]
    fn unusable_lines_are_ignored() {
        assert_eq!(Event::from_line(""), None);
        assert_eq!(Event::from_line("not json"), None);
        assert_eq!(Event::from_line(r#"{"v":1}"#), None); // no type
        assert_eq!(Event::from_line(r#"{"type":"from.the.future"}"#), None);
        assert_eq!(
            Event::from_line(r#"{"type":"state","state":"levitating"}"#),
            None
        );
        assert_eq!(Event::from_line(r#"{"type":"state"}"#), None);
        // A truncated line is a protocol error, not a message.
        assert_eq!(Event::from_line(r#"{"type":"say","text":"cut"#), None);
    }

    /// The island's lines carry the contract's field names.
    #[test]
    fn outbound_lines_follow_the_contract() {
        assert_eq!(Outbound::Hello.to_line(), r#"{"type":"hello","v":1}"#);
        assert_eq!(
            Outbound::Submit {
                id: "a1".into(),
                text: "wifi off".into(),
                source: "typed".into()
            }
            .to_line(),
            r#"{"type":"submit","v":1,"id":"a1","text":"wifi off","source":"typed"}"#,
        );
        assert_eq!(
            Outbound::Undo {
                id: "u1".into(),
                action_id: "log-7".into()
            }
            .to_line(),
            r#"{"type":"undo","v":1,"id":"u1","actionId":"log-7"}"#,
        );
        assert_eq!(
            Outbound::HistoryGet {
                filter: "system".into(),
                limit: 30
            }
            .to_line(),
            r#"{"type":"history.get","v":1,"filter":"system","limit":30}"#,
        );
        assert_eq!(
            Outbound::SettingsSet { offline_only: true }.to_line(),
            r#"{"type":"settings.set","v":1,"offlineOnly":true}"#,
        );
    }

    /// The whole client against a stand-in engine: connect, read the greeting
    /// before writing, exchange `hello`, receive a `state` line, and send a
    /// `submit` back through the writer thread.
    #[test]
    fn connects_greets_and_reads_a_state_line() {
        let name = unique_pipe();
        let (engine, seen) = spawn_fake_engine(&name);

        let mut assistant = Assistant::spawn(
            headless(),
            Config {
                pipe: name,
                host: Host::Fixed(None),
                policy: fast_policy(),
            },
        );

        let got = await_events(
            &mut assistant,
            &[Event::Ready, Event::State(EngineState::Working)],
        );
        assert!(
            got.contains(&Event::Ready),
            "the greeting must be the first thing we read: {got:?}"
        );

        // The handshake reached the engine, in the contract's shape.
        let handshake = seen
            .recv_timeout(Duration::from_secs(5))
            .expect("engine saw the handshake");
        assert_eq!(handshake, r#"{"type":"hello","v":1}"#);

        // ... and so does a card action, written by the writer thread.
        assistant.send(Outbound::Submit {
            id: "a1".into(),
            text: "wifi off".into(),
            source: "typed".into(),
        });
        let submit = seen
            .recv_timeout(Duration::from_secs(5))
            .expect("engine saw the submit");
        assert_eq!(
            submit,
            r#"{"type":"submit","v":1,"id":"a1","text":"wifi off","source":"typed"}"#
        );

        // The engine closing is reported, and it ends the connection cleanly.
        await_event(&mut assistant, &Event::Disconnected);
        engine.join().expect("fake engine thread");
    }

    /// With no engine anywhere the island reports it instead of hanging or
    /// retrying forever, and there is nothing left to send on.
    #[test]
    fn a_missing_engine_reports_not_found() {
        let mut assistant = Assistant::spawn(
            headless(),
            Config {
                pipe: unique_pipe(), // nobody is listening on it
                host: Host::Fixed(None),
                policy: fast_policy(),
            },
        );

        let events = await_event(&mut assistant, &Event::EngineNotFound);
        assert_eq!(events, vec![Event::EngineNotFound]);
        assert!(
            assistant.outbound.is_none(),
            "a failed connection must leave nothing to write to"
        );
        drop(assistant);
    }
}
