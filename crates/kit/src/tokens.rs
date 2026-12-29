//! The look as numbers, from one file: `crates/kit/tokens.json`. Colours for light and dark, type sizes, radii, spacing,
//! the soft shadow of a floating pill, and how long and on which curve things move. The kit reads it once; `tokens.css`
//! is made from it for the website, and a test holds the two together.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::Duration;

use quarter_shell::theme::{Mode, Theme};
use serde_json::Value;

/// The file, built into every app.
pub const SOURCE: &str = include_str!("../tokens.json");

#[derive(Debug, Clone, PartialEq)]
pub struct Tokens {
    light: HashMap<String, String>,
    dark: HashMap<String, String>,
    /// note, label, body, title, head, display
    pub type_sizes: [f32; 6],
    pub radius_card: f32,
    pub radius_pill: f32,
    pub radius_tile: f32,
    pub radius_control: f32,
    pub radius_dialog: f32,
    /// --q-space-1 to --q-space-6
    pub space: [f32; 6],
    pub shadow_y: f32,
    pub shadow_blur: f32,
    pub fast: Duration,
    pub base: Duration,
    pub slow: Duration,
    /// A cubic Bézier, as CSS has it: x1, y1, x2, y2.
    pub ease: [f32; 4],
    /// How small a button gets while it is pressed.
    pub press: f32,
    pub rail: f32,
    pub rail_item: f32,
    pub tile: f32,
    pub pill: f32,
    pub side: f32,
    pub dialog_w: f32,
    pub dialog_h: f32,
}

/// The names every mode must have.
pub const COLOURS: [&str; 32] = [
    "bg", "canvas", "icon", "focus", "surface", "surface_sunken", "surface_hover", "surface_selected", "surface_overlay", "field", "fill", "fill_hover", "pill", "ink", "ink_2", "ink_3", "line", "line_strong", "field_edge", "accent", "accent_hover", "accent_press",
    "accent_soft", "accent_ink", "brand_from", "brand_mid", "brand_to", "primary", "primary_hover", "primary_press", "scrim", "shadow",
];

fn hex_ok(v: &str) -> bool {
    v.starts_with('#') && matches!(v.len(), 7 | 9) && v[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// Reads a token file. Every colour must be there in both modes, as #rrggbb or #rrggbbaa.
pub fn parse(src: &str) -> Result<Tokens, String> {
    let v: Value = serde_json::from_str(src).map_err(|e| format!("tokens.json: {e}"))?;
    let colours = |mode: &str| -> Result<HashMap<String, String>, String> {
        let m = v.get(mode).and_then(Value::as_object).ok_or(format!("tokens.json has no {mode}"))?;
        let mut out = HashMap::new();
        for name in COLOURS {
            let hex = m.get(name).and_then(Value::as_str).ok_or(format!("tokens.json: {mode}.{name} is missing"))?;
            if !hex_ok(hex) {
                return Err(format!("tokens.json: {mode}.{name} is not a colour: {hex}"));
            }
            out.insert(name.to_string(), hex.to_lowercase());
        }
        Ok(out)
    };
    let num = |path: &[&str]| -> Result<f32, String> {
        let mut at = &v;
        for p in path {
            at = at.get(p).ok_or(format!("tokens.json: {} is missing", path.join(".")))?;
        }
        at.as_f64().map(|n| n as f32).ok_or(format!("tokens.json: {} is not a number", path.join(".")))
    };
    let list = |key: &str| -> Result<Vec<f32>, String> {
        v.get(key).and_then(Value::as_array).ok_or(format!("tokens.json: {key} is missing"))?.iter().map(|x| x.as_f64().map(|n| n as f32).ok_or(format!("tokens.json: {key} holds something that is not a number"))).collect()
    };
    let ms = |k: &str| num(&["motion", k]).map(|n| Duration::from_millis(n as u64));
    let space: [f32; 6] = list("space")?.try_into().map_err(|_| "tokens.json: space has six steps".to_string())?;
    let ease: [f32; 4] = v.get("motion").and_then(|m| m.get("ease")).and_then(Value::as_array).ok_or("tokens.json: motion.ease is missing")?.iter().filter_map(Value::as_f64).map(|n| n as f32).collect::<Vec<_>>().try_into().map_err(|_| "tokens.json: motion.ease has four numbers".to_string())?;
    let t = |k: &str| num(&["type", k]);
    Ok(Tokens {
        light: colours("light")?,
        dark: colours("dark")?,
        type_sizes: [t("note")?, t("label")?, t("body")?, t("title")?, t("head")?, t("display")?],
        radius_card: num(&["radius", "card"])?,
        radius_pill: num(&["radius", "pill"])?,
        radius_tile: num(&["radius", "tile"])?,
        radius_control: num(&["radius", "control"])?,
        radius_dialog: num(&["radius", "dialog"])?,
        space,
        shadow_y: num(&["shadow_float", "y"])?,
        shadow_blur: num(&["shadow_float", "blur"])?,
        fast: ms("fast")?,
        base: ms("base")?,
        slow: ms("slow")?,
        ease,
        press: num(&["motion", "press"])?,
        rail: num(&["size", "rail"])?,
        rail_item: num(&["size", "rail_item"])?,
        tile: num(&["size", "tile"])?,
        pill: num(&["size", "pill"])?,
        side: num(&["size", "side"])?,
        dialog_w: num(&["size", "dialog_w"])?,
        dialog_h: num(&["size", "dialog_h"])?,
    })
}

/// The tokens of this build. The file is built in, and a test reads it, so it cannot be wrong here.
pub fn tokens() -> &'static Tokens {
    static T: OnceLock<Tokens> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).unwrap_or_else(|e| panic!("{e}")))
}

impl Tokens {
    /// One colour of a mode, as "#rrggbb" or "#rrggbbaa".
    pub fn colour(&'static self, mode: Mode, name: &str) -> &'static str {
        let m = if mode == Mode::Dark { &self.dark } else { &self.light };
        m.get(name).map(String::as_str).unwrap_or("#ff00ff")
    }
}

/// A colour of the tokens for the theme's mode: `fill`, `pill`, `shadow`, `scrim`.
pub fn colour(t: &Theme, name: &str) -> &'static str {
    tokens().colour(t.mode, name)
}

/// The theme of a mode, with every surface, ink and line from the tokens.
pub fn theme(mode: Mode) -> Theme {
    let k = tokens();
    let g = |n: &str| k.colour(mode, n);
    let mut t = Theme::new(mode, None);
    t.app_bg = g("bg");
    t.bg = g("bg");
    t.surface = g("surface");
    t.surface_sunken = g("surface_sunken");
    t.surface_hover = g("surface_hover");
    t.surface_selected = g("surface_selected");
    t.surface_overlay = g("surface_overlay");
    t.field = g("field");
    t.focus = g("focus");
    t.ink = g("ink");
    t.ink_2 = g("ink_2");
    t.ink_3 = g("ink_3");
    t.line = g("line");
    t.line_strong = g("line_strong");
    t.field_edge = g("field_edge");
    t.action = g("accent");
    t.action_hover = g("accent_hover");
    t.action_press = g("accent_press");
    t.action_soft = g("accent_soft");
    t.action_soft_ink = g("accent_ink");
    t.link = g("accent_ink");
    t.accent = g("accent");
    t.accent_hover = g("accent_hover");
    t.accent_soft = g("accent_soft");
    t.accent_ink = g("accent_ink");
    t
}

/// The point of a CSS cubic Bézier at time `x`, from 0 to 1.
pub fn bezier(p: [f32; 4], x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    let [x1, y1, x2, y2] = p;
    let at = |a: f32, b: f32, s: f32| 3. * a * s * (1. - s).powi(2) + 3. * b * s * s * (1. - s) + s.powi(3);
    // x(s) grows with s, so halving finds it.
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.;
        if at(x1, x2, mid) < x { lo = mid } else { hi = mid }
    }
    at(y1, y2, (lo + hi) / 2.)
}

/// The curve every motion of the kit uses.
pub fn ease(x: f32) -> f32 {
    bezier(tokens().ease, x)
}

/// "#00000012" as CSS: "rgba(0, 0, 0, 0.07)". Six digits stay as they are.
fn css_colour(hex: &str) -> String {
    if hex.len() == 9 {
        let b = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0);
        let a = (f32::from(b(7)) / 255. * 100.).round() / 100.;
        format!("rgba({}, {}, {}, {a})", b(1), b(3), b(5))
    } else {
        hex.to_string()
    }
}

/// tokens.css, for the website: the same names in both modes, light at `:root`, dark under `[data-theme="dark"]`.
pub fn css() -> String {
    let k = tokens();
    let mut out = String::from("/* Made from crates/kit/tokens.json by quarter-kit (tokens::css). Do not edit by hand. */\n");
    for (head, mode) in [(":root,\n[data-theme=\"light\"]", Mode::Light), ("[data-theme=\"dark\"]", Mode::Dark)] {
        let g = |n: &str| css_colour(k.colour(mode, n));
        out += &format!("{head} {{\n");
        for (name, v) in [
            ("--q-bg", g("bg")),
            ("--q-surface", g("surface")),
            ("--q-fill", g("fill")),
            ("--q-pill", g("pill")),
            ("--q-text", g("ink")),
            ("--q-text-muted", g("ink_2")),
            ("--q-text-subtle", g("ink_3")),
            ("--q-line", g("line")),
            ("--q-accent", g("accent")),
            ("--q-accent-soft", g("accent_soft")),
            ("--q-shadow-float", format!("0 {}px {}px {}", k.shadow_y, k.shadow_blur, g("shadow"))),
        ] {
            out += &format!("  {name}: {v};\n");
        }
        if mode == Mode::Light {
            out += &format!("  --q-radius-card: {}px;\n  --q-radius-pill: {}px;\n  --q-radius-tile: {}px;\n", k.radius_card, k.radius_pill, k.radius_tile);
            for (i, s) in k.space.iter().enumerate() {
                out += &format!("  --q-space-{}: {s}px;\n", i + 1);
            }
            let [a, b, c, d] = k.ease;
            out += &format!("  --q-motion-fast: {}ms;\n  --q-motion-base: {}ms;\n  --q-ease: cubic-bezier({a}, {b}, {c}, {d});\n", k.fast.as_millis(), k.base.as_millis());
        }
        // Lower left to upper right. For marks only; never for a fill or for text.
        out += &format!("  --q-gradient: linear-gradient(45deg, {}, {}, {});\n", g("brand_from"), g("brand_mid"), g("brand_to"));
        out += "}\n";
    }
    out += "@media (prefers-reduced-motion: reduce) {\n  :root {\n    --q-motion-fast: 0ms;\n    --q-motion-base: 0ms;\n  }\n}\n";
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tokens_load_and_have_every_colour_in_both_modes() {
        let k = parse(SOURCE).expect("tokens.json reads");
        for name in COLOURS {
            assert!(hex_ok(k.light[name].as_str()) && hex_ok(k.dark[name].as_str()), "{name}");
        }
        assert_eq!(tokens().colour(Mode::Light, "bg"), "#fafafa");
        assert_eq!(tokens().colour(Mode::Light, "fill"), "#efefef");
        assert_eq!(tokens().colour(Mode::Light, "accent"), "#2b7ff5");
        assert!((16. ..=20.).contains(&k.radius_card), "cards are rounded 16 to 20");
        assert_eq!(k.tile, 40.);
        assert_eq!(k.radius_tile, 10.);
        assert!(k.space.windows(2).all(|w| w[0] < w[1]));
    }

    /// White words stand on the primary fill, and blue words are a plain colour: both reach 4.5 to 1.
    #[test]
    fn words_on_the_primary_fill_and_blue_words_can_be_read() {
        let lum = |hex: &str| {
            let of = |i: usize| {
                let v = f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap()) / 255.;
                if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * of(1) + 0.7152 * of(3) + 0.0722 * of(5)
        };
        let ratio = |a: &str, b: &str| (lum(a).max(lum(b)) + 0.05) / (lum(a).min(lum(b)) + 0.05);
        for mode in [Mode::Light, Mode::Dark] {
            let t = theme(mode);
            for fill in ["primary", "primary_hover", "primary_press"] {
                let r = ratio(t.ink_on_brand, tokens().colour(mode, fill));
                assert!(r >= 4.5, "{fill}, {mode:?}: {r:.2}");
            }
            for on in [t.bg, t.surface] {
                assert!(ratio(t.link, on) >= 4.5, "link on {on}, {mode:?}");
            }
            // The ring of the keyboard is no text: 3 to 1, on every ground a control stands on.
            for on in [t.bg, t.surface, tokens().colour(mode, "fill")] {
                assert!(ratio(crate::look::ring(&t), on) >= 3., "the focus ring on {on}, {mode:?}");
            }
        }
    }

    #[test]
    fn a_broken_file_says_what_is_wrong() {
        assert!(parse("{").unwrap_err().contains("tokens.json"));
        let no_fill = SOURCE.replacen("\"fill\": \"#efefef\",", "", 1);
        assert!(parse(&no_fill).unwrap_err().contains("light.fill"));
        let odd = SOURCE.replacen("#fafafa", "#fafafz", 1);
        assert!(parse(&odd).unwrap_err().contains("not a colour"));
    }

    /// The shell's own defaults are the tokens, so a window that asks the shell looks the same as one that asks the kit.
    #[test]
    fn the_shell_theme_is_the_tokens() {
        for mode in [Mode::Light, Mode::Dark] {
            assert_eq!(theme(mode), Theme::new(mode, None), "{mode:?}");
        }
    }

    #[test]
    fn the_curve_starts_and_ends_in_place_and_moves_one_way() {
        assert!(ease(0.).abs() < 1e-3 && (ease(1.) - 1.).abs() < 1e-3);
        let pts: Vec<f32> = (0..=50).map(|i| ease(i as f32 / 50.)).collect();
        assert!(pts.windows(2).all(|w| w[1] >= w[0] - 1e-4));
        assert!(ease(0.5) > 0.5, "it is quick at first and settles");
    }


    /// One palette and one shell for the six apps and the Hub: an app's window code names its colours
    /// from the theme, the tokens or `palette`, and never writes one of its own; Settings is never put in the title bar
    /// (`bar_buttons`), it is at the foot of the kit's rail; and the rail is the kit's, not one of the app's own size.
    #[test]
    fn every_app_takes_its_colours_and_its_shell_from_the_kit() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut found = vec![];
        for app in ["voltage", "statics", "pilot", "entropy", "kernel", "wavefront", "hub"] {
            let Ok(all) = std::fs::read_dir(root.join(format!("apps/{app}-ui/src"))) else { continue };
            for f in all.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "rs")) {
                let src = std::fs::read_to_string(&f).unwrap_or_default();
                let src = src.split("#[cfg(test)]").next().unwrap_or_default();
                for (n, line) in src.lines().enumerate() {
                    let code = line.split("//").next().unwrap_or_default();
                    let hex = code.split("\"#").skip(1).any(|r| {
                        let h: String = r.chars().take_while(char::is_ascii_hexdigit).collect();
                        matches!(h.len(), 3 | 6 | 8) && r[h.len()..].starts_with('"')
                    });
                    let made = ["rgb(0x", "rgba(0x", "hsla(", "gpui::white()", "gpui::black()", "gpui::red()", "gpui::blue()", "[u32; 16] = ["].iter().any(|x| code.contains(x));
                    if hex || made {
                        found.push(format!("{}:{} a colour of the app's own", f.display(), n + 1));
                    }
                    if code.contains("bar_buttons(") {
                        found.push(format!("{}:{} Settings in the title bar", f.display(), n + 1));
                    }
                    if code.contains("tokens().rail") {
                        found.push(format!("{}:{} a rail of the app's own size", f.display(), n + 1));
                    }
                }
            }
        }
        assert!(found.is_empty(), "{}", found.join("\n"));
    }

    /// tokens.css is made from tokens.json. To make it again: QUARTER_WRITE_TOKENS=1 cargo test -p quarter-kit tokens
    #[test]
    fn tokens_css_is_made_from_tokens_json() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tokens.css");
        if std::env::var_os("QUARTER_WRITE_TOKENS").is_some() {
            std::fs::write(path, css()).unwrap();
        }
        let css = css();
        for name in ["--q-bg", "--q-surface", "--q-fill", "--q-text", "--q-text-muted", "--q-accent", "--q-radius-card", "--q-radius-pill", "--q-radius-tile", "--q-shadow-float", "--q-space-1", "--q-space-6", "--q-motion-fast", "--q-motion-base", "--q-ease"] {
            assert!(css.contains(&format!("{name}:")), "{name}");
        }
        assert_eq!(std::fs::read_to_string(path).unwrap_or_default(), css, "tokens.css is old: QUARTER_WRITE_TOKENS=1 cargo test -p quarter-kit tokens");
    }
}
