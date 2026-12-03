//! native.rs — the built-in operations a recipe step can name.
//!
//! A step with `engine: "native"` runs here instead of an executable: the
//! queue hands it the staged path and the selection, and gets back either a
//! file it still has to deliver as `{stem}.{ext}` or the path of output the
//! operation already put in place. Nothing here spawns a process — the Native
//! engine is us, so §3.5's `CREATE_NO_WINDOW` / priority / Job Object rules
//! have nothing to attach to.

use std::fs;
use std::path::{Path, PathBuf};

use crate::convert::{jobs, multi};
use crate::engines::CancelToken;

/// Must match `recipe_schema::NATIVE_OPS`; `native_ops_match_the_schema_list`
/// keeps the two in step, so a recipe can never name an operation the queue
/// does not implement (or the reverse).
pub(crate) const OPS: &[&str] = &[
    "images-to-pdf",
    "csv-to-json",
    "zip-create",
    "zip-extract",
    "unpack-images",
];

/// What one native step produced.
#[derive(Debug)]
pub(crate) enum Produced {
    /// One file at the queue's staged path, still to be delivered beside the
    /// input under the first free `name (n).ext`.
    Staged,
    /// The operation delivered its own output (a folder, or several files
    /// beside the archive); this path is final.
    Delivered(PathBuf),
}

/// Run one native operation. `inputs` is the job's whole selection; the error
/// strings are user-facing and identical to the ones the old per-action path
/// reported, and a cancel is told apart from a failure by the token.
pub(crate) fn run(
    op: &str,
    staged: &Path,
    inputs: &[PathBuf],
    cancel: &CancelToken,
) -> Result<Produced, String> {
    if !OPS.contains(&op) {
        return Err(format!("{op} isn't a native operation."));
    }
    match op {
        "images-to-pdf" => images_to_pdf(staged, inputs, cancel),
        "csv-to-json" => csv_to_json(staged, inputs),
        "zip-create" => zip_create(staged, inputs, cancel),
        "zip-extract" => zip_extract(inputs, cancel),
        "unpack-images" => unpack_images(inputs),
        // Unreachable: `OPS` is checked above and kept equal to this match
        // by `native_ops_match_the_schema_list`.
        other => Err(format!("{other} isn't a native operation.")),
    }
}

/// Every input becomes one page of a single PDF, in selection order. The same
/// operation backs both the image → PDF tile and "Merge to PDF" on an image
/// selection; a one-file job is simply a one-page document.
fn images_to_pdf(
    staged: &Path,
    inputs: &[PathBuf],
    cancel: &CancelToken,
) -> Result<Produced, String> {
    if inputs.is_empty() {
        return Err("There is nothing to write.".into());
    }
    let mut pages = Vec::with_capacity(inputs.len());
    for input in inputs {
        if cancel.is_cancelled() {
            return Err("Cancelled.".into());
        }
        let (image, _, _) = jobs::decode(&input.to_string_lossy())?;
        pages.push(image);
    }
    let bytes = jobs::encode_pdf_pages(&pages)?;
    fs::write(staged, bytes).map_err(|error| format!("The file couldn't be written: {error}."))?;
    Ok(Produced::Staged)
}

/// CSV → JSON: the text is built by the same function the Native engine's own
/// job path uses, so both write byte-identical documents.
fn csv_to_json(staged: &Path, inputs: &[PathBuf]) -> Result<Produced, String> {
    let text = multi::csv_json_text(&single(inputs)?)?;
    fs::write(staged, text).map_err(|error| format!("The file couldn't be written: {error}."))?;
    Ok(Produced::Staged)
}

/// Pack the whole selection into one archive at the staged path. At least two
/// files, because a one-file archive is never what was asked for.
fn zip_create(staged: &Path, inputs: &[PathBuf], cancel: &CancelToken) -> Result<Produced, String> {
    if inputs.len() < 2 {
        return Err("Select at least two files to zip.".into());
    }
    multi::zip_write(&strings(inputs), staged, cancel)?;
    Ok(Produced::Staged)
}

/// Extract beside the archive itself, never replacing an existing file. Every
/// entry is validated and staged before any of it is moved into place, so a
/// rejected name leaves nothing behind; the first created file is what the row
/// opens.
fn zip_extract(inputs: &[PathBuf], cancel: &CancelToken) -> Result<Produced, String> {
    let created = multi::zip_extract(&single(inputs)?, cancel)?;
    let first = created
        .into_iter()
        .next()
        .ok_or_else(|| "This archive is empty.".to_string())?;
    Ok(Produced::Delivered(first.output))
}

/// Unpack every image inside a DOCX / ODT / EPUB package into one folder
/// beside the document.
fn unpack_images(inputs: &[PathBuf]) -> Result<Produced, String> {
    let created = multi::unpack_document_images(&single(inputs)?)?;
    Ok(Produced::Delivered(created.output))
}

fn single(inputs: &[PathBuf]) -> Result<String, String> {
    inputs
        .first()
        .map(|path| path.to_string_lossy().into_owned())
        .ok_or_else(|| "No input file.".to_string())
}

fn strings(inputs: &[PathBuf]) -> Vec<String> {
    inputs
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    /// The build-time schema check and the queue's dispatcher must name the
    /// same operations, or a recipe could pass `cargo build` and then fail at
    /// run time with "isn't a native operation". Every name is then handed to
    /// `run` with an empty selection: a handled operation reports its own
    /// "no input" style error, an unhandled one reports the fallback.
    #[test]
    fn native_ops_match_the_schema_list() {
        assert_eq!(
            super::OPS,
            crate::recipe_schema::NATIVE_OPS,
            "recipe_schema::NATIVE_OPS and convert::native::OPS have drifted"
        );
        let cancel = crate::engines::CancelToken::new();
        for op in crate::recipe_schema::NATIVE_OPS {
            let error = super::run(op, Path::new("out.bin"), &[], &cancel)
                .expect_err("an empty selection cannot produce output");
            assert!(
                !error.contains("isn't a native operation"),
                "{op} is in the schema but the queue does not implement it"
            );
        }
    }

    /// An unknown operation is refused rather than silently doing nothing.
    #[test]
    fn unknown_operations_are_refused() {
        let cancel = crate::engines::CancelToken::new();
        let error = super::run("make-coffee", Path::new("out.bin"), &[], &cancel).unwrap_err();
        assert!(error.contains("isn't a native operation"), "{error}");
    }

    /// The empty selection never reaches a decoder.
    #[test]
    fn empty_selection_is_refused() {
        let cancel = crate::engines::CancelToken::new();
        let error = super::run("images-to-pdf", Path::new("out.pdf"), &[], &cancel).unwrap_err();
        assert!(error.contains("nothing to write"), "{error}");
        let error = super::run("zip-create", Path::new("out.zip"), &[], &cancel).unwrap_err();
        assert!(error.contains("two files"), "{error}");
    }
}
