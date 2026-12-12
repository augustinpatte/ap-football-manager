//! Saving an export the screen built: a CSV table or a Markdown summary.
//!
//! The native save dialog is opened here, so the webview never names a path: the file goes where the
//! player chooses, under a sanitized suggested name, and the dialog itself asks before replacing an
//! existing file. What is written is exactly the text the screen sent.

use std::path::{Path, PathBuf};

use tauri_plugin_dialog::DialogExt;

/// Larger than any table or summary the screens build.
const CONTENTS_MAX_BYTES: usize = 4 * 1024 * 1024;
const NAME_MAX_CHARS: usize = 80;
const ERR_TYPE: &str = "be.error.export.unsupportedType";
const ERR_SIZE: &str = "be.error.export.tooLarge";
const ERR_WRITE: &str = "be.error.export.writeFailed";
const ERR_EXISTS: &str = "be.error.export.alreadyExists";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Csv,
    Markdown,
}

impl Format {
    fn of(name: &str) -> Option<Self> {
        match Path::new(name).extension()?.to_str()? {
            "csv" => Some(Self::Csv),
            "md" => Some(Self::Markdown),
            _ => None,
        }
    }

    fn extension(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Markdown => "md",
        }
    }
}

/// A file name with nothing a path or a filesystem would read into it: no separator, reserved
/// character or control character, no leading dot, bounded, never empty.
fn suggested_name(wanted: &str, format: Format) -> String {
    let stem = wanted.rsplit_once('.').map_or(wanted, |(stem, _)| stem);
    let cleaned: String = stem
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .take(NAME_MAX_CHARS)
        .collect();
    let trimmed = cleaned.trim_matches(|c: char| c == '.' || c == '-' || c.is_whitespace());
    let stem = if trimmed.is_empty() {
        "export"
    } else {
        trimmed
    };
    format!("{stem}.{}", format.extension())
}

/// The chosen path with the format's extension, so a name typed without one still opens.
fn with_extension(path: PathBuf, format: Format) -> PathBuf {
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(format.extension()))
    {
        return path;
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".");
    name.push(format.extension());
    path.with_file_name(name)
}

/// Where to write for the path the dialog returned. The dialog asks before replacing the file it
/// names; a name the extension had to be added to was never asked about, so an existing file there
/// is left alone.
fn destination(chosen: PathBuf, format: Format) -> Result<PathBuf, String> {
    let path = with_extension(chosen.clone(), format);
    if path != chosen && path.exists() {
        return Err(ERR_EXISTS.to_string());
    }
    Ok(path)
}

fn write(path: &Path, contents: &str) -> Result<(), String> {
    db::atomic_write::write_atomically(path, contents.as_bytes()).map_err(|error| {
        log::warn!("an export could not be written: {}", error.kind());
        ERR_WRITE.to_string()
    })
}

fn accept(file_name: &str, contents: &str) -> Result<Format, String> {
    let format = Format::of(file_name).ok_or_else(|| ERR_TYPE.to_string())?;
    if contents.len() > CONTENTS_MAX_BYTES {
        return Err(ERR_SIZE.to_string());
    }
    Ok(format)
}

/// Asks where to save and writes there. `false` when the player cancels.
#[tauri::command]
pub async fn save_export(
    app: tauri::AppHandle,
    file_name: String,
    contents: String,
) -> Result<bool, String> {
    let format = accept(&file_name, &contents)?;
    let Some(chosen) = app
        .dialog()
        .file()
        .set_file_name(suggested_name(&file_name, format))
        .add_filter(format.extension().to_uppercase(), &[format.extension()])
        .blocking_save_file()
    else {
        return Ok(false);
    };
    let chosen = chosen.into_path().map_err(|_| ERR_WRITE.to_string())?;
    write(&destination(chosen, format)?, &contents)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Given names carrying separators, reserved and control characters, dots and nothing at all,
    ///   in several alphabets
    /// Then the suggested name is a plain file name of the right type that keeps its letters.
    #[test]
    fn a_suggested_name_cannot_leave_its_folder() {
        let name = |wanted| suggested_name(wanted, Format::Csv);
        assert_eq!(name("../../etc/passwd.csv"), "etc-passwd.csv");
        assert_eq!(name("a\\b:c*d?\"e<f>g|h.csv"), "a-b-c-d--e-f-g-h.csv");
        assert_eq!(name("...hidden.csv"), "hidden.csv");
        assert_eq!(name("line\nbreak\u{7}.csv"), "line-break.csv");
        assert_eq!(name(".csv"), "export.csv");
        assert_eq!(
            name("Équipe – Bayern München 球队.csv"),
            "Équipe – Bayern München 球队.csv"
        );
        assert!(name(&"x".repeat(400)).chars().count() <= NAME_MAX_CHARS + 4);
    }

    /// Given a type that is not an export, and a text far beyond any export
    /// Then each is refused with its key before any dialog.
    #[test]
    fn only_bounded_exports_are_accepted() {
        assert_eq!(accept("a.sh", "x").unwrap_err(), ERR_TYPE);
        assert_eq!(accept("a", "x").unwrap_err(), ERR_TYPE);
        assert_eq!(
            accept("a.csv", &"x".repeat(CONTENTS_MAX_BYTES + 1)).unwrap_err(),
            ERR_SIZE
        );
        assert_eq!(accept("a.md", "x").unwrap(), Format::Markdown);
    }

    /// Given a chosen name with and without its extension
    /// Then the file written has it once.
    #[test]
    fn the_extension_is_added_when_left_out() {
        let at = |p: &str| with_extension(PathBuf::from(p), Format::Csv);
        assert_eq!(at("/tmp/table"), PathBuf::from("/tmp/table.csv"));
        assert_eq!(at("/tmp/table.CSV"), PathBuf::from("/tmp/table.CSV"));
        assert_eq!(at("/tmp/v1.2"), PathBuf::from("/tmp/v1.2.csv"));
    }

    /// Given a name the extension is added to, where a file of that name already exists
    /// Then it is not replaced: the player was never asked about it. A name the dialog returned
    ///   whole is replaced, as the dialog asked.
    #[test]
    fn a_file_the_dialog_did_not_name_is_not_replaced() {
        let dir = tempfile::tempdir().expect("temp dir");
        let existing = dir.path().join("table.csv");
        std::fs::write(&existing, "kept").expect("seed");
        assert_eq!(
            destination(dir.path().join("table"), Format::Csv).unwrap_err(),
            ERR_EXISTS
        );
        assert_eq!(
            destination(existing.clone(), Format::Csv).expect("asked by the dialog"),
            existing
        );
    }

    /// Given text with accents, CJK and line breaks, and a destination that cannot be written
    /// Then the file holds exactly that text, and the failure is the export's key, not a path.
    #[test]
    fn the_text_is_written_as_sent_and_a_failure_names_no_path() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("t.csv");
        let text = "\u{feff}nom;é,\"球\"\r\n=1\r\n";
        write(&path, text).expect("written");
        assert_eq!(std::fs::read_to_string(&path).expect("read"), text);
        assert_eq!(write(dir.path(), "x").unwrap_err(), ERR_WRITE);
    }
}
