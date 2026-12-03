//! recipe.rs — the embedded, data-driven conversion registry (§3.1).
//!
//! Recipes live in `assets/recipes/*.json`, are compiled into the executable
//! with `include_str!`, and are validated at build time by `build.rs` running
//! the same `recipe_schema` check this module uses at runtime.
//!
//! Nothing here draws or schedules. The registry answers three questions:
//! which recipes exist, whether one is runnable on this machine (the probe's
//! capability table decides), and what the exact argv is. That last part is
//! why every recipe step is a token array: `{in}`/`{out}` and option values
//! are substituted into separate argv items, never into a shell string.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::OnceLock;

use crate::engines::{CapabilityTable, EngineCapabilities, EngineId};
use crate::json::{self, Json};

/// Every embedded recipe file. `build.rs` watches this directory, so editing a
/// recipe rebuilds the executable.
pub const SOURCES: &[(&str, &str)] = &[
    ("image", include_str!("../assets/recipes/image.json")),
    ("video", include_str!("../assets/recipes/video.json")),
    ("audio", include_str!("../assets/recipes/audio.json")),
    ("document", include_str!("../assets/recipes/document.json")),
    ("pdf", include_str!("../assets/recipes/pdf.json")),
    (
        "spreadsheet",
        include_str!("../assets/recipes/spreadsheet.json"),
    ),
    (
        "presentation",
        include_str!("../assets/recipes/presentation.json"),
    ),
    ("ocr", include_str!("../assets/recipes/ocr.json")),
];

// ------------------------------------------------------------------ enums

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// The six icon tiles on the Convert card.
    Quick,
    /// Everything behind "More", grouped by category.
    More,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Image,
    Video,
    Audio,
    Document,
    Pdf,
    Spreadsheet,
    Presentation,
    Ocr,
}

impl Category {
    pub const fn label(self) -> &'static str {
        match self {
            Category::Image => "Image",
            Category::Video => "Video",
            Category::Audio => "Audio",
            Category::Document => "Documents",
            Category::Pdf => "PDF",
            Category::Spreadsheet => "Spreadsheets",
            Category::Presentation => "Presentations",
            Category::Ocr => "Text recognition",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    Image,
    Video,
    Audio,
    Document,
    Pdf,
    Spreadsheet,
    Presentation,
    Archive,
    Text,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// FFmpeg with `-progress pipe:1 -nostats`.
    Ffmpeg,
    /// No parseable percentage; the row shows an indeterminate state.
    None,
    /// Per-phase progress (a two-pass encode counts each phase).
    Steps,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provenance {
    /// Taken from `docs/shelf-research/command-catalog.json`.
    Catalog,
    /// Authored here from the research notes (§1.3 "own recipe").
    Own,
}

/// A typed option value. The same shape holds defaults, remembered last-used
/// values and preset overrides.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Str(String),
    Num(f64),
    Bool(bool),
    List(Vec<String>),
    /// A `time_range` default: start and end seconds.
    Pair(f64, f64),
}

impl Value {
    /// The text a placeholder substitutes. `join` is the list separator
    /// (`+` for Tesseract languages, `,` elsewhere).
    pub fn text(&self, join: &str) -> Option<String> {
        match self {
            Value::Str(text) => Some(text.clone()),
            Value::Num(number) => Some(format_number(*number)),
            Value::Bool(flag) => Some(if *flag { "true" } else { "false" }.to_string()),
            Value::List(items) => Some(items.join(join)),
            Value::Pair(_, _) => None,
        }
    }

    /// Whether a bare `{option}` condition is "on".
    pub fn truthy(&self) -> bool {
        match self {
            Value::Str(text) => !text.is_empty(),
            Value::Num(number) => *number != 0.0,
            Value::Bool(flag) => *flag,
            Value::List(items) => !items.is_empty(),
            // A range is on when it actually narrows the file.
            Value::Pair(start, end) => start != end,
        }
    }
}

fn format_number(number: f64) -> String {
    if number.fract() == 0.0 && number.abs() < 9_007_199_254_740_992.0 {
        format!("{}", number as i64)
    } else {
        format!("{number}")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Condition {
    /// `{"option": "hardware"}` (truthy) or `{"option": "mode", "equals": "size"}`.
    Option { name: String, equals: Option<Value> },
    /// `{"capability": "hw_encoder:h264"}` — a probed capability.
    Capability(String),
}

impl Condition {
    pub fn holds(&self, values: &[(String, Value)], caps: &[String]) -> bool {
        match self {
            Condition::Option { name, equals } => {
                let Some(value) = values.iter().find(|(key, _)| key == name).map(|(_, v)| v) else {
                    return false;
                };
                match equals {
                    Some(expected) => value == expected,
                    None => value.truthy(),
                }
            }
            Condition::Capability(name) => caps.iter().any(|cap| cap == name),
        }
    }
}

/// One argv token: a literal with placeholders, or a conditional group.
#[derive(Debug, Clone)]
pub enum Token {
    Literal(String),
    When {
        condition: Condition,
        then: Vec<String>,
        otherwise: Vec<String>,
    },
}

#[derive(Debug, Clone)]
pub struct Step {
    pub engine: EngineId,
    /// Only on `engine: "native"`: the built-in operation to run instead of a
    /// command line (`images-to-pdf`, `zip-create`, …). The queue dispatches
    /// on it; see `convert::native::OPS`, which `recipe_schema` mirrors.
    pub native: Option<String>,
    /// Which sibling executable of `engine` to run, when the engine is a
    /// *family* rather than one program: Poppler ships `pdftotext`, `pdftoppm`,
    /// `pdfseparate` and `pdfimages`, and `EnginePaths::location(Poppler)` only
    /// ever points at `pdftotext.exe`. `None` means the engine's own binary.
    pub tool: Option<String>,
    pub argv: Vec<Token>,
    /// A path the engine writes instead of `{out}` (LibreOffice's `--outdir`
    /// mode). The queue moves it into place after the step succeeds.
    pub produce: Option<String>,
    /// On a step whose `produce` is a *directory* (split pages, extracted
    /// images): the word the folder is named after beside the input, so it
    /// lands as `name_pages` / `name_images` / `name_slides`.
    pub folder: Option<String>,
}

#[derive(Debug, Clone)]
pub struct EngineCandidate {
    pub id: EngineId,
    pub score: u16,
    /// Encoder names (FFmpeg), language codes or `any-language` (Tesseract);
    /// ignored by engines whose presence is the whole capability.
    pub requires: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionKind {
    Choice,
    Segmented,
    Slider,
    Stepper,
    Toggle,
    SizeTarget,
    TimeRange,
    Text,
    LanguageMulti,
    Password,
}

#[derive(Debug, Clone)]
pub struct OptionSpec {
    pub name: String,
    pub kind: OptionKind,
    pub label: String,
    pub default: Value,
    pub min: f64,
    pub max: f64,
    /// Allowed values for `choice` / `segmented`.
    pub values: Vec<String>,
    /// Optional display labels parallel to `values` (Small / Balanced / Best).
    pub labels: Vec<String>,
    /// Value → substituted text (`small` → `28`). Empty means "use the value".
    pub map: Vec<(String, String)>,
    /// How a list joins into one argv token.
    pub join: String,
    pub unit: String,
    pub show_if: Option<Condition>,
    pub enable_if: Option<Condition>,
}

#[derive(Debug, Clone)]
pub struct Preset {
    pub name: String,
    pub values: Vec<(String, Value)>,
}

#[derive(Debug, Clone)]
pub struct Recipe {
    pub id: String,
    pub title: String,
    pub icon: String,
    pub group: Group,
    pub category: Category,
    pub accepts: Vec<InputKind>,
    pub input_exts: Vec<String>,
    pub output_ext: String,
    /// Smallest selection the recipe is offered for; `1` for everything.
    pub min_inputs: u32,
    pub engines: Vec<EngineCandidate>,
    pub options: Vec<OptionSpec>,
    pub presets: Vec<Preset>,
    pub steps: Vec<Vec<Step>>,
    pub estimate: String,
    pub progress: Progress,
    pub provenance: Provenance,
    pub justification: String,
}

// ------------------------------------------------------------------- args

/// Everything a recipe needs to turn its token array into argv.
pub struct Args<'a> {
    pub input: &'a Path,
    /// Every input, in drop order; `{inputs}` expands to one item per path.
    pub inputs: &'a [std::path::PathBuf],
    pub output: &'a Path,
    /// Resolved option values (remembered or defaulted).
    pub values: &'a [(String, Value)],
    /// Queue-supplied placeholders: `video_bitrate`, `duration_s`,
    /// `password_file`, `tmp_dir`.
    pub computed: &'a [(String, String)],
    /// Probed capability names for `{"capability": …}` conditions.
    pub caps: &'a [String],
}

impl Recipe {
    /// The recipe is shown only when one of its engines is installed and can
    /// satisfy every `requires` entry — otherwise it is hidden, never dimmed.
    pub fn best_engine(&self, caps: &CapabilityTable) -> Option<EngineId> {
        self.engines
            .iter()
            .filter(|candidate| requirements_met(candidate, caps.get(candidate.id)))
            .max_by_key(|candidate| candidate.score)
            .map(|candidate| candidate.id)
    }

    pub fn visible(&self, caps: &CapabilityTable) -> bool {
        if self.best_engine(caps).is_none() {
            return false;
        }
        // A chain (Tesseract -> Pandoc, Poppler -> Pandoc, Pandoc ->
        // LibreOffice) is hidden whole when one of its links is missing:
        // §3.1 hides a recipe that cannot run, it never shows one that then
        // fails. Native needs no engine at all.
        //
        // Each link must clear its own `requires`, not merely be installed:
        // `ocr.image.to.md` also lists Pandoc as a candidate, so with zero
        // OCR languages `best_engine` would pick Pandoc and the recipe would
        // show — then die on its Tesseract phase. The step's engine must have
        // a candidate that actually passes.
        self.steps.iter().flatten().all(|step| {
            step.engine == EngineId::Native
                || self.engines.iter().any(|candidate| {
                    candidate.id == step.engine
                        && requirements_met(candidate, caps.get(candidate.id))
                })
        })
    }

    /// Whether this recipe's `input_exts` covers the input's extension. An
    /// empty list (or an unknown extension) keeps the recipe eligible, so the
    /// filter can only ever remove a recipe that names extensions it cannot
    /// read — never one that would have worked (§3.2 detection feeds this).
    pub fn reads(&self, ext: Option<&str>) -> bool {
        match ext {
            None => true,
            Some(ext) => {
                self.input_exts.is_empty() || self.input_exts.iter().any(|item| item == ext)
            }
        }
    }

    pub fn option(&self, name: &str) -> Option<&OptionSpec> {
        self.options.iter().find(|option| option.name == name)
    }

    /// Default value of every option, in declaration order.
    pub fn defaults(&self) -> Vec<(String, Value)> {
        self.options
            .iter()
            .map(|option| (option.name.clone(), option.default.clone()))
            .collect()
    }

    /// Apply a preset over the current values. Unknown names are ignored so a
    /// stale remembered value can never make a preset unusable.
    pub fn with_preset(
        &self,
        preset: &Preset,
        mut values: Vec<(String, Value)>,
    ) -> Vec<(String, Value)> {
        for (name, value) in &preset.values {
            match values.iter_mut().find(|(key, _)| key == name) {
                Some(slot) => slot.1 = value.clone(),
                None => values.push((name.clone(), value.clone())),
            }
        }
        values
    }

    /// Substitute one step's token array into concrete argv items.
    pub fn build_argv(&self, step: &Step, args: &Args<'_>) -> Result<Vec<String>, String> {
        let mut argv = Vec::new();
        for token in &step.argv {
            match token {
                Token::Literal(text) if text == "{inputs}" => {
                    argv.extend(
                        args.inputs
                            .iter()
                            .map(|path| path.to_string_lossy().into_owned()),
                    );
                }
                Token::Literal(text) => argv.push(self.substitute(text, args)?),
                Token::When {
                    condition,
                    then,
                    otherwise,
                } => {
                    let branch = if condition.holds(args.values, args.caps) {
                        then
                    } else {
                        otherwise
                    };
                    for text in branch {
                        argv.push(self.substitute(text, args)?);
                    }
                }
            }
        }
        Ok(argv)
    }

    /// Resolve placeholders in one arbitrary string (a step's `produce` path).
    pub fn expand(&self, token: &str, args: &Args<'_>) -> Result<String, String> {
        self.substitute(token, args)
    }

    fn substitute(&self, token: &str, args: &Args<'_>) -> Result<String, String> {
        let mut out = String::new();
        let mut rest = token;
        while let Some(start) = rest.find('{') {
            out.push_str(&rest[..start]);
            let after = &rest[start + 1..];
            let Some(end) = after.find('}') else {
                // An unmatched brace is a literal.
                out.push_str(&rest[start..]);
                return Ok(out);
            };
            let name = &after[..end];
            out.push_str(&self.resolve(name, args)?);
            rest = &after[end + 1..];
        }
        out.push_str(rest);
        Ok(out)
    }

    fn resolve(&self, name: &str, args: &Args<'_>) -> Result<String, String> {
        match name {
            "in" => return Ok(args.input.to_string_lossy().into_owned()),
            "out" => return Ok(args.output.to_string_lossy().into_owned()),
            // Tesseract and pdftoppm take an output *prefix*, not a file name.
            "out_stem" => {
                return Ok(args
                    .output
                    .with_extension("")
                    .to_string_lossy()
                    .into_owned())
            }
            // LibreOffice names its output after the input's stem.
            "in_stem" => {
                return Ok(args
                    .input
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
                    .unwrap_or_default())
            }
            _ => {}
        }
        if let Some((_, value)) = args.computed.iter().find(|(key, _)| key == name) {
            return Ok(value.clone());
        }
        // `trim_start` / `trim_end` for a time_range option.
        for suffix in ["_start", "_end"] {
            if let Some(base) = name.strip_suffix(suffix) {
                if let Some(option) = self.option(base) {
                    if option.kind == OptionKind::TimeRange {
                        let value = resolved(&option.name, option, args.values);
                        if let Value::Pair(start, end) = value {
                            return Ok(format_number(if suffix == "_start" { start } else { end }));
                        }
                    }
                }
            }
        }
        let Some(option) = self.option(name) else {
            return Err(format!("{name} is not an option of {}", self.id));
        };
        if option.kind == OptionKind::Password {
            // §3.8: the secret travels by environment or a restricted temp
            // file, never as an argv item.
            return Err(format!(
                "a password option cannot be an argv token ({})",
                self.id
            ));
        }
        let value = resolved(&option.name, option, args.values);
        if let Value::Pair(_, _) = value {
            return Err(format!(
                "{name} is a time range; use {name}_start / {name}_end"
            ));
        }
        let text = value
            .text(&option.join)
            .ok_or_else(|| format!("{name} has no text form"))?;
        Ok(match option.map.iter().find(|(key, _)| key == &text) {
            Some((_, mapped)) => mapped.clone(),
            None => text,
        })
    }
}

fn resolved(name: &str, option: &OptionSpec, values: &[(String, Value)]) -> Value {
    values
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.clone())
        .unwrap_or_else(|| option.default.clone())
}

fn requirements_met(candidate: &EngineCandidate, engine: &EngineCapabilities) -> bool {
    if !engine.installed {
        return false;
    }
    candidate
        .requires
        .iter()
        .all(|requirement| match candidate.id {
            EngineId::Ffmpeg => engine.has_encoder(requirement),
            EngineId::Tesseract => {
                // `any-language` means "the probe found at least one
                // language": with none, every OCR recipe would show and then
                // fail at run time (§3.1 — hide, never show broken).
                !engine.ocr_languages.is_empty()
                    && (requirement == "any-language"
                        || engine.ocr_languages.iter().any(|lang| lang == requirement))
            }
            // A probed install is the whole requirement for the other engines.
            _ => true,
        })
}

// --------------------------------------------------------------- registry

pub struct Registry {
    recipes: Vec<Recipe>,
    errors: Vec<String>,
}

impl Registry {
    fn load() -> Self {
        let mut recipes = Vec::new();
        let mut errors = Vec::new();
        for (source, text) in SOURCES {
            match json::parse(text) {
                Ok(Json::Arr(items)) => {
                    for (index, item) in items.iter().enumerate() {
                        match parse_recipe(item) {
                            Ok(recipe) => recipes.push(recipe),
                            Err(error) => errors.push(format!("{source}[{index}]: {error}")),
                        }
                    }
                }
                Ok(_) => errors.push(format!("{source}: expected a JSON array")),
                Err(error) => errors.push(format!("{source}: {error}")),
            }
        }
        Self { recipes, errors }
    }

    pub fn all(&self) -> &[Recipe] {
        &self.recipes
    }

    pub fn errors(&self) -> &[String] {
        &self.errors
    }

    pub fn by_id(&self, id: &str) -> Option<&Recipe> {
        self.recipes.iter().find(|recipe| recipe.id == id)
    }

    /// Every recipe the probe can run for this input kind and extension,
    /// quick tiles first.
    pub fn visible(
        &self,
        kind: InputKind,
        ext: Option<&str>,
        caps: &CapabilityTable,
    ) -> Vec<&Recipe> {
        self.recipes
            .iter()
            .filter(|recipe| {
                recipe.accepts.contains(&kind) && recipe.reads(ext) && recipe.visible(caps)
            })
            .collect()
    }

    /// The six Quick tiles (or fewer when an engine is missing).
    pub fn quick(
        &self,
        kind: InputKind,
        ext: Option<&str>,
        caps: &CapabilityTable,
    ) -> Vec<&Recipe> {
        self.visible(kind, ext, caps)
            .into_iter()
            .filter(|recipe| recipe.group == Group::Quick)
            .collect()
    }

    /// The `more` group behind "More", in category order then file order.
    pub fn more(&self, kind: InputKind, ext: Option<&str>, caps: &CapabilityTable) -> Vec<&Recipe> {
        self.visible(kind, ext, caps)
            .into_iter()
            .filter(|recipe| recipe.group == Group::More)
            .collect()
    }

    /// Total bytes of the embedded recipe data (the §3.7 budget is <300 KB).
    pub fn data_bytes(&self) -> usize {
        SOURCES.iter().map(|(_, text)| text.len()).sum()
    }

    /// Every recipe id, for the §4.3 catalog-match test.
    pub fn ids(&self) -> BTreeSet<&str> {
        self.recipes
            .iter()
            .map(|recipe| recipe.id.as_str())
            .collect()
    }
}

/// Parsed once on first use; every later call is a pointer read.
pub fn registry() -> &'static Registry {
    static REGISTRY: OnceLock<Registry> = OnceLock::new();
    REGISTRY.get_or_init(Registry::load)
}

/// Capability names for `{"capability": …}` conditions. Today only the
/// hardware encoders have a conditional form; the list is deliberately small
/// so a typo in a recipe cannot silently match.
pub fn capability_names(caps: &CapabilityTable) -> Vec<String> {
    let ffmpeg = caps.get(EngineId::Ffmpeg);
    ["h264", "hevc"]
        .into_iter()
        .filter(|codec| ffmpeg.has_hw_encoder(codec))
        .map(|codec| format!("hw_encoder:{codec}"))
        .collect()
}

// ---------------------------------------------------------------- parsing

fn parse_recipe(value: &Json) -> Result<Recipe, String> {
    let fields = value.as_object().ok_or("recipe must be an object")?;
    let id = text(fields, "id")?;
    let engines = array(fields, "engine")?
        .iter()
        .map(parse_candidate)
        .collect::<Result<Vec<_>, _>>()?;
    let options = match fields.iter().find(|(key, _)| key == "options") {
        Some((_, value)) => value
            .as_array()
            .ok_or("options must be an array")?
            .iter()
            .map(parse_option)
            .collect::<Result<Vec<_>, _>>()?,
        None => Vec::new(),
    };
    let presets = match fields.iter().find(|(key, _)| key == "presets") {
        Some((_, value)) => value
            .as_array()
            .ok_or("presets must be an array")?
            .iter()
            .map(parse_preset)
            .collect::<Result<Vec<_>, _>>()?,
        None => Vec::new(),
    };
    let steps = array(fields, "steps")?
        .iter()
        .map(|phase| {
            phase
                .as_array()
                .ok_or("each steps phase must be an array")?
                .iter()
                .map(parse_step)
                .collect::<Result<Vec<_>, String>>()
        })
        .collect::<Result<Vec<_>, _>>()?;

    Ok(Recipe {
        id,
        title: text(fields, "title")?,
        icon: text(fields, "icon")?,
        group: match text(fields, "group")?.as_str() {
            "quick" => Group::Quick,
            "more" => Group::More,
            other => return Err(format!("unknown group {other}")),
        },
        category: parse_category(&text(fields, "category")?)?,
        accepts: array(fields, "accepts")?
            .iter()
            .map(|item| parse_kind(item.as_str().unwrap_or("")))
            .collect::<Result<Vec<_>, _>>()?,
        input_exts: match fields.iter().find(|(key, _)| key == "input_exts") {
            Some((_, value)) => value
                .as_array()
                .ok_or("input_exts must be an array")?
                .iter()
                .filter_map(Json::as_str)
                .map(str::to_owned)
                .collect(),
            None => Vec::new(),
        },
        output_ext: text(fields, "output_ext")?,
        // A recipe that only makes sense for a batch (zip the selection) is
        // hidden until the selection has that many files.
        min_inputs: match fields.iter().find(|(key, _)| key == "min_inputs") {
            Some((_, value)) => {
                let count = value.as_f64().ok_or("min_inputs must be a number")?;
                if count.fract() != 0.0 || !(2.0..=500.0).contains(&count) {
                    return Err("min_inputs must be a whole number in 2..=500".into());
                }
                count as u32
            }
            None => 1,
        },
        engines,
        options,
        presets,
        steps,
        estimate: text(fields, "estimate")?,
        progress: match text(fields, "progress")?.as_str() {
            "ffmpeg_progress" => Progress::Ffmpeg,
            "none" => Progress::None,
            "steps" => Progress::Steps,
            other => return Err(format!("unknown progress {other}")),
        },
        provenance: match text(fields, "provenance")?.as_str() {
            "catalog" => Provenance::Catalog,
            "own recipe" => Provenance::Own,
            other => return Err(format!("unknown provenance {other}")),
        },
        justification: optional_text(fields, "justification").unwrap_or_default(),
    })
}

fn parse_candidate(value: &Json) -> Result<EngineCandidate, String> {
    let fields = value.as_object().ok_or("engine must be an object")?;
    let id = match text(fields, "id")?.as_str() {
        "native" => EngineId::Native,
        "ffmpeg" => EngineId::Ffmpeg,
        "pandoc" => EngineId::Pandoc,
        "tesseract" => EngineId::Tesseract,
        "libreoffice" => EngineId::LibreOffice,
        "poppler" => EngineId::Poppler,
        "qpdf" => EngineId::Qpdf,
        "ghostscript" => EngineId::Ghostscript,
        other => return Err(format!("unknown engine {other}")),
    };
    let score = number(fields, "score")?;
    let requires = match fields.iter().find(|(key, _)| key == "requires") {
        Some((_, value)) => value
            .as_array()
            .ok_or("requires must be an array")?
            .iter()
            .filter_map(Json::as_str)
            .map(str::to_owned)
            .collect(),
        None => Vec::new(),
    };
    Ok(EngineCandidate {
        id,
        score: score.max(0.0).min(u16::MAX as f64) as u16,
        requires,
    })
}

fn parse_option(value: &Json) -> Result<OptionSpec, String> {
    let fields = value.as_object().ok_or("option must be an object")?;
    let name = text(fields, "name")?;
    let kind = match text(fields, "type")?.as_str() {
        "choice" => OptionKind::Choice,
        "segmented" => OptionKind::Segmented,
        "slider" => OptionKind::Slider,
        "stepper" => OptionKind::Stepper,
        "toggle" => OptionKind::Toggle,
        "size_target" => OptionKind::SizeTarget,
        "time_range" => OptionKind::TimeRange,
        "text" => OptionKind::Text,
        "language_multi" => OptionKind::LanguageMulti,
        "password" => OptionKind::Password,
        other => return Err(format!("unknown option type {other}")),
    };
    let default = match fields.iter().find(|(key, _)| key == "default") {
        Some((_, value)) => parse_value(value)?,
        None => match kind {
            OptionKind::LanguageMulti => Value::List(Vec::new()),
            OptionKind::Text | OptionKind::Password => Value::Str(String::new()),
            OptionKind::Toggle => Value::Bool(false),
            _ => Value::Num(0.0),
        },
    };
    let values = match fields.iter().find(|(key, _)| key == "values") {
        Some((_, value)) => value
            .as_array()
            .ok_or("values must be an array")?
            .iter()
            .filter_map(Json::as_str)
            .map(str::to_owned)
            .collect(),
        None => Vec::new(),
    };
    let labels = match fields.iter().find(|(key, _)| key == "labels") {
        Some((_, value)) => value
            .as_array()
            .ok_or("labels must be an array")?
            .iter()
            .filter_map(Json::as_str)
            .map(str::to_owned)
            .collect(),
        None => Vec::new(),
    };
    let map = match fields.iter().find(|(key, _)| key == "map") {
        Some((_, value)) => value
            .as_object()
            .ok_or("map must be an object")?
            .iter()
            .filter_map(|(key, value)| value.as_str().map(|text| (key.clone(), text.to_owned())))
            .collect(),
        None => Vec::new(),
    };
    Ok(OptionSpec {
        name,
        kind,
        label: text(fields, "label")?,
        default,
        min: optional_number(fields, "min").unwrap_or(0.0),
        max: optional_number(fields, "max").unwrap_or(0.0),
        values,
        labels,
        map,
        join: optional_text(fields, "join").unwrap_or_else(|| ",".to_string()),
        unit: optional_text(fields, "unit").unwrap_or_default(),
        show_if: condition_field(fields, "show_if")?,
        enable_if: condition_field(fields, "enable_if")?,
    })
}

fn parse_preset(value: &Json) -> Result<Preset, String> {
    let fields = value.as_object().ok_or("preset must be an object")?;
    let values = fields
        .iter()
        .find(|(key, _)| key == "values")
        .map(|(_, value)| value)
        .and_then(Json::as_object)
        .ok_or("preset needs values")?
        .iter()
        .map(|(key, value)| Ok((key.clone(), parse_value(value)?)))
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Preset {
        name: text(fields, "name")?,
        values,
    })
}

fn parse_step(value: &Json) -> Result<Step, String> {
    let fields = value.as_object().ok_or("step must be an object")?;
    let engine = match text(fields, "engine")?.as_str() {
        "native" => EngineId::Native,
        "ffmpeg" => EngineId::Ffmpeg,
        "pandoc" => EngineId::Pandoc,
        "tesseract" => EngineId::Tesseract,
        "libreoffice" => EngineId::LibreOffice,
        "poppler" => EngineId::Poppler,
        "qpdf" => EngineId::Qpdf,
        "ghostscript" => EngineId::Ghostscript,
        other => return Err(format!("unknown step engine {other}")),
    };
    let native = optional_text(fields, "native");
    // A native step names an operation, not a command line, so `argv` is
    // optional there and required everywhere else.
    let argv = if fields.iter().any(|(name, _)| name == "argv") {
        array(fields, "argv")?
            .iter()
            .map(parse_token)
            .collect::<Result<Vec<_>, _>>()?
    } else if native.is_some() {
        Vec::new()
    } else {
        return Err("missing array \"argv\"".into());
    };
    Ok(Step {
        engine,
        native,
        tool: optional_text(fields, "tool"),
        argv,
        produce: optional_text(fields, "produce"),
        folder: optional_text(fields, "folder"),
    })
}

fn parse_token(value: &Json) -> Result<Token, String> {
    match value {
        Json::Str(text) => Ok(Token::Literal(text.clone())),
        Json::Obj(fields) => {
            let condition =
                condition_field(fields, "when")?.ok_or("conditional token needs when")?;
            let then = string_list(fields, "then")?;
            let otherwise = match fields.iter().find(|(key, _)| key == "else") {
                Some((_, value)) => value
                    .as_array()
                    .ok_or("else must be an array")?
                    .iter()
                    .filter_map(Json::as_str)
                    .map(str::to_owned)
                    .collect(),
                None => Vec::new(),
            };
            Ok(Token::When {
                condition,
                then,
                otherwise,
            })
        }
        _ => Err("argv token must be a string or a conditional object".into()),
    }
}

fn condition_field(fields: &[(String, Json)], key: &str) -> Result<Option<Condition>, String> {
    match fields.iter().find(|(name, _)| name == key) {
        Some((_, value)) => Ok(Some(parse_condition(value)?)),
        None => Ok(None),
    }
}

fn parse_condition(value: &Json) -> Result<Condition, String> {
    let fields = value.as_object().ok_or("condition must be an object")?;
    if let Some((_, name)) = fields.iter().find(|(key, _)| key == "option") {
        let name = name.as_str().ok_or("condition option must be a string")?;
        let equals = match fields.iter().find(|(key, _)| key == "equals") {
            Some((_, value)) => Some(parse_value(value)?),
            None => None,
        };
        return Ok(Condition::Option {
            name: name.to_string(),
            equals,
        });
    }
    if let Some((_, capability)) = fields.iter().find(|(key, _)| key == "capability") {
        return Ok(Condition::Capability(
            capability
                .as_str()
                .ok_or("condition capability must be a string")?
                .to_string(),
        ));
    }
    Err("condition needs option or capability".into())
}

fn parse_value(value: &Json) -> Result<Value, String> {
    match value {
        Json::Str(text) => Ok(Value::Str(text.clone())),
        Json::Num(number) => Ok(Value::Num(*number)),
        Json::Bool(flag) => Ok(Value::Bool(*flag)),
        Json::Arr(items) => {
            if items.len() == 2 {
                if let (Some(start), Some(end)) = (items[0].as_f64(), items[1].as_f64()) {
                    return Ok(Value::Pair(start, end));
                }
            }
            items
                .iter()
                .map(|item| item.as_str().map(str::to_owned))
                .collect::<Option<Vec<_>>>()
                .map(Value::List)
                .ok_or_else(|| "array value must be strings or a two-number pair".to_string())
        }
        _ => Err("value must be a string, number, boolean or array".into()),
    }
}

fn parse_category(text: &str) -> Result<Category, String> {
    match text {
        "image" => Ok(Category::Image),
        "video" => Ok(Category::Video),
        "audio" => Ok(Category::Audio),
        "document" => Ok(Category::Document),
        "pdf" => Ok(Category::Pdf),
        "spreadsheet" => Ok(Category::Spreadsheet),
        "presentation" => Ok(Category::Presentation),
        "ocr" => Ok(Category::Ocr),
        other => Err(format!("unknown category {other}")),
    }
}

fn parse_kind(text: &str) -> Result<InputKind, String> {
    match text {
        "image" => Ok(InputKind::Image),
        "video" => Ok(InputKind::Video),
        "audio" => Ok(InputKind::Audio),
        "document" => Ok(InputKind::Document),
        "pdf" => Ok(InputKind::Pdf),
        "spreadsheet" => Ok(InputKind::Spreadsheet),
        "presentation" => Ok(InputKind::Presentation),
        "archive" => Ok(InputKind::Archive),
        "text" => Ok(InputKind::Text),
        "other" => Ok(InputKind::Other),
        other => Err(format!("unknown input kind {other}")),
    }
}

// ---------------------------------------------------------------- helpers

fn text(fields: &[(String, Json)], key: &str) -> Result<String, String> {
    fields
        .iter()
        .find(|(name, _)| name == key)
        .and_then(|(_, value)| value.as_str())
        .map(str::to_owned)
        .ok_or_else(|| format!("missing \"{key}\""))
}

fn optional_text(fields: &[(String, Json)], key: &str) -> Option<String> {
    fields
        .iter()
        .find(|(name, _)| name == key)
        .and_then(|(_, value)| value.as_str())
        .map(str::to_owned)
}

fn number(fields: &[(String, Json)], key: &str) -> Result<f64, String> {
    fields
        .iter()
        .find(|(name, _)| name == key)
        .and_then(|(_, value)| value.as_f64())
        .ok_or_else(|| format!("missing number \"{key}\""))
}

fn optional_number(fields: &[(String, Json)], key: &str) -> Option<f64> {
    fields
        .iter()
        .find(|(name, _)| name == key)
        .and_then(|(_, value)| value.as_f64())
}

fn array<'a>(fields: &'a [(String, Json)], key: &str) -> Result<&'a [Json], String> {
    fields
        .iter()
        .find(|(name, _)| name == key)
        .and_then(|(_, value)| value.as_array())
        .ok_or_else(|| format!("missing array \"{key}\""))
}

fn string_list(fields: &[(String, Json)], key: &str) -> Result<Vec<String>, String> {
    array(fields, key)?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("\"{key}\" entries must be strings"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// The queue fills these before any step runs (§3.4 / §3.8).
    fn computed() -> Vec<(String, String)> {
        vec![
            ("tmp_dir".into(), r"C:\work".into()),
            ("in_stem".into(), "clip".into()),
            ("duration_s".into(), "60.000".into()),
            ("video_bitrate".into(), "3266".into()),
            ("password_file".into(), r"C:\work\password.txt".into()),
        ]
    }

    fn inputs() -> Vec<PathBuf> {
        vec![
            PathBuf::from(r"C:\in\a b&c.mp4"),
            PathBuf::from(r"C:\in\second file.pdf"),
        ]
    }

    /// Builds every phase of one recipe with either its defaults or a single
    /// overridden option, using paths that deliberately look hostile.
    fn argv_for(recipe: &Recipe, overrides: &[(&str, Value)], caps: &[&str]) -> Vec<Vec<String>> {
        let mut values = recipe.defaults();
        for (name, value) in overrides {
            if let Some(slot) = values.iter_mut().find(|(key, _)| key == *name) {
                slot.1 = value.clone();
            } else {
                panic!("{recipe:?}: unknown option {name}");
            }
        }
        let inputs = inputs();
        let input = inputs[0].clone();
        let output = PathBuf::from(r"C:\out\a b&c.mp4");
        let computed = computed();
        let caps: Vec<String> = caps.iter().map(|name| (*name).to_string()).collect();
        let args = Args {
            input: &input,
            inputs: &inputs,
            output: &output,
            values: &values,
            computed: &computed,
            caps: &caps,
        };
        recipe
            .steps
            .iter()
            .flatten()
            .map(|step| recipe.build_argv(step, &args).expect("argv"))
            .collect()
    }

    fn defaults_for(recipe: &Recipe) -> Vec<String> {
        let phases = argv_for(recipe, &[], &[]);
        // Single-phase recipes are the common case; multi-phase callers index.
        phases.first().cloned().unwrap_or_default()
    }

    #[test]
    fn registry_loads_with_no_errors() {
        let registry = registry();
        assert!(
            registry.errors().is_empty(),
            "recipe errors: {:?}",
            registry.errors()
        );
        assert!(
            registry.all().len() >= 60,
            "only {} recipes",
            registry.all().len()
        );
        assert!(registry.ids().contains("video.convert.mp4"));
        assert!(registry.ids().contains("video.compress.h264.target-size"));
        assert!(registry.ids().contains("video.compress.h264.two-pass"));
        assert!(registry.ids().contains("ocr.image.to.searchable-pdf"));
    }

    #[test]
    fn recipe_data_fits_the_budget() {
        let bytes = registry().data_bytes();
        assert!(bytes < 300 * 1024, "recipe data is {bytes} bytes");
    }

    #[test]
    fn every_recipe_builds_argv_with_defaults() {
        for recipe in registry().all() {
            let phases = argv_for(recipe, &[], &[]);
            assert!(!phases.is_empty(), "{} has no steps", recipe.id);
            for (step, argv) in recipe.steps.iter().flatten().zip(&phases) {
                // A native step names an operation, not a command line, so it
                // deliberately carries no argv (§3.5).
                if step.native.is_some() {
                    assert!(
                        argv.is_empty(),
                        "{} built argv for a native step",
                        recipe.id
                    );
                    continue;
                }
                assert!(!argv.is_empty(), "{} built an empty argv", recipe.id);
                for item in argv {
                    assert!(
                        !item.contains('{') && !item.contains('}'),
                        "{} left a placeholder in {item:?}",
                        recipe.id
                    );
                }
            }
            // A recipe whose requires can never be met would ship hidden; at
            // least one engine candidate must exist for every recipe.
            assert!(!recipe.engines.is_empty(), "{} has no engine", recipe.id);
        }
    }

    /// One deliberately non-default value per option kind, for the §4
    /// "once per non-default value" argv golden (no engines required).
    fn non_default(option: &OptionSpec) -> Option<Value> {
        match option.kind {
            OptionKind::Choice | OptionKind::Segmented => {
                let current = option.default.text("").unwrap_or_default();
                option
                    .values
                    .iter()
                    .find(|value| *value != &current)
                    .map(|value| Value::Str(value.clone()))
            }
            OptionKind::Slider | OptionKind::Stepper | OptionKind::SizeTarget => {
                let other = if option.default == Value::Num(option.max) {
                    option.min
                } else {
                    option.max
                };
                Some(Value::Num(other))
            }
            OptionKind::Toggle => Some(Value::Bool(!matches!(option.default, Value::Bool(true)))),
            OptionKind::TimeRange => Some(Value::Pair(1.0, 9.5)),
            OptionKind::Text => Some(Value::Str("renamed".into())),
            OptionKind::LanguageMulti => Some(Value::List(vec!["eng".into(), "deu".into()])),
            // A password never reaches argv (§3.8), so it has no argv form.
            OptionKind::Password => None,
        }
    }

    /// §4: every recipe runs once with its defaults and once per non-default
    /// option value; argv must come out complete in every combination.
    #[test]
    fn every_non_default_option_value_builds_clean_argv() {
        let caps = ["hw_encoder:h264", "hw_encoder:hevc"];
        let mut checked = 0;
        for recipe in registry().all() {
            for option in &recipe.options {
                let Some(value) = non_default(option) else {
                    continue;
                };
                let overrides = [(option.name.as_str(), value)];
                for argv in argv_for(recipe, &overrides, &caps) {
                    assert!(!argv.is_empty(), "{} produced an empty argv", recipe.id);
                    for item in argv {
                        assert!(
                            !item.contains('{') && !item.contains('}'),
                            "{} with {} left a placeholder in {item:?}",
                            recipe.id,
                            option.name
                        );
                    }
                }
                checked += 1;
            }
        }
        // 70 options ship; one is the password (no argv form by design), so 69
        // override runs must have happened. The floor catches an option kind
        // that quietly stops producing a non-default value.
        assert!(checked >= 69, "only {checked} option overrides");
    }

    #[test]
    fn catalog_entries_match_the_command_catalog() {
        // docs/shelf-research/command-catalog.json, argv_template without the
        // leading "ffmpeg" token (the exe is not an argv item here).
        let registry = registry();

        let convert = registry.by_id("video.convert.mp4").expect("convert");
        assert_eq!(
            defaults_for(convert),
            vec![
                "-i",
                r"C:\in\a b&c.mp4",
                "-c:v",
                "libx264",
                "-crf",
                "23",
                "-preset",
                "medium",
                "-c:a",
                "aac",
                r"C:\out\a b&c.mp4",
            ]
        );

        let compress = registry
            .by_id("video.compress.h264.target-size")
            .expect("compress");
        assert_eq!(
            defaults_for(compress),
            vec![
                "-i",
                r"C:\in\a b&c.mp4",
                "-c:v",
                "libx264",
                "-crf",
                "23",
                "-preset",
                "medium",
                "-c:a",
                "aac",
                "-b:a",
                "128k",
                r"C:\out\a b&c.mp4",
            ]
        );
        // Both stay tagged exactly as the research hand-off requires.
        assert_eq!(convert.provenance, Provenance::Catalog);
        assert_eq!(compress.provenance, Provenance::Catalog);
        assert!(convert.justification.is_empty());
        assert!(compress.justification.is_empty());
    }

    #[test]
    fn awkward_paths_stay_single_argv_items() {
        let recipe = registry().by_id("image.to.png").expect("png");
        let hostile = [
            r"C:\in\leading-dash - file.png".to_string(),
            r"C:\in\space and & and % and #.png".to_string(),
            "C:\\in\\ünïcödé 😀.png".to_string(),
            format!(r"C:\in\{}.png", "x".repeat(300)),
        ];
        for hostile in &hostile {
            let inputs = vec![PathBuf::from(hostile)];
            let input = inputs[0].clone();
            let output = PathBuf::from(r"C:\out\out.png");
            let values = recipe.defaults();
            let computed = computed();
            let caps: Vec<String> = Vec::new();
            let args = Args {
                input: &input,
                inputs: &inputs,
                output: &output,
                values: &values,
                computed: &computed,
                caps: &caps,
            };
            let step = &recipe.steps[0][0];
            let argv = recipe.build_argv(step, &args).expect("argv");
            assert_eq!(
                argv,
                vec![
                    "-y".to_string(),
                    "-i".to_string(),
                    hostile.clone(),
                    "-frames:v".to_string(),
                    "1".to_string(),
                    r"C:\out\out.png".to_string(),
                ]
            );
        }
    }

    #[test]
    fn option_maps_and_defaults_substitute() {
        let registry = registry();
        let rotate = registry.by_id("image.rotate").expect("rotate");
        assert_eq!(defaults_for(rotate)[4], "transpose=1");
        let rotated = argv_for(rotate, &[("angle", Value::Str("180".into()))], &[]);
        assert_eq!(rotated[0][4], "hflip,vflip");

        let compress = registry.by_id("video.compress.h264").expect("crf compress");
        let crf_of = |argv: &[String]| {
            let index = argv.iter().position(|item| item == "-crf").expect("-crf");
            argv[index + 1].clone()
        };
        assert_eq!(crf_of(&defaults_for(compress)), "23");
        let small = argv_for(compress, &[("quality", Value::Str("small".into()))], &[]);
        assert_eq!(crf_of(&small[0]), "28");
    }

    #[test]
    fn gpu_toggle_is_conditional_and_capability_gated() {
        let registry = registry();
        let compress = registry.by_id("video.compress.h264").expect("crf compress");

        let off = defaults_for(compress);
        assert!(off.contains(&"libx264".to_string()));
        assert!(!off.contains(&"h264_nvenc".to_string()));

        let with_hw = argv_for(
            compress,
            &[("hardware", Value::Bool(true))],
            &["hw_encoder:h264"],
        );
        assert!(with_hw[0].contains(&"h264_nvenc".to_string()));
        assert!(!with_hw[0].contains(&"libx264".to_string()));

        // The probe gate lives in the data: the toggle only exists when the
        // 64x64 test encode passed. The queue enforces the same rule on the
        // way out (convert::queue::gpu_falls_back_when_the_probe_loses_the_encoder).
        assert_eq!(
            compress
                .option("hardware")
                .and_then(|option| option.enable_if.clone()),
            Some(Condition::Capability("hw_encoder:h264".into()))
        );
    }

    #[test]
    fn time_range_halves_resolve() {
        let registry = registry();
        let trim = registry.by_id("video.trim").expect("trim");
        let argv = defaults_for(trim);
        assert_eq!(argv[2], "0");
        assert_eq!(argv[4], "30");
        let shorter = argv_for(trim, &[("trim", Value::Pair(5.0, 9.5))], &[]);
        assert_eq!(shorter[0][2], "5");
        assert_eq!(shorter[0][4], "9.5");
    }

    #[test]
    fn password_reaches_the_engine_only_as_a_file() {
        let registry = registry();
        let unlock = registry.by_id("pdf.decrypt").expect("unlock");
        let argv = defaults_for(unlock);
        assert!(
            argv.contains(&"--password-file=C:\\work\\password.txt".to_string()),
            "{argv:?}"
        );
        assert!(!argv.iter().any(|item| item.contains("hunter2")));

        // The recipe data itself can never name the option as a placeholder:
        // the build-time schema rejects it, and the runtime refuses too.
        let values = unlock.defaults();
        let inputs = inputs();
        let input = inputs[0].clone();
        let output = PathBuf::from(r"C:\out\out.pdf");
        let computed = computed();
        let args = Args {
            input: &input,
            inputs: &inputs,
            output: &output,
            values: &values,
            computed: &computed,
            caps: &[],
        };
        assert!(unlock.expand("{password}", &args).is_err());
    }

    #[test]
    fn multi_input_expands_to_one_item_per_file() {
        let registry = registry();
        let merge = registry.by_id("pdf.merge").expect("merge");
        let argv = defaults_for(merge);
        assert_eq!(
            argv,
            vec![
                "--empty",
                "--pages",
                r"C:\in\a b&c.mp4",
                r"C:\in\second file.pdf",
                "--",
                r"C:\out\a b&c.mp4",
            ]
        );
    }

    #[test]
    fn keep_format_recipes_keep_the_input_extension() {
        // The queue turns `{ext}` into the input's own extension.
        let resize = registry().by_id("image.resize").expect("resize");
        assert_eq!(resize.output_ext, "{ext}");
        let trim = registry().by_id("video.trim").expect("trim");
        assert_eq!(trim.output_ext, "{ext}");
    }

    #[test]
    fn recipes_hide_when_the_engine_is_missing() {
        let registry = registry();
        let empty = CapabilityTable::default();
        assert!(registry.visible(InputKind::Image, None, &empty).is_empty());
        assert!(registry.visible(InputKind::Video, None, &empty).is_empty());

        let mut caps = CapabilityTable::default();
        let mut ffmpeg = EngineCapabilities {
            installed: true,
            version: Some("test".into()),
            ..EngineCapabilities::default()
        };
        ffmpeg.encoders = [
            "libx264",
            "libx265",
            "libmp3lame",
            "libwebp",
            "gif",
            "mjpeg",
            "png",
            "tiff",
            "bmp",
            "libvpx-vp9",
            "aac",
            "flac",
            "libvorbis",
            "libopus",
            "pcm_s16le",
            "pcm_s16be",
            "mpeg4",
        ]
        .iter()
        .map(|name| (*name).to_string())
        .collect();
        caps.set(EngineId::Ffmpeg, ffmpeg);

        let images = registry.visible(InputKind::Image, None, &caps);
        assert!(!images.is_empty(), "image recipes should show");
        assert!(registry.quick(InputKind::Image, None, &caps).len() <= 6);

        // A recipe whose `requires` encoder is absent is hidden, not disabled.
        assert!(
            !registry
                .visible(InputKind::Image, None, &caps)
                .iter()
                .any(|recipe| recipe.id == "image.to.avif"),
            "libaom-av1 was not in the test table"
        );

        // OCR needs a probed language list: Tesseract installed with zero
        // languages hides every OCR recipe (§3.1 — they would only fail at
        // run time); one language reveals them.
        let mut tesseract = EngineCapabilities {
            installed: true,
            ..EngineCapabilities::default()
        };
        let mut ocr_caps = CapabilityTable::default();
        ocr_caps.set(EngineId::Tesseract, tesseract.clone());
        assert!(
            !registry
                .visible(InputKind::Image, None, &ocr_caps)
                .iter()
                .any(|recipe| recipe.id.starts_with("ocr.")),
            "OCR must hide while the probe reports zero languages"
        );
        tesseract.ocr_languages = vec!["eng".into()];
        ocr_caps.set(EngineId::Tesseract, tesseract.clone());
        assert!(
            registry
                .visible(InputKind::Image, None, &ocr_caps)
                .iter()
                .any(|recipe| recipe.id == "ocr.image.to.txt"),
            "one probed language must reveal the OCR recipes"
        );

        // The chain's weakest link decides. `ocr.image.to.md` and
        // `ocr.image.to.docx` also list Pandoc as a candidate, so Pandoc
        // installed + zero OCR languages must keep them hidden (they would
        // show and then die on the Tesseract phase), and Tesseract with a
        // language but no Pandoc must hide them too (the second phase has
        // nowhere to run) while the single-phase TXT recipe still shows.
        let mut chain_caps = CapabilityTable::default();
        chain_caps.set(
            EngineId::Pandoc,
            EngineCapabilities {
                installed: true,
                ..EngineCapabilities::default()
            },
        );
        let zero_languages = EngineCapabilities {
            installed: true,
            ..EngineCapabilities::default()
        };
        chain_caps.set(EngineId::Tesseract, zero_languages);
        assert!(
            !registry
                .visible(InputKind::Image, None, &chain_caps)
                .iter()
                .any(|recipe| recipe.id == "ocr.image.to.md"),
            "Pandoc must not mask a Tesseract phase that cannot run"
        );
        chain_caps.set(EngineId::Tesseract, tesseract.clone());
        let chains = registry.visible(InputKind::Image, None, &chain_caps);
        assert!(
            chains.iter().any(|recipe| recipe.id == "ocr.image.to.md"),
            "Tesseract with a language plus Pandoc reveals the chains"
        );

        // ...but without Pandoc the chains hide whole while the single-phase
        // TXT recipe still shows.
        let mut no_pandoc = CapabilityTable::default();
        no_pandoc.set(EngineId::Tesseract, tesseract);
        let chains = registry.visible(InputKind::Image, None, &no_pandoc);
        assert!(
            !chains.iter().any(|recipe| recipe.id == "ocr.image.to.docx"),
            "a chain hides whole while its Pandoc link is missing"
        );
        assert!(
            chains.iter().any(|recipe| recipe.id == "ocr.image.to.txt"),
            "the single-phase OCR recipe does not need Pandoc"
        );
    }

    #[test]
    fn capability_names_expose_only_proven_hardware() {
        let mut caps = CapabilityTable::default();
        let mut ffmpeg = EngineCapabilities {
            installed: true,
            ..EngineCapabilities::default()
        };
        ffmpeg.hw_encoders = vec!["h264".into()];
        caps.set(EngineId::Ffmpeg, ffmpeg);
        assert_eq!(capability_names(&caps), vec!["hw_encoder:h264"]);
        let quiet = CapabilityTable::default();
        assert!(capability_names(&quiet).is_empty());
    }

    #[test]
    fn presets_apply_over_current_values() {
        let registry = registry();
        let two_pass = registry
            .by_id("video.compress.h264.two-pass")
            .expect("two-pass");
        let preset = two_pass
            .presets
            .iter()
            .find(|preset| preset.name == "WhatsApp")
            .expect("WhatsApp");
        let values = two_pass.with_preset(preset, two_pass.defaults());
        assert_eq!(
            values
                .iter()
                .find(|(key, _)| key == "size_target")
                .map(|(_, value)| value),
            Some(&Value::Num(16.0))
        );
        assert_eq!(
            values
                .iter()
                .find(|(key, _)| key == "audio_bitrate")
                .map(|(_, value)| value),
            Some(&Value::Num(96.0))
        );
    }

    #[test]
    fn own_recipes_carry_a_justification() {
        for recipe in registry().all() {
            match recipe.provenance {
                Provenance::Catalog => assert!(
                    recipe.justification.is_empty(),
                    "{} is catalog but carries a justification",
                    recipe.id
                ),
                Provenance::Own => assert!(
                    !recipe.justification.is_empty(),
                    "{} is an own recipe without a justification",
                    recipe.id
                ),
            }
        }
    }
}
