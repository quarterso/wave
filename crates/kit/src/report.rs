//! Writes a report where the person wants it: as a page, which opens in the browser and prints or becomes a PDF there,
//! or as an Excel workbook. The same for every app.

use std::path::Path;

use gpui::{AppContext as _, Context};
use quarter_report::{Report, book, page};

use crate::work::{self, Place, Signal};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum As {
    Page,
    Excel,
    /// Plain lines on the clipboard, with no file and no question.
    Text,
    /// The same with nothing cut, for a report whose content is in its parts and not in limits.
    Whole,
}

/// The name a report is offered under: the name, the day, and with a clock (hours and minutes) also the time, so that two
/// reports of one part never carry one name.
pub fn file_name(name: &str, date: &str, clock: Option<&str>, ext: &str) -> String {
    let plain: String = name.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '-' } else { c }).collect();
    match clock {
        Some(c) => format!("{plain}-{date}-{c}.{ext}"),
        None => format!("{plain}-{date}.{ext}"),
    }
}

#[cfg(test)]
mod name_tests {
    use super::file_name;

    #[test]
    fn a_report_is_named_by_what_it_is_of_and_when() {
        assert_eq!(file_name("Arm: crane / A", "2026-12-16", None, "html"), "Arm- crane - A-2026-12-16.html");
        assert_eq!(file_name("Arm: crane / A", "2026-12-16", Some("1432"), "html"), "Arm- crane - A-2026-12-16-1432.html");
    }
}

/// Asks for a place and writes there. `then` gets one sentence for the person, and whether it went well. It is not
/// called when they close the question.
pub fn keep<T: 'static>(report: &Report, kind: As, folder: &Path, name: &str, cx: &mut Context<T>, then: impl FnOnce(&mut T, String, bool, &mut Context<T>) + 'static) {
    keep_with(report, kind, folder, name, false, cx, then)
}

/// The files that were saved last, each with the sentence that said so: an app that saves quietly shows an Open button beside
/// that sentence.
static LAST: std::sync::Mutex<Vec<(String, std::path::PathBuf)>> = std::sync::Mutex::new(Vec::new());

/// Where the report with this sentence was saved, for a button that opens it.
pub fn saved_for(sentence: &str) -> Option<std::path::PathBuf> {
    LAST.lock().ok()?.iter().rev().find(|l| l.0 == sentence).map(|l| l.1.clone())
}

/// Remembers a file that an app wrote by itself, with the sentence that says so, for the same Open button.
pub fn saved_as(sentence: &str, file: &Path) {
    if let Ok(mut l) = LAST.lock() {
        if l.len() > 15 {
            l.remove(0);
        }
        l.push((sentence.to_string(), file.to_path_buf()));
    }
}

/// [`keep`], and with `quiet` a page is not opened in the browser (the person opens it from the sentence that says it was saved)
/// and the name has the time in it, so that a later report of the same part never takes the name of an earlier one.
pub fn keep_with<T: 'static>(report: &Report, kind: As, folder: &Path, name: &str, quiet: bool, cx: &mut Context<T>, then: impl FnOnce(&mut T, String, bool, &mut Context<T>) + 'static) {
    keep_at(report, kind, folder, name, quiet, |_, _| None, cx, then)
}

/// [`keep`], and once the person chose the place `not_over` says why nothing is written there, such as a file that is open in
/// the app. A report knows only the files that it is made of.
pub fn keep_unless<T: 'static>(report: &Report, kind: As, folder: &Path, name: &str, not_over: impl FnOnce(&mut T, &Path) -> Option<String> + 'static, cx: &mut Context<T>, then: impl FnOnce(&mut T, String, bool, &mut Context<T>) + 'static) {
    keep_at(report, kind, folder, name, false, not_over, cx, then)
}

/// Both: [`keep_with`] and [`keep_unless`].
#[allow(clippy::too_many_arguments)]
pub fn keep_at<T: 'static>(report: &Report, kind: As, folder: &Path, name: &str, quiet: bool, not_over: impl FnOnce(&mut T, &Path) -> Option<String> + 'static, cx: &mut Context<T>, then: impl FnOnce(&mut T, String, bool, &mut Context<T>) + 'static) {
    if matches!(kind, As::Text | As::Whole) {
        return copy(report, kind, cx, then);
    }
    let report = report.clone();
    let (ext, name) = offered(&report, kind, name, quiet);
    let rx = cx.prompt_for_new_path(&crate::save::dir(Some(folder)), Some(&name));
    cx.spawn(async move |this, cx| {
        let Ok(Ok(Some(f))) = rx.await else { return };
        let f = crate::save::with_extension(f, ext);
        crate::save::used(&f);
        let Ok(why) = this.update(cx, |t, _| not_over(t, &f)) else { return };
        if let Some(why) = why {
            this.update(cx, |t, cx| written(t, Err(why), kind, quiet, &f, cx, then)).ok();
            return;
        }
        let to = f.clone();
        let done = cx.background_spawn(async move {
            let bytes = made(&report, kind, &to)?;
            // Whole, or not at all: a full disk or a quit leaves an older report as it was.
            quarter_versions::whole(&to, bytes).map_err(|e| e.to_string())
        }).await;
        this.update(cx, |t, cx| written(t, done, kind, quiet, &f, cx, then)).ok();
    })
    .detach();
}

/// [`keep`] for a report of files that may be large. The page is made and written as a job in `place`, which can be stopped.
/// `still` is asked in that job, after the person chose the name and right before anything is written: an error says why the
/// report does not hold any more, such as a source that was changed meanwhile, and then no file is written.
#[allow(clippy::too_many_arguments)]
pub fn keep_if<T: 'static>(report: Report, kind: As, folder: &Path, name: &str, place: Place<T>, cx: &mut Context<T>, still: impl FnOnce(&Signal) -> Result<(), String> + Send + 'static, then: impl FnOnce(&mut T, String, bool, &mut Context<T>) + 'static) {
    if matches!(kind, As::Text | As::Whole) {
        return copy(&report, kind, cx, then);
    }
    let (ext, name) = offered(&report, kind, name, false);
    let rx = cx.prompt_for_new_path(&crate::save::dir(Some(folder)), Some(&name));
    cx.spawn(async move |this, cx| {
        let Ok(Ok(Some(f))) = rx.await else { return };
        let f = crate::save::with_extension(f, ext);
        crate::save::used(&f);
        let to = f.clone();
        this.update(cx, |t, cx| {
            // Two dialogs may stand open. A new job would stop the one that is being saved.
            if place(t).is_some() {
                return then(t, "Not saved: another report is still being saved. Save this one again after it.".into(), false, cx);
            }
            work::run(t, place, "Saving the report", cx, move |signal| {
                let bytes = made(&report, kind, &to)?;
                still(signal)?;
                if !signal.may_write() {
                    return Err(quarter_report::door::STOPPED.to_string());
                }
                quarter_versions::whole(&to, bytes).map_err(|e| e.to_string())
            }, move |t, done, cx| written(t, done, kind, false, &f, cx, then));
        })
        .ok();
    })
    .detach();
}

fn copy<T: 'static>(report: &Report, kind: As, cx: &mut Context<T>, then: impl FnOnce(&mut T, String, bool, &mut Context<T>) + 'static) {
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(if kind == As::Whole { report.whole_text() } else { report.plain() }));
    // Later, as the other two: the app may be in the middle of something with itself.
    cx.spawn(async move |this, cx| this.update(cx, |t, cx| then(t, "The result is copied as text. Paste it where you need it.".into(), true, cx)).ok()).detach();
}

/// The ending of the file, and the name that the dialog offers.
fn offered(report: &Report, kind: As, name: &str, quiet: bool) -> (&'static str, String) {
    let ext = if kind == As::Page { "html" } else { "xlsx" };
    let clock = quarter_report::clock();
    (ext, file_name(name, &report.date, quiet.then_some(clock.as_str()), ext))
}

/// The bytes of the page or the workbook that goes to `to`.
fn made(report: &Report, kind: As, to: &Path) -> Result<Vec<u8>, String> {
    // The dialog has asked before it replaces a file, and people press yes. The files that the report is made of
    // are never written over, also when somebody changed one since it was read.
    let name = to.file_name().unwrap_or_default().to_string_lossy();
    if std::fs::read(to).is_ok_and(|old| report.made_of(&name, &old)) {
        return Err("this file is a source of the report and will not be overwritten. Choose a different name".to_string());
    }
    Ok(if kind == As::Page { page::page(report).into_bytes() } else { book::book(report)? })
}

fn written<T: 'static>(t: &mut T, done: Result<(), String>, kind: As, quiet: bool, f: &Path, cx: &mut Context<T>, then: impl FnOnce(&mut T, String, bool, &mut Context<T>) + 'static) {
    match done {
        Ok(()) => {
            if kind == As::Page && !quiet {
                cx.open_with_system(f);
            }
            let said = format!("Saved {}.", f.display());
            saved_as(&said, f);
            then(t, said, true, cx);
        }
        Err(e) => then(t, format!("Not saved: {e}."), false, cx),
    }
}
