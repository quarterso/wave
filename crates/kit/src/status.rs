//! The status bar at the bottom of every window: calm, one line, on the window's own background. At its left the
//! version and the short commit of this build, both from the build itself. Then what the app has to say.

use gpui::{AnyElement, Div, SharedString, div, prelude::*, px};
use quarter_shell::theme::Theme;

use crate::look::c;
use crate::scale;

/// The version of the suite, from the workspace's Cargo.toml as it was built.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The short commit the build was made from, from build.rs: QUARTER_COMMIT or Git, else "unknown".
pub const COMMIT: &str = env!("QUARTER_COMMIT");

static APP: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

/// An app says its own version, from its own Cargo.toml, once when it starts: `env!("CARGO_PKG_VERSION")`.
pub fn set_app_version(version: &'static str) {
    let _ = APP.set(version);
}

/// "0.1.1 (59ef129)": what the bottom left says. The version is the app's own, and the suite's where an app did not say.
pub fn build_label() -> String {
    format!("{} ({COMMIT})", APP.get().copied().unwrap_or(VERSION))
}

/// The bar: the build at the left, small and grey, then `items`, a space, then `right`.
pub fn status_bar(t: &Theme, items: impl IntoIterator<Item = AnyElement>, right: impl IntoIterator<Item = AnyElement>) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(scale::S4))
        .h(px(scale::STATUS))
        .px(px(scale::S2))
        .bg(c(t.app_bg))
        .text_size(px(scale::LABEL))
        .text_color(c(t.ink_3))
        .child(div().id("status-build").flex_none().child(SharedString::from(build_label())))
        .children(items)
        .child(div().flex_1())
        .children(right)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The version is the one the workspace says, so nobody can type another one into a screen.
    #[test]
    fn the_version_comes_from_the_build() {
        let manifest = include_str!("../../../Cargo.toml");
        let wanted = manifest.lines().skip_while(|l| l.trim() != "[workspace.package]").find_map(|l| l.trim().strip_prefix("version = ")).map(|v| v.trim_matches('"'));
        assert_eq!(Some(VERSION), wanted);
    }


    /// The commit is the one the build was given, or the one Git had. Never empty, never typed in the source.
    #[test]
    fn the_commit_comes_from_the_build() {
        assert!(!COMMIT.is_empty());
        assert!(COMMIT.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'), "{COMMIT}");
        // As build.rs keeps it: letters, digits and dashes, at most 20.
        if let Ok(given) = std::env::var("QUARTER_COMMIT") {
            let kept: String = given.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(20).collect();
            if !kept.is_empty() {
                assert_eq!(COMMIT, kept, "the commit the build was given");
            }
        }
        assert!(build_label().contains(COMMIT));
    }

    /// What an app says is what the label says.
    #[test]
    fn the_label_is_the_apps_version() {
        set_app_version("0.1.1");
        assert_eq!(build_label(), format!("0.1.1 ({COMMIT})"));
    }
}
