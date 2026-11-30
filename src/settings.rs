//! settings.rs — JSON settings, autostart registry and data paths.

use std::path::PathBuf;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ,
};

use crate::design::{self, ActivityKind};
use crate::json::{self, Json};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Enabled {
    pub music: bool,
    pub call: bool,
    pub shelf: bool,
    pub timer: bool,
    pub clipboard: bool,
}

impl Default for Enabled {
    fn default() -> Self {
        Self {
            music: true,
            call: true,
            shelf: true,
            timer: true,
            clipboard: true,
        }
    }
}

impl Enabled {
    #[allow(dead_code)] // Activity gating lands with the pill/activity work (A).
    pub fn allows(self, kind: ActivityKind) -> bool {
        match kind {
            ActivityKind::Music => self.music,
            ActivityKind::Call => self.call,
            ActivityKind::Shelf => self.shelf,
            ActivityKind::Timer => self.timer,
            ActivityKind::Clipboard => self.clipboard,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub slot_offset_dip: i32,
    pub run_at_startup: bool,
    /// Hidden (spec §3 Source D): read the notification database as a
    /// fourth call source. Off by default; A–C cover normal setups.
    pub call_use_wpn_db: bool,
    pub enabled: Enabled,
    /// Clipboard capture paused by the user; survives restarts.
    pub clipboard_paused: bool,
    /// §6 "remember the last duration": the stepper's minutes (1..=180).
    pub timer_minutes: u32,
    /// §4: how the pill relates to the taskbar. Remembered across restarts.
    pub taskbar_mode: TaskbarMode,
    /// §3.5 `Parallel jobs` (1–4). Heavy conversions stay at one at a time.
    pub parallel_jobs: u8,
}

/// §4 `Taskbar mode`: whether the pill is a `WS_CHILD` of `Shell_TrayWnd`
/// (v0.11 Stage A) or a separate top-level window the card draws itself
/// (pre-0.11). `Auto` is the default and the only value that reacts to a
/// detected taskbar tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TaskbarMode {
    /// Embed when it is safe to; a detected taskbar tool or a refused embed
    /// falls back to the separate pill.
    #[default]
    Auto,
    /// Always embed, even with a taskbar tool present (the owner's choice,
    /// and the only way to opt back in once a tool has been seen).
    Embedded,
    /// Never embed.
    Separate,
}

impl TaskbarMode {
    pub fn all() -> [TaskbarMode; 3] {
        [
            TaskbarMode::Auto,
            TaskbarMode::Embedded,
            TaskbarMode::Separate,
        ]
    }

    /// The stored `settings.json` value.
    pub fn key(self) -> &'static str {
        match self {
            TaskbarMode::Auto => "auto",
            TaskbarMode::Embedded => "embedded",
            TaskbarMode::Separate => "separate",
        }
    }

    /// The tray-menu row.
    pub fn label(self) -> &'static str {
        match self {
            TaskbarMode::Auto => "Auto",
            TaskbarMode::Embedded => "Always embedded",
            TaskbarMode::Separate => "Always separate",
        }
    }

    pub fn parse(value: &str) -> Option<TaskbarMode> {
        TaskbarMode::all()
            .into_iter()
            .find(|mode| mode.key() == value)
    }

    /// Stable discriminant for the `WM_APP_PILL_MODE` payload.
    pub fn code(self) -> usize {
        match self {
            TaskbarMode::Auto => 0,
            TaskbarMode::Embedded => 1,
            TaskbarMode::Separate => 2,
        }
    }

    pub fn from_code(code: usize) -> TaskbarMode {
        match code {
            1 => TaskbarMode::Embedded,
            2 => TaskbarMode::Separate,
            _ => TaskbarMode::Auto,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            slot_offset_dip: 0,
            run_at_startup: false,
            call_use_wpn_db: false,
            enabled: Enabled::default(),
            clipboard_paused: false,
            timer_minutes: design::TIMER_DEFAULT_MINUTES,
            taskbar_mode: TaskbarMode::Auto,
            parallel_jobs: 2,
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let path = settings_path();
        let Ok(text) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        let Ok(json) = json::parse(&text) else {
            return Self::default();
        };
        let mut settings = Self::default();
        if let Some(v) = json.get("slotOffsetDip").and_then(Json::as_i32) {
            settings.slot_offset_dip = v.clamp(-240, 240);
        }
        if let Some(v) = json.get("runAtStartup").and_then(Json::as_bool) {
            settings.run_at_startup = v;
        }
        if let Some(v) = json.get("call.use_wpn_db").and_then(Json::as_bool) {
            settings.call_use_wpn_db = v;
        }
        if let Some(v) = json.get("clipboardPaused").and_then(Json::as_bool) {
            settings.clipboard_paused = v;
        }
        if let Some(v) = json.get("timerMinutes").and_then(Json::as_i32) {
            settings.timer_minutes = design::clamp_minutes(v as i64);
        }
        if let Some(v) = json.get("parallelJobs").and_then(Json::as_i32) {
            settings.parallel_jobs = v.clamp(1, 4) as u8;
        }
        // §4: an unknown or absent value keeps Auto, which is the only mode
        // that can fall back on its own.
        if let Some(v) = json.get("taskbarMode").and_then(Json::as_str) {
            if let Some(mode) = TaskbarMode::parse(v) {
                settings.taskbar_mode = mode;
            }
        }
        // A legacy `islandPosition` key is ignored: v0.11 placement is
        // Auto-only (owner feedback), so there is no choice to restore.
        if let Some(enabled) = json.get("enabled") {
            settings.enabled = Enabled {
                music: enabled
                    .get("music")
                    .and_then(Json::as_bool)
                    .unwrap_or(settings.enabled.music),
                call: enabled
                    .get("call")
                    .and_then(Json::as_bool)
                    .unwrap_or(settings.enabled.call),
                shelf: enabled
                    .get("shelf")
                    .and_then(Json::as_bool)
                    .unwrap_or(settings.enabled.shelf),
                timer: enabled
                    .get("timer")
                    .and_then(Json::as_bool)
                    .unwrap_or(settings.enabled.timer),
                clipboard: enabled
                    .get("clipboard")
                    .and_then(Json::as_bool)
                    .unwrap_or(settings.enabled.clipboard),
            };
        }
        settings
    }

    pub fn save(&self) {
        let path = settings_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let enabled = Json::Obj(vec![
            ("music".into(), Json::Bool(self.enabled.music)),
            ("call".into(), Json::Bool(self.enabled.call)),
            ("shelf".into(), Json::Bool(self.enabled.shelf)),
            ("timer".into(), Json::Bool(self.enabled.timer)),
            ("clipboard".into(), Json::Bool(self.enabled.clipboard)),
        ]);
        let doc = Json::Obj(vec![
            (
                "slotOffsetDip".into(),
                Json::Num(self.slot_offset_dip as f64),
            ),
            ("runAtStartup".into(), Json::Bool(self.run_at_startup)),
            ("call.use_wpn_db".into(), Json::Bool(self.call_use_wpn_db)),
            ("enabled".into(), enabled),
            ("clipboardPaused".into(), Json::Bool(self.clipboard_paused)),
            (
                "timerMinutes".into(),
                Json::Num(design::clamp_minutes(self.timer_minutes as i64) as f64),
            ),
            (
                "taskbarMode".into(),
                Json::Str(self.taskbar_mode.key().into()),
            ),
            (
                "parallelJobs".into(),
                Json::Num(self.parallel_jobs.clamp(1, 4) as f64),
            ),
        ]);
        let _ = std::fs::write(path, json::to_string_pretty(&doc));
    }
}

pub fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("TaskbarIsland")
}

pub fn appdata_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("TaskbarIsland")
}

pub fn settings_path() -> PathBuf {
    appdata_dir().join("settings.json")
}

pub fn shelf_path() -> PathBuf {
    data_dir().join("shelf.json")
}

pub fn autostart_enabled() -> bool {
    read_run_value().is_some()
}

pub fn set_autostart(enabled: bool) -> bool {
    let mut key = HKEY::default();
    // SAFETY: key handles are always closed before returning.
    if unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            Some(0),
            KEY_READ | KEY_SET_VALUE,
            &mut key,
        )
    }
    .is_err()
    {
        return false;
    }
    let result = if enabled {
        let exe = match std::env::current_exe() {
            Ok(p) => p,
            Err(_) => {
                let _ = unsafe { RegCloseKey(key) };
                return false;
            }
        };
        let command = format!("\"{}\"", exe.display());
        let wide: Vec<u16> = command.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: wide is a NUL-terminated UTF-16 string with the byte length we pass.
        unsafe {
            RegSetValueExW(
                key,
                w!("TaskbarIsland"),
                Some(0),
                REG_SZ,
                Some(std::slice::from_raw_parts(
                    wide.as_ptr() as *const u8,
                    wide.len() * 2,
                )),
            )
        }
        .is_ok()
    } else {
        // SAFETY: key is valid; deleting an absent value is harmless.
        let status = unsafe { RegDeleteValueW(key, w!("TaskbarIsland")) };
        status.is_ok() || status == ERROR_FILE_NOT_FOUND
    };
    // SAFETY: key was opened above.
    let _ = unsafe { RegCloseKey(key) };
    result
}

fn read_run_value() -> Option<String> {
    let mut key = HKEY::default();
    // SAFETY: key handles are closed below on every path.
    if unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            Some(0),
            KEY_READ,
            &mut key,
        )
    }
    .is_err()
    {
        return None;
    }
    let mut size = 0u32;
    // SAFETY: size-only query with no buffer.
    let first =
        unsafe { RegQueryValueExW(key, w!("TaskbarIsland"), None, None, None, Some(&mut size)) };
    if first.is_err() || size == 0 {
        let _ = unsafe { RegCloseKey(key) };
        return None;
    }
    let mut data = vec![0u8; size as usize];
    // SAFETY: data is sized to the value length returned above.
    let result = unsafe {
        RegQueryValueExW(
            key,
            w!("TaskbarIsland"),
            None,
            None,
            Some(data.as_mut_ptr()),
            Some(&mut size),
        )
    };
    let _ = unsafe { RegCloseKey(key) };
    if result.is_err() {
        return None;
    }
    let wide: Vec<u16> = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|c| *c != 0)
        .collect();
    Some(String::from_utf16_lossy(&wide))
}

#[allow(dead_code)]
pub fn module_path() -> Option<PathBuf> {
    let mut buffer = [0u16; 1024];
    // SAFETY: buffer is a fixed, writable UTF-16 buffer.
    let len = unsafe { GetModuleFileNameW(None, &mut buffer) } as usize;
    (len > 0).then(|| PathBuf::from(String::from_utf16_lossy(&buffer[..len])))
}

#[allow(dead_code)]
fn _pcwstr_marker(_: PCWSTR) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enabled_gates_activities() {
        let e = Enabled {
            music: false,
            ..Enabled::default()
        };
        assert!(!e.allows(ActivityKind::Music));
        assert!(e.allows(ActivityKind::Call));
    }

    #[test]
    fn defaults_are_sane() {
        let s = Settings::default();
        assert_eq!(s.slot_offset_dip, 0);
        // Source D is opt-in: the notification database stays untouched.
        assert!(!s.call_use_wpn_db);
        // §6: the stepper starts at 15 minutes and clamps to 1..=180.
        assert_eq!(s.timer_minutes, design::TIMER_DEFAULT_MINUTES);
        assert_eq!(design::clamp_minutes(0), design::TIMER_MIN_MINUTES);
        assert_eq!(design::clamp_minutes(5000), design::TIMER_MAX_MINUTES);
        assert_eq!(design::clamp_minutes(42), 42);
    }

    #[test]
    fn taskbar_mode_round_trips_through_its_key() {
        for mode in TaskbarMode::all() {
            assert_eq!(TaskbarMode::parse(mode.key()), Some(mode));
            assert_eq!(TaskbarMode::from_code(mode.code()), mode);
            assert!(!mode.label().is_empty());
        }
        // A hand-edited or future value must not break loading.
        assert_eq!(TaskbarMode::parse("quantum"), None);
        assert_eq!(TaskbarMode::from_code(99), TaskbarMode::Auto);
        assert_eq!(Settings::default().taskbar_mode, TaskbarMode::Auto);
    }
}
