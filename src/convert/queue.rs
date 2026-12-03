//! queue.rs — the §3.5 job queue.
//!
//! One heavy conversion (video) at a time; up to three light ones run beside
//! it. The `Parallel jobs` setting caps the total (1–4). Every job owns a
//! private workspace, a cancellation token, a 120 s no-progress watchdog and a
//! capped, throttled progress stream. Output is copied into the destination
//! under a temp name and moved into the first free `name (n).ext`; an existing
//! file is never replaced.
//!
//! The queue is UI-agnostic: it reports rows and `Changed` events, and the
//! Convert card (built after the design hand-off) only renders them.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::core::HSTRING;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

use crate::convert::native;
use crate::engines::ffmpeg;
use crate::engines::output::{self, Workspace};
use crate::engines::{
    exec, CancelToken, CapabilityTable, EngineError, EngineId, EnginePaths, EngineSnapshot,
};
use crate::recipe::{self, Args, Category, Progress, Recipe, Value};

/// A finished row is kept for the Convert card's Done list; older rows fall
/// off (§3.5).
pub const MAX_FINISHED: usize = 20;
/// A step that reports nothing for this long is killed.
pub const WATCHDOG: Duration = Duration::from_secs(120);
/// The UI never sees more than four progress updates per second (§3.5).
pub const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);
/// A hard ceiling so a broken engine cannot outlive the app; the watchdog is
/// the real limit for a working one.
const HARD_TIMEOUT: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Queued,
    Running,
    Done,
    Failed,
    Cancelled,
}

impl State {
    pub fn is_finished(self) -> bool {
        matches!(self, State::Done | State::Failed | State::Cancelled)
    }
}

/// One row the Convert card can draw. `fraction` is only meaningful while
/// `state == Running`.
#[derive(Debug, Clone)]
pub struct Row {
    pub id: u64,
    pub recipe: String,
    pub title: String,
    pub input_name: String,
    pub state: State,
    pub fraction: Option<f32>,
    pub output: Option<PathBuf>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Any row changed; read `Queue::rows` for the new state.
    Changed,
}

#[derive(Debug, Clone)]
struct Job {
    id: u64,
    recipe: String,
    title: String,
    heavy: bool,
    inputs: Vec<PathBuf>,
    destination: PathBuf,
    values: Vec<(String, Value)>,
}

#[derive(Default)]
struct Book {
    pending: VecDeque<Job>,
    running: Vec<Running>,
    live: Vec<Row>,
    finished: VecDeque<Row>,
}

struct Running {
    id: u64,
    heavy: bool,
    cancel: CancelToken,
}

struct Shared {
    state: Mutex<Book>,
    ready: Condvar,
    caps: CapabilityTable,
    paths: EnginePaths,
    parallel: usize,
    events: mpsc::SyncSender<Event>,
    next_id: AtomicU64,
    shutdown: AtomicBool,
}

impl Shared {
    fn notify(&self) {
        // A full channel means the UI is already going to redraw; dropping an
        // event is harmless because rows carry the whole state.
        let _ = self.events.try_send(Event::Changed);
    }
}

pub struct Queue {
    shared: Arc<Shared>,
    workers: Vec<JoinHandle<()>>,
}

impl Queue {
    /// Starts the workers. The receiver carries coalesced change events; the
    /// card redraws from `rows()` and never blocks the UI thread.
    pub fn start(snapshot: EngineSnapshot, parallel_jobs: u8) -> (Self, mpsc::Receiver<Event>) {
        let (events, receiver) = mpsc::sync_channel(64);
        let parallel = parallel_jobs.clamp(1, 4) as usize;
        let shared = Arc::new(Shared {
            state: Mutex::new(Book::default()),
            ready: Condvar::new(),
            caps: snapshot.capabilities,
            paths: snapshot.paths,
            parallel,
            events,
            next_id: AtomicU64::new(1),
            shutdown: AtomicBool::new(false),
        });
        let mut workers = Vec::with_capacity(parallel);
        for index in 0..parallel {
            let shared = shared.clone();
            let handle = std::thread::Builder::new()
                .name(format!("taskbar-island-convert-{index}"))
                .spawn(move || worker(shared))
                .expect("convert worker");
            workers.push(handle);
        }
        (Self { shared, workers }, receiver)
    }

    /// Queues one recipe run. `values` overrides the recipe defaults; unknown
    /// names are ignored, so a stale remembered value cannot break a job.
    pub fn enqueue(
        &self,
        recipe_id: &str,
        inputs: Vec<PathBuf>,
        destination: PathBuf,
        values: Vec<(String, Value)>,
    ) -> Result<u64, String> {
        let recipe = recipe::registry()
            .by_id(recipe_id)
            .ok_or_else(|| format!("unknown recipe {recipe_id}"))?;
        if inputs.is_empty() {
            return Err("No input file.".into());
        }
        if recipe.best_engine(&self.shared.caps).is_none() {
            return Err("The engine for this recipe is not installed.".into());
        }
        let id = self.shared.next_id.fetch_add(1, Ordering::Relaxed);
        let input_name = inputs[0]
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let job = Job {
            id,
            recipe: recipe.id.clone(),
            title: recipe.title.clone(),
            heavy: recipe.category == Category::Video,
            inputs,
            destination,
            values,
        };
        let mut state = self.shared.state.lock().expect("queue state");
        state.live.push(Row {
            id,
            recipe: job.recipe.clone(),
            title: job.title.clone(),
            input_name,
            state: State::Queued,
            fraction: None,
            output: None,
            error: None,
        });
        state.pending.push_back(job);
        drop(state);
        self.shared.ready.notify_all();
        self.shared.notify();
        Ok(id)
    }

    pub fn cancel(&self, id: u64) {
        let mut state = self.shared.state.lock().expect("queue state");
        if let Some(index) = state.pending.iter().position(|job| job.id == id) {
            let job = state.pending.remove(index).expect("pending job");
            state.live.retain(|row| row.id != id);
            push_finished(
                &mut state,
                Row {
                    id,
                    recipe: job.recipe,
                    title: job.title,
                    input_name: job
                        .inputs
                        .first()
                        .and_then(|path| path.file_name())
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    state: State::Cancelled,
                    fraction: None,
                    output: None,
                    error: None,
                },
            );
        } else if let Some(running) = state.running.iter().find(|running| running.id == id) {
            running.cancel.cancel();
        }
        drop(state);
        self.shared.notify();
    }

    pub fn cancel_all(&self) {
        let mut state = self.shared.state.lock().expect("queue state");
        let pending: Vec<Job> = state.pending.drain(..).collect();
        for job in pending {
            state.live.retain(|row| row.id != job.id);
            push_finished(
                &mut state,
                Row {
                    id: job.id,
                    recipe: job.recipe,
                    title: job.title,
                    input_name: job
                        .inputs
                        .first()
                        .and_then(|path| path.file_name())
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    state: State::Cancelled,
                    fraction: None,
                    output: None,
                    error: None,
                },
            );
        }
        for running in &state.running {
            running.cancel.cancel();
        }
        drop(state);
        self.shared.notify();
    }

    /// Live rows first (queued/running, in queue order), then the last 20
    /// finished rows newest-first.
    pub fn rows(&self) -> Vec<Row> {
        let state = self.shared.state.lock().expect("queue state");
        let mut rows = state.live.clone();
        rows.extend(state.finished.iter().rev().cloned());
        rows
    }

    /// The pill's running percentage: the mean of the running rows.
    pub fn running_fraction(&self) -> Option<f32> {
        let state = self.shared.state.lock().expect("queue state");
        let fractions: Vec<f32> = state
            .live
            .iter()
            .filter(|row| row.state == State::Running)
            .filter_map(|row| row.fraction)
            .collect();
        if fractions.is_empty() {
            return None;
        }
        Some(fractions.iter().sum::<f32>() / fractions.len() as f32)
    }

    pub fn parallel_jobs(&self) -> usize {
        self.shared.parallel
    }

    /// Nothing queued or running: every worker is blocked on the condvar and
    /// the queue can be dropped and rebuilt against a new engine matrix.
    pub fn is_idle(&self) -> bool {
        let state = self.shared.state.lock().expect("queue state");
        state.pending.is_empty() && state.running.is_empty() && state.live.is_empty()
    }
}

impl Drop for Queue {
    fn drop(&mut self) {
        self.shared.shutdown.store(true, Ordering::SeqCst);
        {
            let state = self.shared.state.lock().expect("queue state");
            for running in &state.running {
                running.cancel.cancel();
            }
        }
        self.shared.ready.notify_all();
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

fn push_finished(state: &mut Book, row: Row) {
    state.finished.push_back(row);
    while state.finished.len() > MAX_FINISHED {
        state.finished.pop_front();
    }
}

fn worker(shared: Arc<Shared>) {
    loop {
        let job = {
            let mut state = shared.state.lock().expect("queue state");
            loop {
                if shared.shutdown.load(Ordering::SeqCst) {
                    return;
                }
                if let Some(job) = take_runnable(&mut state, shared.parallel) {
                    break job;
                }
                state = shared.ready.wait(state).expect("queue wait");
            }
        };
        let cancel = CancelToken::new();
        crate::log::log(&format!(
            "convert.start: {} ({} input{})",
            job.recipe,
            job.inputs.len(),
            if job.inputs.len() == 1 { "" } else { "s" }
        ));
        {
            let mut state = shared.state.lock().expect("queue state");
            state.running.push(Running {
                id: job.id,
                heavy: job.heavy,
                cancel: cancel.clone(),
            });
            if let Some(row) = state.live.iter_mut().find(|row| row.id == job.id) {
                row.state = State::Running;
            }
        }
        shared.notify();

        let mut last_emit = Instant::now();
        let result = execute(&shared, &job, &cancel, &mut |fraction| {
            let now = Instant::now();
            if fraction.is_none() && now.duration_since(last_emit) < PROGRESS_INTERVAL {
                return;
            }
            if now.duration_since(last_emit) < PROGRESS_INTERVAL {
                return;
            }
            last_emit = now;
            let mut state = shared.state.lock().expect("queue state");
            if let Some(row) = state.live.iter_mut().find(|row| row.id == job.id) {
                row.fraction = fraction;
            }
            drop(state);
            shared.notify();
        });

        let mut state = shared.state.lock().expect("queue state");
        state.running.retain(|running| running.id != job.id);
        state.live.retain(|row| row.id != job.id);
        let input_name = job
            .inputs
            .first()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let row = match result {
            Ok(path) => Row {
                id: job.id,
                recipe: job.recipe,
                title: job.title,
                input_name,
                state: State::Done,
                fraction: Some(1.0),
                output: Some(path),
                error: None,
            },
            Err(error) => Row {
                id: job.id,
                recipe: job.recipe,
                title: job.title,
                input_name,
                state: if error.cancelled {
                    State::Cancelled
                } else {
                    State::Failed
                },
                fraction: None,
                output: None,
                error: (!error.cancelled).then_some(error.message),
            },
        };
        // One line per job, so a "nothing happened" report has a trail and the
        // E2E can prove the run it drove. Failures keep the engine's own words.
        match row.state {
            State::Done => crate::log::log(&format!(
                "convert.done: {} -> {}",
                row.recipe,
                row.output
                    .as_deref()
                    .and_then(std::path::Path::file_name)
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default()
            )),
            State::Failed => crate::log::log(&format!(
                "convert.failed: {}: {}",
                row.recipe,
                row.error.as_deref().unwrap_or_default()
            )),
            State::Cancelled => crate::log::log(&format!("convert.cancelled: {}", row.recipe)),
            _ => {}
        }
        push_finished(&mut state, row);
        drop(state);
        shared.ready.notify_all();
        shared.notify();
    }
}

/// Picks the first pending job that fits an empty slot. A heavy job never runs
/// beside another heavy one; light jobs stop at three even when the total
/// setting is four.
fn take_runnable(state: &mut Book, parallel: usize) -> Option<Job> {
    if state.running.len() >= parallel {
        return None;
    }
    let heavy = state.running.iter().filter(|running| running.heavy).count();
    let light = state.running.len() - heavy;
    let index = state
        .pending
        .iter()
        .position(|job| if job.heavy { heavy == 0 } else { light < 3 })?;
    state.pending.remove(index)
}

struct JobError {
    cancelled: bool,
    message: String,
}

fn failed(message: impl Into<String>) -> JobError {
    JobError {
        cancelled: false,
        message: message.into(),
    }
}

fn cancelled() -> JobError {
    JobError {
        cancelled: true,
        message: String::new(),
    }
}

fn execute(
    shared: &Shared,
    job: &Job,
    cancel: &CancelToken,
    progress: &mut dyn FnMut(Option<f32>),
) -> Result<PathBuf, JobError> {
    let registry = recipe::registry();
    let recipe = registry
        .by_id(&job.recipe)
        .ok_or_else(|| failed("This recipe is no longer available."))?;
    if recipe.best_engine(&shared.caps).is_none() {
        return Err(failed("The engine for this recipe is not installed."));
    }
    let input = job.inputs.first().ok_or_else(|| failed("No input file."))?;
    let extension = output_extension(recipe, input);
    let stem = input
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "converted".into());
    let destination = if job.destination.is_dir() {
        job.destination.clone()
    } else {
        input
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."))
    };
    check_space(&destination, &job.inputs, recipe, &job.values)?;

    let workspace = Workspace::new().map_err(|error| failed(error.to_string()))?;
    let staged = workspace.join(&format!("out.{extension}"));
    let mut values = merge_values(recipe, &job.values);
    // §3.4: OCR language lists come only from `tesseract --list-langs`. With no
    // remembered choice, the probe's first language is the honest default.
    for option in &recipe.options {
        if option.kind != recipe::OptionKind::LanguageMulti {
            continue;
        }
        let empty = matches!(
            values.iter().find(|(key, _)| key == &option.name),
            Some((_, Value::List(items))) if items.is_empty()
        );
        if !empty {
            continue;
        }
        let first = shared
            .caps
            .get(EngineId::Tesseract)
            .ocr_languages
            .first()
            .cloned();
        if let (Some(first), Some(slot)) = (
            first,
            values.iter_mut().find(|(key, _)| key == &option.name),
        ) {
            slot.1 = Value::List(vec![first]);
        }
    }
    let duration =
        if uses_placeholder(recipe, "video_bitrate") || uses_placeholder(recipe, "duration_s") {
            let ffmpeg = shared
                .paths
                .location(EngineId::Ffmpeg)
                .ok_or_else(|| failed("FFmpeg is needed to read the video's duration."))?;
            let media = ffmpeg::probe_media(ffmpeg, input, cancel);
            // A cancel lands on the probe too: it must read as Cancelled, not
            // as "the duration couldn't be read" (§3.5).
            if media.is_none() && cancel.is_cancelled() {
                return Err(cancelled());
            }
            media
                .and_then(|media| media.duration)
                .map(|duration| duration.as_secs_f64())
        } else {
            None
        };
    let computed = computed_values(recipe, &values, duration, &workspace, input)?;
    let caps = recipe::capability_names(&shared.caps);
    enforce_enable_if(recipe, &mut values, &caps);
    let args = Args {
        input,
        inputs: &job.inputs,
        output: &staged,
        values: &values,
        computed: &computed,
        caps: &caps,
    };

    let phases = recipe.steps.len().max(1);
    // A native step delivers its own output (a folder, or several files
    // beside an archive) instead of leaving one staged file behind.
    let mut delivered: Option<PathBuf> = None;
    for (phase_index, phase) in recipe.steps.iter().enumerate() {
        for step in phase {
            if cancel.is_cancelled() {
                return Err(cancelled());
            }
            // Our own code: no executable to locate, no argv to build, no
            // watchdog to arm. The operation writes the staged file or puts
            // its output in place itself.
            if step.engine == EngineId::Native {
                let op = step
                    .native
                    .as_deref()
                    .ok_or_else(|| failed("This step names no native operation."))?;
                match native::run(op, &staged, &job.inputs, cancel) {
                    Ok(native::Produced::Staged) => {}
                    Ok(native::Produced::Delivered(path)) => delivered = Some(path),
                    Err(message) => {
                        if cancel.is_cancelled() {
                            return Err(cancelled());
                        }
                        return Err(failed(message));
                    }
                }
                continue;
            }
            let located = shared
                .paths
                .location(step.engine)
                .ok_or_else(|| failed("The engine for this recipe is not installed."))?;
            // A family engine (Poppler) points at one member only; a step that
            // names a sibling tool swaps it in here, once (§3.1 `tool`).
            let owned;
            let exe = match &step.tool {
                Some(tool) => {
                    let sibling = located.with_file_name(tool);
                    if !sibling.is_file() {
                        return Err(failed(format!("{tool} is missing from the engine folder.")));
                    }
                    owned = sibling;
                    &owned
                }
                None => located,
            };
            let mut argv = recipe.build_argv(step, &args).map_err(failed)?;
            if step.engine == EngineId::Ffmpeg && recipe.progress != Progress::None {
                argv.insert(0, "-nostats".into());
                argv.insert(0, "pipe:1".into());
                argv.insert(0, "-progress".into());
            }
            let argv: Vec<OsString> = argv.into_iter().map(OsString::from).collect();

            // A step that writes a folder (`folder` set) names the directory
            // in `produce`; it has to exist before the engine starts, so a
            // failed run leaves an empty folder behind instead of nothing.
            let produced = match &step.produce {
                Some(produce) => {
                    let path = PathBuf::from(recipe.expand(produce, &args).map_err(failed)?);
                    if step.folder.is_some() {
                        fs::create_dir_all(&path).map_err(|error| {
                            failed(format!("The temp folder couldn't be created: {error}."))
                        })?;
                    }
                    Some(path)
                }
                None => None,
            };

            let last_activity = Arc::new(Mutex::new(Instant::now()));
            let watchdog = Watchdog::start(cancel.clone(), last_activity.clone());
            let base = phase_index as f32 / phases as f32;
            let span = 1.0 / phases as f32;
            let total = duration;
            let mut on_line = |line: &str| {
                *last_activity.lock().expect("watchdog") = Instant::now();
                if let (Some(seconds), Some(total)) = (ffmpeg::progress_seconds(line), total) {
                    if total > 0.0 {
                        let fraction = (seconds / total).clamp(0.0, 1.0) as f32;
                        progress(Some(base + span * fraction));
                    }
                }
            };
            let result = exec::run(
                &exec::Spec {
                    exe,
                    args: &argv,
                    dir: workspace.dir(),
                    timeout: HARD_TIMEOUT,
                },
                cancel,
                &mut on_line,
            );
            watchdog.disarm();
            match result {
                Ok(_) => {}
                Err(EngineError::Cancelled) => return Err(cancelled()),
                Err(error) => return Err(failed(error.to_string())),
            }

            if let Some(produced) = &produced {
                // Split pages, extracted images and rendered slides are a
                // directory: it is moved beside the input as `name_<word>`
                // instead of being copied file by file.
                if step.folder.is_some() {
                    let empty = fs::read_dir(produced)
                        .map_err(|error| failed(format!("The output couldn't be read: {error}.")))?
                        .next()
                        .is_none();
                    if empty {
                        return Err(failed("The engine produced no output."));
                    }
                    let label = step.folder.as_deref().unwrap_or("files");
                    let (path, _) =
                        output::deliver_folder_named_in(Some(&destination), produced, input, label)
                            .map_err(failed)?;
                    delivered = Some(path);
                    continue;
                }
                if !produced.is_file() {
                    return Err(failed("The engine produced no output."));
                }
                fs::copy(produced, &staged)
                    .map_err(|error| failed(format!("The file couldn't be written: {error}.")))?;
            }
        }
        progress(Some((phase_index + 1) as f32 / phases as f32));
    }

    if let Some(path) = delivered {
        return Ok(path);
    }
    if !staged.is_file() {
        return Err(failed("The engine produced no output."));
    }
    deliver(&staged, &destination, &stem, &extension).map_err(failed)
}

fn output_extension(recipe: &Recipe, input: &Path) -> String {
    if recipe.output_ext == "{ext}" {
        input
            .extension()
            .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
            .filter(|ext| !ext.is_empty())
            .unwrap_or_else(|| "bin".into())
    } else {
        recipe.output_ext.clone()
    }
}

fn merge_values(recipe: &Recipe, overrides: &[(String, Value)]) -> Vec<(String, Value)> {
    let mut values = recipe.defaults();
    for (name, value) in overrides {
        if let Some(slot) = values.iter_mut().find(|(key, _)| key == name) {
            slot.1 = value.clone();
        }
    }
    values
}

/// §3.4: an option gated on a probed capability (`enable_if`) falls back to
/// its default when the capability is gone, so a remembered "use the GPU"
/// can never reach an encoder the last probe could not prove.
fn enforce_enable_if(recipe: &Recipe, values: &mut [(String, Value)], caps: &[String]) {
    for option in &recipe.options {
        let Some(recipe::Condition::Capability(name)) = &option.enable_if else {
            continue;
        };
        if caps.iter().any(|cap| cap == name) {
            continue;
        }
        if let Some((_, slot)) = values.iter_mut().find(|(key, _)| key == &option.name) {
            if slot.truthy() {
                *slot = option.default.clone();
            }
        }
    }
}

fn option_number(values: &[(String, Value)], name: &str) -> Option<f64> {
    match values.iter().find(|(key, _)| key == name).map(|(_, v)| v) {
        Some(Value::Num(number)) => Some(*number),
        Some(Value::Str(text)) => text.parse().ok(),
        _ => None,
    }
}

/// §3.4: `video_bitrate = target × 8 / duration − audio_bitrate`, minus 3 %
/// for container overhead, in kbps.
fn target_bitrate_kbps(target_mb: f64, duration_s: f64, audio_kbps: f64) -> Option<u32> {
    if target_mb <= 0.0 || duration_s <= 0.0 {
        return None;
    }
    let total_kbps = target_mb * 8.0 * 1024.0 * 1024.0 / duration_s / 1000.0;
    let video = (total_kbps - audio_kbps) * 0.97;
    (video >= 16.0).then_some(video.round() as u32)
}

fn computed_values(
    recipe: &Recipe,
    values: &[(String, Value)],
    duration: Option<f64>,
    workspace: &Workspace,
    input: &Path,
) -> Result<Vec<(String, String)>, JobError> {
    let mut computed = vec![
        (
            "tmp_dir".to_string(),
            workspace.dir().to_string_lossy().into_owned(),
        ),
        (
            "in_stem".to_string(),
            input
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default(),
        ),
    ];
    if let Some(duration) = duration {
        computed.push(("duration_s".to_string(), format!("{duration:.3}")));
    }
    if uses_placeholder(recipe, "video_bitrate") {
        let duration = duration.ok_or_else(|| {
            failed("The video's duration couldn't be read, so the size can't be targeted.")
        })?;
        let target = option_number(values, "size_target")
            .ok_or_else(|| failed("The target size is missing."))?;
        let audio = option_number(values, "audio_bitrate").unwrap_or(128.0);
        let bitrate = target_bitrate_kbps(target, duration, audio)
            .ok_or_else(|| failed("The target size is too small for this video's length."))?;
        computed.push(("video_bitrate".to_string(), bitrate.to_string()));
    }
    if recipe.option("password").is_some() {
        let secret = match values.iter().find(|(key, _)| key == "password") {
            Some((_, Value::Str(text))) => text.clone(),
            _ => String::new(),
        };
        if secret.is_empty() {
            return Err(failed("Enter the PDF password."));
        }
        // §3.8: the secret travels in a per-job file under the user's own
        // app-data ACL, never on the command line and never in the log.
        let path = workspace.join("password.txt");
        fs::write(&path, secret.as_bytes())
            .map_err(|error| failed(format!("The password file couldn't be written: {error}.")))?;
        computed.push((
            "password_file".to_string(),
            path.to_string_lossy().into_owned(),
        ));
    }
    Ok(computed)
}

/// Whether any step (or a `produce` path) names this placeholder.
fn uses_placeholder(recipe: &Recipe, name: &str) -> bool {
    let needle = format!("{{{name}}}");
    let token_uses = |token: &recipe::Token| match token {
        recipe::Token::Literal(text) => text.contains(&needle),
        recipe::Token::When {
            then, otherwise, ..
        } => then
            .iter()
            .chain(otherwise)
            .any(|text| text.contains(&needle)),
    };
    recipe.steps.iter().flatten().any(|step| {
        step.argv.iter().any(token_uses)
            || step
                .produce
                .as_ref()
                .is_some_and(|produce| produce.contains(&needle))
    })
}

fn check_space(
    destination: &Path,
    inputs: &[PathBuf],
    recipe: &Recipe,
    values: &[(String, Value)],
) -> Result<(), JobError> {
    let Some(free) = free_bytes(destination) else {
        return Ok(());
    };
    let target_bytes =
        option_number(values, "size_target").map(|mb| (mb * 1024.0 * 1024.0 * 1.05) as u64);
    let needed = match target_bytes {
        Some(bytes) => bytes,
        None => inputs
            .iter()
            .filter_map(|path| fs::metadata(path).ok())
            .map(|metadata| metadata.len().saturating_mul(2))
            .max()
            .unwrap_or(0),
    }
    .saturating_add(32 * 1024 * 1024);
    if free < needed {
        return Err(failed(format!(
            "Not enough free space: {:.1} MB is needed.",
            needed as f64 / (1024.0 * 1024.0)
        )));
    }
    let _ = recipe;
    Ok(())
}

fn free_bytes(dir: &Path) -> Option<u64> {
    let wide = HSTRING::from(dir.as_os_str());
    let mut free = 0u64;
    // SAFETY: the path is NUL-terminated for the call; `free` is a valid out
    // pointer. The other two outputs are optional.
    let result = unsafe { GetDiskFreeSpaceExW(&wide, Some(&mut free), None, None) };
    result.ok().map(|_| free)
}

/// Copies the finished file into the destination under `name.tmp-<random>.ext`
/// and moves it into the first free `stem.ext`, `stem (1).ext`, … Nothing that
/// already exists is replaced.
fn deliver(
    staged: &Path,
    destination: &Path,
    stem: &str,
    extension: &str,
) -> Result<PathBuf, String> {
    let mut random = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(1)
        | 1;
    for index in 0..1000u32 {
        let name = if index == 0 {
            format!("{stem}.{extension}")
        } else {
            format!("{stem} ({index}).{extension}")
        };
        let candidate = destination.join(&name);
        if candidate.exists() {
            continue;
        }
        random = random
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        let temp = destination.join(format!("{stem}.tmp-{random:016x}.{extension}"));
        fs::copy(staged, &temp)
            .map_err(|error| format!("The file couldn't be written: {error}."))?;
        match output::move_new(&temp, &candidate) {
            Ok(()) => return Ok(candidate),
            Err(output::MoveError::Exists) => {
                let _ = fs::remove_file(&temp);
                continue;
            }
            Err(output::MoveError::Failed(reason)) => {
                let _ = fs::remove_file(&temp);
                return Err(reason);
            }
        }
    }
    Err("There are too many files with this name.".into())
}

/// A step that goes quiet for `WATCHDOG` is cancelled. The thread wakes four
/// times a second, sees `done` and exits without being joined; joining would
/// add a sleep to every successful step.
struct Watchdog {
    done: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Watchdog {
    fn start(cancel: CancelToken, last_activity: Arc<Mutex<Instant>>) -> Self {
        let done = Arc::new(AtomicBool::new(false));
        let flag = done.clone();
        let handle = std::thread::Builder::new()
            .name("taskbar-island-watchdog".into())
            .spawn(move || {
                while !flag.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(250));
                    let idle = last_activity
                        .lock()
                        .map(|last| last.elapsed())
                        .unwrap_or_default();
                    if idle >= WATCHDOG {
                        cancel.cancel();
                        break;
                    }
                }
            })
            .ok();
        Self { done, handle }
    }

    fn disarm(mut self) {
        self.done.store(true, Ordering::Relaxed);
        // Dropping the handle detaches; the thread exits within 250 ms.
        self.handle.take();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("queue-tests")
            .join(format!("{name}-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn bitrate_formula_matches_the_spec() {
        // 25 MB over 60 s = 3495.25 kbps total; minus 128 kbps audio, minus
        // 3 % overhead.
        assert_eq!(target_bitrate_kbps(25.0, 60.0, 128.0), Some(3266));
        assert_eq!(target_bitrate_kbps(0.0, 60.0, 128.0), None);
        assert_eq!(target_bitrate_kbps(25.0, 0.0, 128.0), None);
        // A target too small for its duration has no honest bitrate.
        assert_eq!(target_bitrate_kbps(1.0, 3600.0, 128.0), None);
    }

    #[test]
    fn delivery_never_overwrites() {
        let dir = scratch("delivery");
        let staged = dir.join("staged.bin");
        fs::write(&staged, b"one").unwrap();
        let first = deliver(&staged, &dir, "clip", "mp4").unwrap();
        assert_eq!(first.file_name().unwrap(), "clip.mp4");
        fs::write(&staged, b"two").unwrap();
        let second = deliver(&staged, &dir, "clip", "mp4").unwrap();
        assert_eq!(second.file_name().unwrap(), "clip (1).mp4");
        assert_eq!(fs::read(&first).unwrap(), b"one");
        assert_eq!(fs::read(&second).unwrap(), b"two");
    }

    #[test]
    fn heavy_jobs_never_run_together_and_light_stop_at_three() {
        let mut state = Book::default();
        let job = |id: u64, heavy: bool| Job {
            id,
            recipe: "test".into(),
            title: "Test".into(),
            heavy,
            inputs: Vec::new(),
            destination: PathBuf::new(),
            values: Vec::new(),
        };
        state.pending.push_back(job(1, true));
        state.pending.push_back(job(2, true));
        state.pending.push_back(job(3, false));

        let first = take_runnable(&mut state, 4).unwrap();
        assert!(first.heavy);
        state.running.push(Running {
            id: first.id,
            heavy: true,
            cancel: CancelToken::new(),
        });
        // The second heavy waits, but the light job may start.
        let second = take_runnable(&mut state, 4).unwrap();
        assert_eq!(second.id, 3);
        state.running.push(Running {
            id: second.id,
            heavy: false,
            cancel: CancelToken::new(),
        });
        // The first heavy job is still running, so the second heavy waits
        // even though a parallel slot is free.
        assert!(take_runnable(&mut state, 4).is_none());
        // It finishes; now the second heavy may start.
        state.running.retain(|running| running.id != first.id);
        assert_eq!(take_runnable(&mut state, 4).map(|job| job.id), Some(2));
    }

    #[test]
    fn gpu_falls_back_when_the_probe_loses_the_encoder() {
        let registry = recipe::registry();
        let compress = registry.by_id("video.compress.h264").expect("crf compress");
        let hardware_of = |values: &[(String, Value)]| {
            values
                .iter()
                .find(|(key, _)| key == "hardware")
                .map(|(_, value)| value.clone())
        };

        // Remembered "use the GPU", but the current probe proved no encoder:
        // the job runs on the software branch instead of failing.
        let gpu_on = vec![("hardware".to_string(), Value::Bool(true))];
        let mut lost = merge_values(compress, &gpu_on);
        enforce_enable_if(compress, &mut lost, &[]);
        assert_eq!(hardware_of(&lost), Some(Value::Bool(false)));

        // The test encode passed: the remembered choice stands.
        let mut kept = merge_values(compress, &gpu_on);
        enforce_enable_if(compress, &mut kept, &["hw_encoder:h264".into()]);
        assert_eq!(hardware_of(&kept), Some(Value::Bool(true)));

        // An option without a capability gate is left alone.
        let small = vec![("quality".to_string(), Value::Str("small".into()))];
        let untouched = merge_values(compress, &small);
        let mut no_gates = untouched.clone();
        enforce_enable_if(compress, &mut no_gates, &[]);
        assert_eq!(no_gates, untouched);
    }

    /// §4 integration: one real conversion through the whole queue (workspace,
    /// argv, delivery). Without the engines pack it prints a SKIP line and
    /// passes, exactly like the golden rows.
    #[test]
    fn image_to_png_runs_end_to_end_when_ffmpeg_is_installed() {
        let set = crate::engines::EngineSet::load(crate::engines::engines_dir());
        let snapshot = set.snapshot();
        if !snapshot.capabilities.installed(EngineId::Ffmpeg) {
            println!(
                "SKIP queue image.to.png: ffmpeg not installed (ENGINES_DIR = {})",
                crate::engines::engines_dir().display()
            );
            return;
        }

        let input = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/alpha.png");
        let out_dir = scratch("queue-run");
        let _ = fs::remove_dir_all(&out_dir);
        fs::create_dir_all(&out_dir).unwrap();

        let (queue, events) = Queue::start(snapshot, 2);
        let id = queue
            .enqueue("image.to.png", vec![input], out_dir.clone(), Vec::new())
            .expect("enqueue");

        // The worker's change events wake us; the queue itself is never polled
        // on a timer.
        let deadline = Instant::now() + Duration::from_secs(90);
        let row = loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            assert!(!remaining.is_zero(), "image.to.png did not finish in 90 s");
            let _ = events.recv_timeout(remaining);
            if let Some(row) = queue.rows().into_iter().find(|row| row.id == id) {
                if row.state.is_finished() {
                    break row;
                }
            }
        };
        assert_eq!(row.state, State::Done, "error: {:?}", row.error);
        let output = row.output.expect("output path");
        assert!(output.is_file(), "{} is missing", output.display());
        assert_eq!(output.file_name().unwrap().to_string_lossy(), "alpha.png");
        let _ = fs::remove_dir_all(&out_dir);
    }

    /// §4: compress-to-size lands within 5 % of 8 / 25 / 50 MB through the
    /// real two-pass recipe — probe, bitrate formula, passes and delivery.
    /// The 60 s noisy source is generated once into `target/size-test/`;
    /// without ffmpeg the test prints a SKIP line and passes.
    #[test]
    fn compress_to_size_lands_within_five_percent() {
        let set = crate::engines::EngineSet::load(crate::engines::engines_dir());
        let snapshot = set.snapshot();
        if !snapshot.capabilities.installed(EngineId::Ffmpeg) {
            println!(
                "SKIP compress-to-size: ffmpeg not installed (ENGINES_DIR = {})",
                crate::engines::engines_dir().display()
            );
            return;
        }
        let ffmpeg = snapshot
            .paths
            .location(EngineId::Ffmpeg)
            .map(Path::to_path_buf)
            .expect("ffmpeg path");

        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/size-test");
        fs::create_dir_all(&dir).unwrap();
        let source = dir.join("source.mp4");
        if !source.is_file() {
            let made = std::process::Command::new(&ffmpeg)
                .args([
                    "-y",
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=size=640x360:rate=30:duration=60",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=frequency=440:duration=60",
                    "-vf",
                    "noise=alls=8:allf=t",
                    "-c:v",
                    "libx264",
                    "-preset",
                    "veryfast",
                    "-crf",
                    "20",
                    "-pix_fmt",
                    "yuv420p",
                    "-c:a",
                    "aac",
                    "-b:a",
                    "128k",
                    "-shortest",
                ])
                .arg(&source)
                .status()
                .map(|status| status.success())
                .unwrap_or(false);
            if !made {
                println!("SKIP compress-to-size: could not generate the source video");
                return;
            }
        }

        let out_dir = dir.join("out");
        let (queue, events) = Queue::start(snapshot, 1);
        for target_mb in [8.0, 25.0, 50.0] {
            let _ = fs::remove_dir_all(&out_dir);
            fs::create_dir_all(&out_dir).unwrap();
            let values = vec![("size_target".to_string(), Value::Num(target_mb))];
            let id = queue
                .enqueue(
                    "video.compress.h264.two-pass",
                    vec![source.clone()],
                    out_dir.clone(),
                    values,
                )
                .expect("enqueue");

            let deadline = Instant::now() + Duration::from_secs(600);
            let row = loop {
                let remaining = deadline.saturating_duration_since(Instant::now());
                assert!(
                    !remaining.is_zero(),
                    "{target_mb} MB did not finish in 600 s"
                );
                let _ = events.recv_timeout(remaining);
                if let Some(row) = queue.rows().into_iter().find(|row| row.id == id) {
                    if row.state.is_finished() {
                        break row;
                    }
                }
            };
            assert_eq!(row.state, State::Done, "{target_mb} MB: {:?}", row.error);

            let output = row.output.expect("output path");
            let bytes = fs::metadata(&output).map(|meta| meta.len()).unwrap_or(0);
            let target_bytes = (target_mb * 1024.0 * 1024.0) as u64;
            let offset = (bytes as f64 - target_bytes as f64) / target_bytes as f64;
            assert!(
                offset.abs() <= 0.05,
                "{target_mb} MB target produced {bytes} bytes ({offset:+.1} %)"
            );
        }
        let _ = fs::remove_dir_all(&out_dir);
    }

    /// §3.5: cancelling a running job kills it, and the destination is left
    /// exactly as it was — no temp file, no half-written output.
    #[test]
    fn cancel_mid_run_leaves_the_destination_untouched() {
        let set = crate::engines::EngineSet::load(crate::engines::engines_dir());
        let snapshot = set.snapshot();
        if !snapshot.capabilities.installed(EngineId::Ffmpeg) {
            println!(
                "SKIP cancel mid-run: ffmpeg not installed (ENGINES_DIR = {})",
                crate::engines::engines_dir().display()
            );
            return;
        }
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/size-test/source.mp4");
        if !source.is_file() {
            println!(
                "SKIP cancel mid-run: run compress_to_size first to generate {}",
                source.display()
            );
            return;
        }
        let out_dir = scratch("cancel-run");
        let _ = fs::remove_dir_all(&out_dir);
        fs::create_dir_all(&out_dir).unwrap();

        let (queue, events) = Queue::start(snapshot, 1);
        let id = queue
            .enqueue(
                "video.compress.h264.two-pass",
                vec![source],
                out_dir.clone(),
                vec![("size_target".to_string(), Value::Num(50.0))],
            )
            .expect("enqueue");

        // Wait until the engine is really encoding (progress ≥ 10 %), then
        // cancel — the §4 "cancel at 10 %" case, driven by events not a timer.
        let start_deadline = Instant::now() + Duration::from_secs(120);
        loop {
            let remaining = start_deadline.saturating_duration_since(Instant::now());
            assert!(!remaining.is_zero(), "the job never reported progress");
            let _ = events.recv_timeout(remaining);
            let encoding = queue.rows().iter().any(|row| {
                row.id == id
                    && row.state == State::Running
                    && row.fraction.is_some_and(|fraction| fraction >= 0.1)
            });
            if encoding {
                break;
            }
        }
        queue.cancel(id);

        let deadline = Instant::now() + Duration::from_secs(60);
        let row = loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            assert!(!remaining.is_zero(), "the cancelled job never finished");
            let _ = events.recv_timeout(remaining);
            if let Some(row) = queue.rows().into_iter().find(|row| row.id == id) {
                if row.state.is_finished() {
                    break row;
                }
            }
        };
        assert_eq!(row.state, State::Cancelled, "error: {:?}", row.error);
        assert!(row.output.is_none());
        let leftovers: Vec<_> = fs::read_dir(&out_dir)
            .expect("destination dir")
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name())
            .collect();
        assert!(
            leftovers.is_empty(),
            "the destination has {:?} left in it",
            leftovers
        );
    }

    #[test]
    fn empty_queue_reports_no_fraction() {
        let snapshot = EngineSnapshot::default();
        let (queue, _events) = Queue::start(snapshot, 2);
        assert_eq!(queue.running_fraction(), None);
        assert!(queue.rows().is_empty());
    }
}
