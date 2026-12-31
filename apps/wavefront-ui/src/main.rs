//! Wave by Quarter: the window. Design a lens, check a measured file against its spec, or type a calc line. A result says
//! PASS, FAIL or Not checked, the same words as the command line.
//!
//! `wavefront-app LENS.zmx` opens a lens on the Lens page. `wavefront-app SPEC.csv MEASURED.csv [LAYOUT.txt]` opens the files on the Check page. The engine and the command line live in
//! `apps/wavefront`; this window calls them and adds no judgement of its own.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod behind;
mod design;
mod jobs;
mod state;
mod view;

use std::path::PathBuf;

use gpui::{App, WindowOptions, prelude::*, px, size};
use quarter_settings::Page;
use quarter_shell::theme::AppId;
use state::Wavefront;

pub const PAGES: &[Page] = &[Page { id: "about", title: "About", icon: "info", sections: &[] }];

/// The mark of the app: the glyph of the approved icon, drawn in one colour like the marks in the kit.
const MARK: quarter_kit::assets::Files = &[("icons/wavefront.svg", include_bytes!("../assets/wavefront.svg"))];

fn main() {
    quarter_kit::timing::start();
    // `wavefront-app --cli ...` is the command line of Wave: the page Jobs asks the program itself. No window opens.
    if std::env::args_os().nth(1).is_some_and(|a| a == "--cli") {
        quarter_launch::use_parent_console();
        let args: Vec<String> = std::env::args().skip(2).collect();
        // The page asks for the names of the files that a job opened too.
        let out = if args.first().is_some_and(|a| a == wavefront::opened::SAY) { wavefront::opened::run_and_say(&args[1..]) } else { wavefront::run(&args) };
        print!("{}", out.stdout);
        eprint!("{}", out.stderr);
        std::process::exit(out.code.into());
    }
    env_logger::init();
    if let Some(d) = quarter_kit::settings::quarter_dir() {
        quarter_kit::crash::watch(d.join("Wavefront"), "Wave", env!("CARGO_PKG_VERSION"));
    }
    let files: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).filter_map(|f| std::path::absolute(f).ok()).collect();
    gpui_platform::application().with_assets(quarter_kit::Assets(MARK)).run(move |cx: &mut App| {
        if let Err(e) = quarter_kit::load_fonts(cx) {
            eprintln!("wave: the fonts did not load: {e}");
        }
        // The settings folder keeps the old name "Wavefront", so what a person saved is still found. The Start menu entry
        // has the new one: it is set first, and the first name set wins.
        quarter_kit::start_menu::set_app("Wave");
        quarter_kit::settings::init("Wavefront", PAGES, cx);
        quarter_kit::status::set_app_version(env!("CARGO_PKG_VERSION"));
        // Quarter Hub and the other apps find this one by its card.
        cx.background_spawn(async {
            if let (Some(dir), Ok(me)) = (quarter_link::cards_dir(), std::env::current_exe()) {
                let _ = quarter_link::announce(&dir, AppId::Wave, env!("CARGO_PKG_VERSION"), &me);
            }
        })
        .detach();
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = quarter_kit::place::window_bounds("Wavefront", size(px(1200.), px(780.)), cx);
        cx.open_window(
            WindowOptions { window_bounds: Some(bounds), window_min_size: Some(size(px(820.), px(560.))), ..quarter_kit::window_options("Wave", "quarter.wavefront") },
            move |window, cx| {
                cx.new(|cx| {
                    quarter_kit::place::remember("Wavefront", window, cx);
                    Wavefront::new(files, window, cx)
                })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
