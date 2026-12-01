//! Printer choice for File › Print: the system's printers and sending a PDF to one.
//!
//! On Linux and macOS the printers come from CUPS (`lpstat -a`, `lpstat -d`) and a job goes out
//! with `lp -d <printer> -n <copies> <file>`, each argument its own argv entry and no shell.
//! Elsewhere (Windows, the web) there is no list and the PDF opens in the viewer as before.

/// Lists the printers and the index of the one to preselect; `None` when the host can't list them.
pub type ListFn = Box<dyn Fn() -> Option<(Vec<String>, Option<usize>)>>;
/// Sends a PDF file to a named printer: (path, printer, copies).
pub type SendFn = Box<dyn FnMut(&str, &str, u32) -> Result<(), String>>;

/// The most printers the picker lists.
const MAX_PRINTERS: usize = 200;
/// Copies the Print page and `app.print` accept.
pub const COPIES: std::ops::RangeInclusive<u32> = 1..=999;

/// The host's printing hooks.
pub struct Printers {
    pub list: Option<ListFn>,
    pub send: Option<SendFn>,
}

impl Printers {
    /// No printer list: printing goes through the PDF viewer.
    pub fn none() -> Self {
        Self { list: None, send: None }
    }

    /// CUPS on Linux and macOS; nothing elsewhere.
    pub fn system() -> Self {
        #[cfg(all(unix, not(target_arch = "wasm32")))]
        {
            Self { list: Some(Box::new(cups::list)), send: Some(Box::new(cups::send)) }
        }
        #[cfg(not(all(unix, not(target_arch = "wasm32"))))]
        {
            Self::none()
        }
    }
}

impl Default for Printers {
    /// The system's printers, except in unit tests, which never run `lpstat` or `lp`.
    fn default() -> Self {
        if cfg!(test) { Self::none() } else { Self::system() }
    }
}

/// Printer names from `lpstat -a` output and the index of the default named by `lpstat -d`
/// output; the first printer when there is no default (or it isn't listed), none when the list is empty.
pub fn parse_lpstat(default_out: &str, list_out: &str) -> (Vec<String>, Option<usize>) {
    let mut names: Vec<String> = Vec::new();
    for line in list_out.lines() {
        let Some(name) = line.split_whitespace().next() else { continue };
        // Message lines ("lpstat: …") and option-like names are not destinations.
        if name.ends_with(':') || !is_printer_name(name) || names.iter().any(|n| n == name) {
            continue;
        }
        names.push(name.to_string());
        if names.len() >= MAX_PRINTERS {
            break;
        }
    }
    let default = default_out
        .lines()
        .find_map(|line| line.trim().strip_prefix("system default destination:"))
        .map(str::trim)
        .and_then(|d| names.iter().position(|n| n == d));
    let selected = default.or(if names.is_empty() { None } else { Some(0) });
    (names, selected)
}

/// A name `lp -d` reads as a destination, never as an option.
pub fn is_printer_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('-') && !name.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// The `lp` arguments that print `file` on `printer`, `copies` times (clamped to [`COPIES`]).
pub fn lp_args(printer: &str, copies: u32, file: &str) -> Result<Vec<String>, String> {
    if !is_printer_name(printer) {
        return Err(format!("“{printer}” is not a printer name"));
    }
    let copies = copies.clamp(*COPIES.start(), *COPIES.end());
    Ok(vec!["-d".into(), printer.into(), "-n".into(), copies.to_string(), file.into()])
}

/// The copies a Copies field value asks for: whole, clamped to [`COPIES`]; `last` when it is no number.
pub fn copies_from(value: Option<f64>, last: u32) -> u32 {
    match value {
        Some(v) if v.is_finite() => v.round().clamp(f64::from(*COPIES.start()), f64::from(*COPIES.end())) as u32,
        _ => last.clamp(*COPIES.start(), *COPIES.end()),
    }
}

#[cfg(all(unix, not(target_arch = "wasm32")))]
mod cups {
    use std::process::Command;

    /// Runs `lpstat` with untranslated output; its standard output when it succeeds.
    fn lpstat(flag: &str) -> Option<String> {
        let out = Command::new("lpstat").arg(flag).env("LC_ALL", "C").output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    pub(super) fn list() -> Option<(Vec<String>, Option<usize>)> {
        let listed = lpstat("-a")?;
        let default = lpstat("-d").unwrap_or_default();
        let found = super::parse_lpstat(&default, &listed);
        (!found.0.is_empty()).then_some(found)
    }

    pub(super) fn send(path: &str, printer: &str, copies: u32) -> Result<(), String> {
        let args = super::lp_args(printer, copies, path)?;
        let out = Command::new("lp").args(&args).env("LC_ALL", "C").output().map_err(|e| format!("lp: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            let message = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(if message.is_empty() { format!("lp failed ({})", out.status) } else { message })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_printer_is_preselected() {
        let list = "Office accepting requests since Mon 30 Nov 2026 09:00:00\nLab accepting requests since Mon 30 Nov 2026 09:00:00\n";
        let (names, selected) = parse_lpstat("system default destination: Office\n", list);
        assert_eq!(names, ["Office", "Lab"]);
        assert_eq!(selected, Some(0));
        let (names, selected) = parse_lpstat("system default destination: Lab\n", list);
        assert_eq!(selected.and_then(|i| names.get(i)).map(String::as_str), Some("Lab"));
    }

    #[test]
    fn without_a_default_the_first_printer_is_selected() {
        let (names, selected) = parse_lpstat("no system default destination\n", "Office accepting requests\nLab accepting requests\n");
        assert_eq!(selected.and_then(|i| names.get(i)).map(String::as_str), Some("Office"));
    }

    #[test]
    fn no_printers_selects_nothing() {
        // What a host without CUPS destinations prints; `lpstat` missing gives empty output.
        for list in ["", "lpstat: No destinations added.\n"] {
            let (names, selected) = parse_lpstat("", list);
            assert!(names.is_empty());
            assert_eq!(selected, None);
        }
        assert!(Printers::default().list.is_none(), "unit tests never run lpstat");
    }

    #[test]
    fn option_like_names_are_refused() {
        let (names, _) = parse_lpstat("", "-o accepting requests\nOk accepting requests\n");
        assert_eq!(names, ["Ok"]);
        assert!(lp_args("-o evil", 1, "/tmp/x.pdf").is_err());
        assert!(lp_args("", 1, "/tmp/x.pdf").is_err());
    }

    #[test]
    fn copies_are_whole_and_clamped() {
        assert_eq!(copies_from(Some(0.0), 3), 1);
        assert_eq!(copies_from(Some(5000.0), 3), 999);
        assert_eq!(copies_from(Some(2.4), 3), 2);
        assert_eq!(copies_from(None, 3), 3, "text that isn't a number keeps the last value");
        assert_eq!(copies_from(Some(f64::NAN), 7), 7);
    }

    #[test]
    fn lp_gets_printer_copies_and_file_as_separate_arguments() {
        assert_eq!(lp_args("Office", 3, "/tmp/deck (print).pdf").unwrap_or_default(), ["-d", "Office", "-n", "3", "/tmp/deck (print).pdf"]);
        assert_eq!(lp_args("Office", 0, "/tmp/a.pdf").unwrap_or_default().get(3).map(String::as_str), Some("1"));
        assert_eq!(lp_args("Office", 1200, "/tmp/a.pdf").unwrap_or_default().get(3).map(String::as_str), Some("999"));
    }
}
