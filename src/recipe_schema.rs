//! recipe_schema.rs — the schema check for the embedded recipe registry.
//!
//! The same file is compiled twice: once by `build.rs` (via `#[path]`, so a
//! malformed recipe fails `cargo build`) and once into the executable (so the
//! registry reports the same messages at runtime). It may therefore depend on
//! nothing but `std` and `crate::json`, both of which exist in those two
//! crates.
//!
//! The rules encode §3.1 (fields, engine scoring, argv as a token array) and
//! §3.8 (a password is never a placeholder in argv — it travels by env var or
//! a restricted temp file instead).

use std::collections::BTreeSet;

use crate::json::Json;

/// Must match `engines::EngineId`'s lowercase spelling.
const ENGINES: &[&str] = &[
    "native",
    "ffmpeg",
    "pandoc",
    "tesseract",
    "libreoffice",
    "poppler",
    "qpdf",
    "ghostscript",
];

/// Must match `convert::native::OPS`'s lowercase spelling; a test in
/// `convert::native` asserts the two lists agree.
pub(crate) const NATIVE_OPS: &[&str] = &[
    "images-to-pdf",
    "csv-to-json",
    "zip-create",
    "zip-extract",
    "unpack-images",
];

/// Must match `engines::FileKind`'s lowercase spelling, plus `ocr`.
const CATEGORIES: &[&str] = &[
    "image",
    "video",
    "audio",
    "document",
    "pdf",
    "spreadsheet",
    "presentation",
    "ocr",
];

/// Input kinds a recipe accepts (§3.2 `accepts`).
const KINDS: &[&str] = &[
    "image",
    "video",
    "audio",
    "document",
    "pdf",
    "spreadsheet",
    "presentation",
    "archive",
    "text",
    "other",
];

const GROUPS: &[&str] = &["quick", "more"];
const PROGRESS: &[&str] = &["ffmpeg_progress", "none", "steps"];
const PROVENANCE: &[&str] = &["catalog", "own recipe"];
const OPTION_TYPES: &[&str] = &[
    "choice",
    "segmented",
    "slider",
    "stepper",
    "toggle",
    "size_target",
    "time_range",
    "text",
    "language_multi",
    "password",
];

/// Placeholders the job queue fills in itself: the two-pass bitrate (§3.4),
/// the §3.8 password channel (a restricted temp file, never argv), and the
/// private workspace a chained step writes into.
const COMPUTED: &[&str] = &[
    "video_bitrate",
    "duration_s",
    "password_file",
    "tmp_dir",
    "in_stem",
];

/// A token that is exactly `{inputs}` expands into one argv item per input
/// (PDF merge, PDF unite).
const EXPANDS: &[&str] = &["inputs"];

/// Always available alongside the option names.
const PATHS: &[&str] = &["in", "out", "out_stem"];

/// Validates a whole set of recipe files, including the §3.1 rule that an
/// `id` is unique across every file. Returns one message per problem; an
/// empty vector means the registry is well formed.
pub fn validate_set(files: &[(String, String)]) -> Vec<String> {
    let mut errors = Vec::new();
    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    for (source, text) in files {
        let parsed = match crate::json::parse(text) {
            Ok(value) => value,
            Err(error) => {
                errors.push(format!("{source}: not valid JSON: {error}"));
                continue;
            }
        };
        let Some(recipes) = parsed.as_array() else {
            errors.push(format!(
                "{source}: the file must hold a JSON array of recipes"
            ));
            continue;
        };
        if recipes.is_empty() {
            errors.push(format!("{source}: contains no recipes"));
            continue;
        }
        for (index, recipe) in recipes.iter().enumerate() {
            let at = format!("{source}[{index}]");
            let Some(object) = recipe.as_object() else {
                errors.push(format!("{at}: each recipe must be a JSON object"));
                continue;
            };
            check_recipe(&at, object, &mut seen_ids, &mut errors);
        }
    }
    errors
}

/// Convenience for tests and the runtime report: one file on its own.
pub fn validate_one(source: &str, text: &str) -> Vec<String> {
    validate_set(&[(source.to_string(), text.to_string())])
}

// ------------------------------------------------------------------ recipe

fn check_recipe(
    at: &str,
    recipe: &[(String, Json)],
    seen_ids: &mut BTreeSet<String>,
    errors: &mut Vec<String>,
) {
    let get = |key: &str| recipe.iter().find(|(name, _)| name == key).map(|(_, v)| v);

    // ---- identity -------------------------------------------------------
    let id = get("id").and_then(Json::as_str).unwrap_or("");
    if id.is_empty() {
        errors.push(format!("{at}: missing \"id\""));
    } else if !is_dotted_id(id) {
        errors.push(format!(
            "{at}: id \"{id}\" must be lowercase dotted words (video.compress.h264)"
        ));
    } else if !seen_ids.insert(id.to_string()) {
        errors.push(format!("{at}: duplicate id \"{id}\""));
    }
    let at = format!("{at} ({id})");

    require_str(recipe, "title", &at, errors);
    require_str(recipe, "icon", &at, errors);
    require_str(recipe, "estimate", &at, errors);

    // ---- classification -------------------------------------------------
    one_of(recipe, "group", GROUPS, &at, errors);
    one_of(recipe, "category", CATEGORIES, &at, errors);
    one_of(recipe, "progress", PROGRESS, &at, errors);
    one_of(recipe, "provenance", PROVENANCE, &at, errors);

    if get("provenance").and_then(Json::as_str) == Some("own recipe") {
        let justification = get("justification").and_then(Json::as_str).unwrap_or("");
        if justification.trim().is_empty() {
            // §1.3: every recipe says where it came from and why it is ours.
            errors.push(format!("{at}: an \"own recipe\" needs a \"justification\""));
        }
    }

    match get("accepts").and_then(Json::as_array) {
        Some(kinds) if !kinds.is_empty() => {
            for kind in kinds {
                match kind.as_str() {
                    Some(value) if KINDS.contains(&value) => {}
                    Some(value) => errors.push(format!("{at}: unknown input kind \"{value}\"")),
                    None => errors.push(format!("{at}: \"accepts\" entries must be strings")),
                }
            }
        }
        _ => errors.push(format!("{at}: \"accepts\" must be a non-empty array")),
    }

    if let Some(exts) = get("input_exts").and_then(Json::as_array) {
        for ext in exts {
            match ext.as_str() {
                Some(value) if is_extension(value) => {}
                Some(value) => errors.push(format!(
                    "{at}: input extension \"{value}\" must be lowercase with no dot"
                )),
                None => errors.push(format!("{at}: \"input_exts\" entries must be strings")),
            }
        }
    }

    // A batch-only recipe (zip the selection) says the least it needs.
    if let Some(value) = get("min_inputs") {
        match value.as_f64() {
            Some(count) if count.fract() == 0.0 && (2.0..=500.0).contains(&count) => {}
            Some(_) => errors.push(format!(
                "{at}: \"min_inputs\" must be a whole number in 2..=500"
            )),
            None => errors.push(format!("{at}: \"min_inputs\" must be a number")),
        }
    }

    match get("output_ext").and_then(Json::as_str) {
        // `{ext}` means "keep the input's extension" (resize, trim, mute).
        Some("{ext}") => {}
        Some(ext) if is_extension(ext) => {}
        Some(ext) => errors.push(format!(
            "{at}: output extension \"{ext}\" must be lowercase with no dot"
        )),
        None => errors.push(format!("{at}: missing \"output_ext\"")),
    }

    // ---- engines --------------------------------------------------------
    let mut engine_ids: BTreeSet<&str> = BTreeSet::new();
    match get("engine").and_then(Json::as_array) {
        Some(candidates) if !candidates.is_empty() => {
            for candidate in candidates {
                let Some(fields) = candidate.as_object() else {
                    errors.push(format!("{at}: each \"engine\" entry must be an object"));
                    continue;
                };
                let name = fields
                    .iter()
                    .find(|(key, _)| key == "id")
                    .map(|(_, value)| value)
                    .and_then(Json::as_str)
                    .unwrap_or("");
                if !ENGINES.contains(&name) {
                    errors.push(format!("{at}: unknown engine \"{name}\""));
                } else if !engine_ids.insert(name) {
                    errors.push(format!("{at}: engine \"{name}\" listed twice"));
                }
                match fields.iter().find(|(key, _)| key == "score") {
                    Some((_, value)) if value.as_f64().is_some() => {}
                    Some(_) => {
                        errors.push(format!("{at}: engine \"{name}\" needs a numeric score"))
                    }
                    None => errors.push(format!("{at}: engine \"{name}\" needs a score")),
                }
                if let Some((_, requires)) = fields.iter().find(|(key, _)| key == "requires") {
                    match requires.as_array() {
                        Some(list) if list.iter().all(|item| item.as_str().is_some()) => {}
                        Some(_) => errors.push(format!(
                            "{at}: engine \"{name}\" \"requires\" must be strings"
                        )),
                        None => errors.push(format!(
                            "{at}: engine \"{name}\" \"requires\" must be an array"
                        )),
                    }
                }
            }
        }
        _ => errors.push(format!("{at}: \"engine\" must be a non-empty array")),
    }

    // ---- options --------------------------------------------------------
    let mut option_names: BTreeSet<String> = BTreeSet::new();
    let mut option_types: Vec<(String, String)> = Vec::new();
    let mut password_options = 0usize;
    if let Some(options) = get("options").and_then(Json::as_array) {
        for option in options {
            let Some(fields) = option.as_object() else {
                errors.push(format!("{at}: each option must be an object"));
                continue;
            };
            if fields
                .iter()
                .find(|(key, _)| key == "type")
                .and_then(|(_, value)| value.as_str())
                == Some("password")
            {
                password_options += 1;
            }
            check_option(
                at.as_str(),
                fields,
                &mut option_names,
                &mut option_types,
                errors,
            );
        }
    } else if get("options").is_some() {
        errors.push(format!("{at}: \"options\" must be an array"));
    }
    if password_options > 1 {
        // `{password_file}` is a single channel; two secrets in one recipe
        // cannot be addressed safely (§3.8).
        errors.push(format!("{at}: at most one \"password\" option per recipe"));
    }

    // `show_if` / `enable_if` may name any option regardless of declaration
    // order, so they are checked once every name is known.
    if let Some(options) = get("options").and_then(Json::as_array) {
        for option in options {
            let Some(fields) = option.as_object() else {
                continue;
            };
            let name = fields
                .iter()
                .find(|(key, _)| key == "name")
                .map(|(_, value)| value.as_str().unwrap_or("?"))
                .unwrap_or("?");
            for key in ["show_if", "enable_if"] {
                if let Some((_, condition)) = fields.iter().find(|(field, _)| field == key) {
                    check_condition(
                        condition,
                        &option_names,
                        at.as_str(),
                        &format!("option \"{name}\" {key}"),
                        errors,
                    );
                }
            }
        }
    }

    check_presets(
        at.as_str(),
        get("presets"),
        &option_names,
        &option_types,
        errors,
    );

    // ---- steps ----------------------------------------------------------
    let mut placeholders: BTreeSet<String> = BTreeSet::new();
    match get("steps").and_then(Json::as_array) {
        Some(phases) if !phases.is_empty() => {
            for (phase_index, phase) in phases.iter().enumerate() {
                let Some(steps) = phase.as_array() else {
                    errors.push(format!(
                        "{at}: steps[{phase_index}] must be an array of steps"
                    ));
                    continue;
                };
                if steps.is_empty() {
                    errors.push(format!("{at}: steps[{phase_index}] is empty"));
                    continue;
                }
                for (step_index, step) in steps.iter().enumerate() {
                    let Some(fields) = step.as_object() else {
                        errors.push(format!(
                            "{at}: steps[{phase_index}][{step_index}] must be an object"
                        ));
                        continue;
                    };
                    check_step(
                        at.as_str(),
                        phase_index,
                        step_index,
                        fields,
                        &engine_ids,
                        &option_names,
                        &mut placeholders,
                        errors,
                    );
                }
            }
        }
        _ => errors.push(format!(
            "{at}: \"steps\" must be a non-empty array of phases"
        )),
    }

    // Every placeholder must resolve: a path, an option, a computed value, or
    // a time-range half. A password is the one name that must never appear.
    for placeholder in &placeholders {
        if PATHS.contains(&placeholder.as_str())
            || COMPUTED.contains(&placeholder.as_str())
            || EXPANDS.contains(&placeholder.as_str())
        {
            continue;
        }
        let split = ["_start", "_end"].iter().find_map(|suffix| {
            placeholder.strip_suffix(suffix).filter(|base| {
                option_types
                    .iter()
                    .any(|(name, kind)| name == base && kind == "time_range")
            })
        });
        if split.is_some() {
            continue;
        }
        match option_types.iter().find(|(name, _)| name == placeholder) {
            Some((_, kind)) if kind == "password" => errors.push(format!(
                "{at}: \"{{{placeholder}}}\" is a password; it must never reach argv"
            )),
            Some(_) => {}
            None => errors.push(format!(
                "{at}: \"{{{placeholder}}}\" is not a path, an option or a computed value"
            )),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn check_step(
    at: &str,
    phase: usize,
    index: usize,
    step: &[(String, Json)],
    engine_ids: &BTreeSet<&str>,
    option_names: &BTreeSet<String>,
    placeholders: &mut BTreeSet<String>,
    errors: &mut Vec<String>,
) {
    let at = format!("{at}: steps[{phase}][{index}]");
    let get = |key: &str| step.iter().find(|(name, _)| name == key).map(|(_, v)| v);

    match get("engine").and_then(Json::as_str) {
        Some(name) if engine_ids.contains(name) => {}
        Some(name) => errors.push(format!(
            "{at}: engine \"{name}\" is not a candidate of this recipe"
        )),
        None => errors.push(format!("{at}: missing \"engine\"")),
    }

    // A native step names a built-in operation instead of running an
    // executable, so it carries neither a command line nor a sibling tool nor
    // an engine-written path (3.1). Every other engine is the opposite.
    if get("engine").and_then(Json::as_str) == Some("native") {
        match get("native") {
            Some(Json::Str(name)) if NATIVE_OPS.contains(&name.as_str()) => {}
            Some(Json::Str(name)) => {
                errors.push(format!("{at}: unknown native operation \"{name}\""))
            }
            Some(_) => errors.push(format!("{at}: \"native\" must be a string")),
            None => errors.push(format!(
                "{at}: a native step must name a \"native\" operation"
            )),
        }
        for key in ["argv", "tool", "produce", "folder"] {
            if get(key).is_some() {
                errors.push(format!("{at}: a native step has no \"{key}\""));
            }
        }
        return;
    }
    if get("native").is_some() {
        errors.push(format!("{at}: \"native\" is only valid on a native step"));
    }

    let Some(argv) = get("argv").and_then(Json::as_array) else {
        errors.push(format!("{at}: missing \"argv\" token array"));
        return;
    };
    if argv.is_empty() {
        errors.push(format!("{at}: \"argv\" is empty"));
        return;
    }

    // An engine that writes its own file name (LibreOffice) declares the path
    // it produced; the queue moves it to {out} afterwards.
    if let Some((_, produce)) = step.iter().find(|(name, _)| name == "produce") {
        match produce.as_str() {
            Some(text) => {
                for name in find_placeholders(text) {
                    placeholders.insert(name);
                }
            }
            None => errors.push(format!("{at}: \"produce\" must be a string")),
        }
    }

    // A family engine (Poppler ships pdftoppm/pdfseparate/pdfimages next to
    // the located pdftotext) names the sibling binary to run instead.
    if let Some((_, tool)) = step.iter().find(|(name, _)| name == "tool") {
        match tool.as_str() {
            Some(name) if !name.is_empty() && !name.contains(['/', '\\', '{', '}']) => {}
            Some(_) => errors.push(format!("{at}: \"tool\" must be a bare executable name")),
            None => errors.push(format!("{at}: \"tool\" must be a string")),
        }
    }
    // A step that leaves a directory behind (`produce` names it) says which
    // word the folder takes beside the input: `report_pages`, `report_images`.
    if let Some((_, folder)) = step.iter().find(|(name, _)| name == "folder") {
        match folder.as_str() {
            Some(name) if !name.is_empty() && name.chars().all(is_folder_word) => {}
            Some(_) => errors.push(format!(
                "{at}: \"folder\" must be a lowercase word (pages, images, slides)"
            )),
            None => errors.push(format!("{at}: \"folder\" must be a string")),
        }
        if get("produce").is_none() {
            errors.push(format!("{at}: \"folder\" needs a \"produce\" path"));
        }
    }
    for (position, token) in argv.iter().enumerate() {
        match token {
            Json::Str(text) => {
                for name in find_placeholders(text) {
                    placeholders.insert(name);
                }
            }
            Json::Obj(fields) => {
                // A conditional group: { "when": …, "then": […], "else": […] }.
                let when = fields.iter().find(|(key, _)| key == "when");
                let then = fields.iter().find(|(key, _)| key == "then");
                match (when, then) {
                    (Some((_, condition)), Some((_, then_tokens))) => {
                        check_condition(
                            condition,
                            option_names,
                            at.as_str(),
                            &format!("argv[{position}] \"when\""),
                            errors,
                        );
                        collect_group(then_tokens, placeholders, errors, &at, position, "then");
                        if let Some((_, else_tokens)) = fields.iter().find(|(key, _)| key == "else")
                        {
                            collect_group(else_tokens, placeholders, errors, &at, position, "else");
                        }
                    }
                    (None, _) => errors.push(format!(
                        "{at}: argv[{position}] is an object but has no \"when\""
                    )),
                    (_, None) => errors.push(format!(
                        "{at}: argv[{position}] is an object but has no \"then\""
                    )),
                }
            }
            _ => errors.push(format!(
                "{at}: argv[{position}] must be a string or a conditional object"
            )),
        }
    }
}

fn collect_group(
    tokens: &Json,
    placeholders: &mut BTreeSet<String>,
    errors: &mut Vec<String>,
    at: &str,
    position: usize,
    branch: &str,
) {
    let Some(list) = tokens.as_array() else {
        errors.push(format!(
            "{at}: argv[{position}] \"{branch}\" must be an array of tokens"
        ));
        return;
    };
    for token in list {
        match token {
            Json::Str(text) => {
                for name in find_placeholders(text) {
                    placeholders.insert(name);
                }
            }
            Json::Obj(_) => errors.push(format!(
                "{at}: argv[{position}] \"{branch}\" cannot nest another conditional"
            )),
            _ => errors.push(format!(
                "{at}: argv[{position}] \"{branch}\" entries must be strings"
            )),
        }
    }
}

// ----------------------------------------------------------------- options

fn check_option(
    at: &str,
    option: &[(String, Json)],
    names: &mut BTreeSet<String>,
    types: &mut Vec<(String, String)>,
    errors: &mut Vec<String>,
) {
    let get = |key: &str| option.iter().find(|(name, _)| name == key).map(|(_, v)| v);

    let name = get("name").and_then(Json::as_str).unwrap_or("");
    if !is_option_name(name) {
        errors.push(format!(
            "{at}: option name \"{name}\" must be lowercase letters, digits, - or _"
        ));
        return;
    }
    if !names.insert(name.to_string()) {
        errors.push(format!("{at}: duplicate option name \"{name}\""));
        return;
    }
    let at = format!("{at}: option \"{name}\"");

    let Some(kind) = get("type").and_then(Json::as_str) else {
        errors.push(format!("{at}: missing \"type\""));
        return;
    };
    if !OPTION_TYPES.contains(&kind) {
        errors.push(format!("{at}: unknown type \"{kind}\""));
        return;
    }
    types.push((name.to_string(), kind.to_string()));
    require_str(option, "label", &at, errors);

    // A password never reaches argv (§3.8); `password_file` is the only
    // placeholder a password option may contribute, and it is supplied by the
    // queue, not by this recipe.
    if kind == "password" {
        if let Some(default) = get("default").and_then(Json::as_str) {
            if !default.is_empty() {
                errors.push(format!("{at}: a password default must be empty"));
            }
        }
        return;
    }

    match kind {
        "choice" | "segmented" => {
            let Some(values) = get("values").and_then(Json::as_array) else {
                errors.push(format!("{at}: \"{kind}\" needs \"values\""));
                return;
            };
            if values.is_empty() {
                errors.push(format!("{at}: \"values\" is empty"));
                return;
            }
            let items: Vec<&str> = values.iter().filter_map(Json::as_str).collect();
            if items.len() != values.len() {
                errors.push(format!("{at}: \"values\" entries must be strings"));
                return;
            }
            let default = get("default").and_then(Json::as_str).unwrap_or("");
            if !items.contains(&default) {
                errors.push(format!(
                    "{at}: default \"{default}\" is not one of {items:?}"
                ));
            }
            check_map(at.as_str(), get("map"), &items, errors);
        }
        "slider" | "stepper" => {
            let min = get("min").and_then(Json::as_f64);
            let max = get("max").and_then(Json::as_f64);
            let default = get("default").and_then(Json::as_f64);
            match (min, max, default) {
                (Some(min), Some(max), Some(default)) if min < max => {
                    if default < min || default > max {
                        errors.push(format!("{at}: default {default} is outside {min}..={max}"));
                    }
                }
                (Some(min), Some(max), _) if min >= max => {
                    errors.push(format!("{at}: min {min} must be below max {max}"));
                }
                (Some(_), Some(_), None) => errors.push(format!("{at}: missing \"default\"")),
                _ => errors.push(format!(
                    "{at}: \"{kind}\" needs numeric \"min\", \"max\", \"default\""
                )),
            }
        }
        "toggle" => {
            if get("default").and_then(Json::as_bool).is_none() {
                errors.push(format!("{at}: \"toggle\" needs a boolean \"default\""));
            }
            check_map(at.as_str(), get("map"), &["true", "false"], errors);
        }
        "size_target" => {
            let min = get("min").and_then(Json::as_f64);
            let max = get("max").and_then(Json::as_f64);
            let default = get("default").and_then(Json::as_f64);
            match (min, max, default) {
                (Some(min), Some(max), Some(default))
                    if min < max && (min..=max).contains(&default) => {}
                (Some(min), Some(max), _) if min >= max => {
                    errors.push(format!("{at}: min {min} must be below max {max}"));
                }
                (Some(min), Some(max), Some(default)) => {
                    errors.push(format!("{at}: default {default} is outside {min}..={max}"))
                }
                _ => errors.push(format!(
                    "{at}: \"size_target\" needs numeric \"min\", \"max\", \"default\" (MB)"
                )),
            }
        }
        "time_range" => match get("default").and_then(Json::as_array) {
            Some(range) if range.len() == 2 && range.iter().all(|v| v.as_f64().is_some()) => {}
            Some(_) => errors.push(format!(
                "{at}: \"time_range\" default must be [start_seconds, end_seconds]"
            )),
            None => errors.push(format!(
                "{at}: \"time_range\" needs a two-number \"default\""
            )),
        },
        "text" => {
            if get("default").and_then(Json::as_str).is_none() {
                errors.push(format!("{at}: \"text\" needs a string \"default\""));
            }
        }
        "language_multi" => match get("default").and_then(Json::as_array) {
            Some(list) if list.iter().all(|v| v.as_str().is_some()) => {}
            Some(_) => errors.push(format!(
                "{at}: \"language_multi\" default must be an array of codes"
            )),
            None => errors.push(format!(
                "{at}: \"language_multi\" needs an array \"default\" (may be empty)"
            )),
        },
        "password" => unreachable!("handled above"),
        _ => {}
    }
}

fn check_map(at: &str, map: Option<&Json>, allowed: &[&str], errors: &mut Vec<String>) {
    let Some(Json::Obj(pairs)) = map else {
        return;
    };
    for (key, value) in pairs {
        if !allowed.contains(&key.as_str()) {
            errors.push(format!(
                "{at}: map key \"{key}\" is not a value of this option"
            ));
        }
        if value.as_str().is_none() {
            errors.push(format!("{at}: map value for \"{key}\" must be a string"));
        }
    }
}

fn check_presets(
    at: &str,
    presets: Option<&Json>,
    names: &BTreeSet<String>,
    types: &[(String, String)],
    errors: &mut Vec<String>,
) {
    let Some(list) = presets else {
        return;
    };
    let Some(presets) = list.as_array() else {
        errors.push(format!("{at}: \"presets\" must be an array"));
        return;
    };
    for preset in presets {
        let Some(fields) = preset.as_object() else {
            errors.push(format!("{at}: each preset must be an object"));
            continue;
        };
        let label = fields
            .iter()
            .find(|(key, _)| key == "name")
            .map(|(_, value)| value.as_str().unwrap_or(""))
            .unwrap_or("");
        if label.is_empty() {
            errors.push(format!("{at}: a preset needs a \"name\""));
            continue;
        }
        let Some(values) = fields
            .iter()
            .find(|(key, _)| key == "values")
            .map(|(_, value)| value)
            .and_then(Json::as_object)
        else {
            errors.push(format!("{at}: preset \"{label}\" needs \"values\""));
            continue;
        };
        for (key, value) in values {
            if !names.contains(key) {
                errors.push(format!(
                    "{at}: preset \"{label}\" sets unknown option \"{key}\""
                ));
                continue;
            }
            let kind = types
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, kind)| kind.as_str())
                .unwrap_or("");
            preset_value_fits(kind, key, value, at, label, errors);
        }
    }
}

fn preset_value_fits(
    kind: &str,
    key: &str,
    value: &Json,
    at: &str,
    label: &str,
    errors: &mut Vec<String>,
) {
    let fits = match kind {
        "choice" | "segmented" | "text" => value.as_str().is_some(),
        "toggle" => value.as_bool().is_some(),
        "slider" | "stepper" | "size_target" => value.as_f64().is_some(),
        "time_range" => value
            .as_array()
            .is_some_and(|range| range.len() == 2 && range.iter().all(|v| v.as_f64().is_some())),
        "language_multi" => value
            .as_array()
            .is_some_and(|list| list.iter().all(|v| v.as_str().is_some())),
        _ => true,
    };
    if !fits {
        errors.push(format!(
            "{at}: preset \"{label}\" value for \"{key}\" does not match type \"{kind}\""
        ));
    }
}

// -------------------------------------------------------------- conditions

fn check_condition(
    condition: &Json,
    names: &BTreeSet<String>,
    at: &str,
    where_: &str,
    errors: &mut Vec<String>,
) {
    let Some(fields) = condition.as_object() else {
        errors.push(format!("{at}: {where_} must be an object"));
        return;
    };
    let option = fields.iter().find(|(key, _)| key == "option");
    let capability = fields.iter().find(|(key, _)| key == "capability");
    match (option, capability) {
        (Some((_, value)), None) => match value.as_str() {
            Some(name) if names.contains(name) => {}
            Some(name) => errors.push(format!("{at}: {where_} names unknown option \"{name}\"")),
            None => errors.push(format!("{at}: {where_} \"option\" must be a string")),
        },
        (None, Some((_, value))) if value.as_str().is_some() => {}
        (None, Some(_)) => errors.push(format!("{at}: {where_} \"capability\" must be a string")),
        (Some(_), Some(_)) => errors.push(format!(
            "{at}: {where_} cannot have both \"option\" and \"capability\""
        )),
        (None, None) => errors.push(format!("{at}: {where_} needs \"option\" or \"capability\"")),
    }
}

// ----------------------------------------------------------------- helpers

fn require_str(fields: &[(String, Json)], key: &str, at: &str, errors: &mut Vec<String>) {
    match fields.iter().find(|(name, _)| name == key) {
        Some((_, value)) if value.as_str().is_some_and(|text| !text.is_empty()) => {}
        Some(_) => errors.push(format!("{at}: \"{key}\" must be a non-empty string")),
        None => errors.push(format!("{at}: missing \"{key}\"")),
    }
}

fn one_of(
    fields: &[(String, Json)],
    key: &str,
    allowed: &[&str],
    at: &str,
    errors: &mut Vec<String>,
) {
    match fields.iter().find(|(name, _)| name == key) {
        Some((_, value)) => match value.as_str() {
            Some(text) if allowed.contains(&text) => {}
            Some(text) => errors.push(format!(
                "{at}: \"{key}\" must be one of {allowed:?}, got \"{text}\""
            )),
            None => errors.push(format!("{at}: \"{key}\" must be a string")),
        },
        None => errors.push(format!("{at}: missing \"{key}\"")),
    }
}

/// Every `{name}` inside one argv token.
fn find_placeholders(token: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = token;
    while let Some(start) = rest.find('{') {
        rest = &rest[start + 1..];
        let Some(end) = rest.find('}') else {
            break;
        };
        let name = &rest[..end];
        if !name.is_empty() {
            found.push(name.to_string());
        }
        rest = &rest[end + 1..];
    }
    found
}

fn is_dotted_id(id: &str) -> bool {
    id.split('.').all(|word| {
        !word.is_empty()
            && word
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    }) && id.contains('.')
}

fn is_option_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// A folder word joins the input's stem as `name_<word>`; it must not carry a
/// path, a brace or a space (§3.5 output naming).
fn is_folder_word(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-'
}

fn is_extension(ext: &str) -> bool {
    !ext.is_empty()
        && ext.starts_with(|c: char| c.is_ascii_lowercase())
        && ext
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}
