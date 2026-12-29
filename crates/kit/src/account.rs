//! The licence in the settings of every app. It stands there only when there is something to have: once Quarter has a
//! key that signs licences, or with one for trying in a developer build (feature "account-try"). Until then nobody is
//! asked for anything.

use std::rc::Rc;
use std::sync::{Mutex, PoisonError};

use gpui::{App, FontWeight, div, prelude::*, px, relative};
use quarter_account::{Keyring, SystemClock, licence};

use crate::settings::{Extra, quarter_dir};
use crate::{Kind, button, c, icon};

/// Why the last one was not taken.
static SAID: Mutex<Option<String>> = Mutex::new(None);

/// The keys of Quarter that this app knows. A developer build may add one for trying: see [`try_key`].
fn keys() -> Keyring {
    let mut k = Keyring::builtin();
    if let Some((id, b)) = try_key(try_text().as_deref()) {
        let _ = k.add_bytes(id, &b);
    }
    k
}

/// True only in a build for developers made with the feature "account-try". A release build is never one.
const TRY: bool = cfg!(all(feature = "account-try", debug_assertions));

/// The text of QUARTER_ACCOUNT_TRY. Only a developer build with "account-try" reads it.
/// The test try_key_gate in quarter-account holds this gate, so keep the two lines above the read as they are.
#[cfg(all(feature = "account-try", debug_assertions))]
fn try_text() -> Option<String> {
    std::env::var("QUARTER_ACCOUNT_TRY").ok()
}

/// Every other build reads nothing from outside.
#[cfg(not(all(feature = "account-try", debug_assertions)))]
fn try_text() -> Option<String> {
    None
}

/// The key for trying in the text "try:<64 letters in hex>", if the text is one and this build takes one.
fn try_key(text: Option<&str>) -> Option<(&str, [u8; 32])> {
    if !TRY {
        return None;
    }
    let (id, key) = text?.split_once(':')?;
    let b: Option<Vec<u8>> = (0..32).map(|i| u8::from_str_radix(key.get(i * 2..i * 2 + 2)?, 16).ok()).collect();
    Some((id, <[u8; 32]>::try_from(b?).ok()?))
}

/// The part of the page "About", if there is one.
pub fn extra() -> Option<Extra> {
    if keys().is_empty() {
        return None;
    }
    let draw = Rc::new(|t: &quarter_shell::theme::Theme, _: &mut gpui::Window, _: &mut App| {
        let Some(dir) = quarter_dir() else { return div().into_any_element() };
        let now = licence::standing(&dir, &keys(), &SystemClock);
        let good = matches!(now, licence::Standing::Good { .. });
        let none = now == licence::Standing::None;
        let (put, gone) = (dir.clone(), dir);
        div().flex().flex_col().gap_2().px_4().py_3()
            .child(div().flex().items_center().gap_2().child(icon(if good { "circle-check" } else { "info" }, 15., c(if good { t.added_edge } else { t.ink_3 }))).child(div().font_weight(FontWeight::MEDIUM).child(now.say())))
            .child(div().text_size(px(12.)).line_height(relative(1.45)).text_color(c(t.ink_3)).child("Your files open, with a licence and without one. It is checked on this computer, and works without a network."))
            .children(SAID.lock().unwrap_or_else(PoisonError::into_inner).clone().map(|e| div().text_size(px(crate::scale::LABEL)).text_color(c(t.removed_ink)).child(e)))
            .child(div().flex().gap_2()
                .child(button(t, "licence-put", "Use the one that I copied", Some("copy"), Kind::Quiet, move |_, _, cx| {
                    let text = cx.read_from_clipboard().and_then(|i| i.text()).unwrap_or_default();
                    *SAID.lock().unwrap_or_else(PoisonError::into_inner) = licence::put(&put, &text, &keys(), &SystemClock).err().map(|e| if text.trim().is_empty() { "Nothing is copied yet.".into() } else { e });
                    cx.refresh_windows();
                }))
                .when(!none, |d| d.child(button(t, "licence-gone", "Remove it", Some("x"), Kind::Quiet, move |_, _, cx| {
                    let _ = licence::remove(&gone);
                    cx.refresh_windows();
                }))))
            .into_any_element()
    });
    Some(Extra { page: "about", title: "Licence", about: "licence account plan team student", draw })
}

#[cfg(test)]
mod tests {
    use super::try_key;

    /// A well formed key for trying.
    fn good() -> String {
        format!("try:{}", "ab".repeat(32))
    }

    /// Without the feature "account-try" (the default), and in every release build, no key comes in from outside.
    #[cfg(not(all(feature = "account-try", debug_assertions)))]
    #[test]
    fn the_try_key_is_ignored_without_the_feature() {
        assert_eq!(try_key(Some(&good())), None);
        assert_eq!(try_key(None), None);
    }

    /// With the feature, in a build for developers, a well formed key is read and a bad one is not.
    #[cfg(all(feature = "account-try", debug_assertions))]
    #[test]
    fn the_try_key_is_read_with_the_feature() {
        assert_eq!(try_key(Some(&good())), Some(("try", [0xab; 32])));
        assert_eq!(try_key(Some("try:abc")), None);
        assert_eq!(try_key(Some("no colon")), None);
    }
}
