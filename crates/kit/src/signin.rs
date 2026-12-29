//! "Sign in" in the settings, on the page About. Optional: every file opens, is edited and saved without an account.
//!
//! The rules:
//! - Nothing here makes a request until the person presses Sign in. Drawing the page reads only memory.
//! - Until there is a deployed service, the only address allowed is an account service on this computer
//!   (`http://127.0.0.1` or `http://localhost`). Any other address is refused here, before a request.
//! - Only the sign-in itself is sent: the app's name, the device code, the token. Never a file or a project.
//! - The token is kept in memory for now, so closing the app signs it out on this computer.

use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

use gpui::{App, FontWeight, div, prelude::*, px, relative};
use quarter_account::signin::{Account, MemoryStore, check_base_url, http::HttpTransport};

use crate::settings::Extra;
use crate::{Kind, button, c, icon};

/// Where the account service runs when it runs on this computer (`wrangler dev --local --env dev --port 8787`).
pub const LOCAL: &str = "http://127.0.0.1:8787";

/// Which app this is, as the account service knows it ("kernel"). Set by [`enable`].
static APP: OnceLock<&'static str> = OnceLock::new();
static STORE: OnceLock<MemoryStore> = OnceLock::new();
static NOW: Mutex<State> = Mutex::new(State::Out);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Out,
    Asking,
    /// Waiting for the person to approve in the browser.
    Code { user_code: String, link: String },
    In { email: String },
    Failed(String),
}

/// Turns on Sign in for this app. Call once, at start. Makes no request.
pub fn enable(app: &'static str) {
    let _ = APP.set(app);
}

/// The address to use: `QUARTER_ACCOUNT_URL` if set, else [`LOCAL`]. Refused unless it is on this computer.
pub fn address() -> Result<String, String> {
    let wanted = std::env::var("QUARTER_ACCOUNT_URL").unwrap_or_else(|_| LOCAL.to_string());
    only_this_computer(&wanted)
}

/// Accepts only `http://127.0.0.1[:port]` and `http://localhost[:port]`.
pub fn only_this_computer(url: &str) -> Result<String, String> {
    let base = check_base_url(url).map_err(|e| e.to_string())?;
    let rest = base.strip_prefix("http://").ok_or_else(|| refused(url))?;
    let host = rest.split(':').next().unwrap_or_default();
    if host == "127.0.0.1" || host == "localhost" { Ok(base) } else { Err(refused(url)) }
}

fn refused(url: &str) -> String {
    format!("Only an account service on this computer is allowed for now, not {}.", url.chars().take(80).collect::<String>())
}

/// What the page shows. Reads memory only.
pub fn state() -> State {
    NOW.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

fn set(s: State) {
    *NOW.lock().unwrap_or_else(PoisonError::into_inner) = s;
}

fn account() -> Result<Account<HttpTransport, &'static MemoryStore>, String> {
    let app = APP.get().copied().ok_or("Sign in is not turned on in this app.")?;
    Account::new(&address()?, app, HttpTransport::new(), STORE.get_or_init(MemoryStore::default)).map_err(|e| e.to_string())
}

/// The whole sign-in, on a background thread: ask for a code, show it, open the browser, wait, ask who it is.
/// Runs only when the person pressed Sign in.
fn sign_in(cx: &mut App) {
    if matches!(state(), State::Asking | State::Code { .. }) {
        return;
    }
    set(State::Asking);
    cx.refresh_windows();
    cx.spawn(async move |cx| {
        let started = cx.background_spawn(async move { account().and_then(|a| a.start().map_err(|e| e.to_string())) }).await;
        let mut code = match started {
            Ok(code) => code,
            Err(e) => {
                set(State::Failed(e));
                let _ = cx.update(|cx| cx.refresh_windows());
                return;
            }
        };
        let link = code.verification_uri_complete.clone().unwrap_or_else(|| code.verification_uri.clone());
        set(State::Code { user_code: code.user_code.clone(), link: link.clone() });
        let _ = cx.update(|cx| {
            // The link comes from the service on this computer; open it only if it points there too.
            if only_this_computer(link.split("/device").next().unwrap_or_default()).is_ok() {
                cx.open_url(&link);
            }
            cx.refresh_windows();
        });
        let done = cx
            .background_spawn(async move {
                let a = account()?;
                a.wait(&mut code, &mut |d: Duration| std::thread::sleep(d)).map_err(|e| e.to_string())?;
                a.me().map_err(|e| e.to_string())?.ok_or_else(|| "Signed in, but the service did not say who you are.".to_string())
            })
            .await;
        set(match done {
            Ok(email) => State::In { email },
            Err(e) => State::Failed(e),
        });
        let _ = cx.update(|cx| cx.refresh_windows());
    })
    .detach();
}

fn sign_out(cx: &mut App) {
    cx.spawn(async move |cx| {
        let r = cx.background_spawn(async move { account().and_then(|a| a.sign_out().map_err(|e| e.to_string())) }).await;
        // Signed out on this computer either way; the token is gone from memory.
        set(match r {
            Ok(()) => State::Out,
            Err(e) => State::Failed(format!("Signed out on this computer. The service did not hear it: {e}")),
        });
        let _ = cx.update(|cx| cx.refresh_windows());
    })
    .detach();
}

/// The part of the page About, when this app turned Sign in on.
pub fn extra() -> Option<Extra> {
    APP.get()?;
    let draw = std::rc::Rc::new(|t: &quarter_shell::theme::Theme, _: &mut gpui::Window, _: &mut App| {
        let now = state();
        let (head, good) = match &now {
            State::Out | State::Failed(_) => ("Not signed in".to_string(), false),
            State::Asking => ("Asking the account service…".to_string(), false),
            State::Code { user_code, .. } => (format!("Approve in your browser. The code is {user_code}"), false),
            State::In { email } => (format!("Signed in as {email}"), true),
        };
        let words = "Works without an account. Connects only if you sign in, and for now only to an account service on this computer. Only the sign-in is sent, never your files.";
        div().flex().flex_col().gap_2().px_4().py_3()
            .child(div().flex().items_center().gap_2().child(icon(if good { "circle-check" } else { "info" }, 15., c(if good { t.added_edge } else { t.ink_3 }))).child(div().font_weight(FontWeight::MEDIUM).child(head)))
            .child(div().text_size(px(12.)).line_height(relative(1.45)).text_color(c(t.ink_3)).child(words))
            .children(match &now { State::Failed(e) => Some(div().text_size(px(crate::scale::LABEL)).text_color(c(t.removed_ink)).child(e.clone())), _ => None })
            .children(match &now { State::Code { link, .. } => Some(div().text_size(px(12.)).text_color(c(t.ink_3)).child(format!("If no browser opened: {link}"))), _ => None })
            .child(div().flex().gap_2().child(match now {
                State::In { .. } => button(t, "account-out", "Sign out", None, Kind::Quiet, |_, _, cx| sign_out(cx)).into_any_element(),
                State::Asking | State::Code { .. } => div().into_any_element(),
                State::Out | State::Failed(_) => button(t, "account-in", "Sign in", None, Kind::Quiet, |_, _, cx| sign_in(cx)).into_any_element(),
            }))
            .into_any_element()
    });
    Some(Extra { page: "about", title: "Account", about: "account sign in sign out team cloud", draw })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_account_service_on_this_computer_is_allowed() {
        assert_eq!(only_this_computer("http://127.0.0.1:8787").unwrap(), "http://127.0.0.1:8787");
        assert_eq!(only_this_computer("http://localhost:8787/").unwrap(), "http://localhost:8787");
        for other in [
            "https://account.quarter.example",
            "http://192.168.1.5:8787",
            "https://127.0.0.1:8787",
            "http://localhost.evil.example",
            "http://127.0.0.1.evil.example",
            "http://user@127.0.0.1",
            "http://127.0.0.1:8787/api",
            "ftp://localhost",
        ] {
            assert!(only_this_computer(other).is_err(), "{other} was allowed");
        }
    }

    #[test]
    fn nothing_is_asked_before_sign_in_is_pressed() {
        // The page and the address are read without a request: the state starts signed out, in memory.
        assert_eq!(state(), State::Out);
        assert!(address().is_ok() || std::env::var("QUARTER_ACCOUNT_URL").is_ok());
        assert_eq!(state(), State::Out);
    }
}
