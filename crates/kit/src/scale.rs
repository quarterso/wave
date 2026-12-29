//! One type scale and one spacing scale for every app, so that a window reads as one thing. A size that is not here is
//! not used: no half sizes, no sizes picked by eye for one screen.

/// Text sizes, smallest first: notes, labels and status, body, panel titles, page titles.
pub const TYPE: [f32; 6] = [NOTE, LABEL, BODY, TITLE, HEAD, DISPLAY];
pub const NOTE: f32 = 11.;
pub const LABEL: f32 = 12.;
pub const BODY: f32 = 13.;
pub const TITLE: f32 = 15.;
pub const HEAD: f32 = 18.;
/// The title of a page, once on it.
pub const DISPLAY: f32 = 24.;

/// Spacing steps, for padding and gaps.
pub const SPACE: [f32; 5] = [S1, S2, S3, S4, S5];
pub const S1: f32 = 4.;
pub const S2: f32 = 8.;
pub const S3: f32 = 12.;
pub const S4: f32 = 16.;
pub const S5: f32 = 24.;

/// A row of a list or a tree.
pub const ROW: f32 = 24.;
/// A row of a table.
pub const TABLE_ROW: f32 = 24.;
/// A row of a form, and a field or a button in it.
pub const FORM_ROW: f32 = 28.;
/// The head of a docked panel, and the row of editor tabs.
pub const TAB: f32 = 30.;
/// The status bar at the bottom of the window.
pub const STATUS: f32 = 24.;
/// The strips of tool buttons at the left and the right.
pub const STRIP: f32 = 44.;
/// The width of a line, for the few drawings that need one. Regions never have one between them.
pub const LINE: f32 = 1.;
/// The room between two regions, of the window's soft grey: spacing separates, not a line.
pub const GAP: f32 = 8.;

/// Whether a text size is one of the scale.
pub fn on_type_scale(size: f32) -> bool {
    TYPE.contains(&size)
}

/// Every `text_size(px(N))` in a piece of source whose N is a plain number off the scale, as "N at line L". A size
/// that is a name, such as `scale::LABEL`, is on the scale by being that name.
pub fn off_scale(src: &str) -> Vec<String> {
    let mut out = vec![];
    for (n, line) in src.lines().enumerate() {
        for part in line.split("text_size(px(").skip(1) {
            let num: String = part.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
            match num.trim_end_matches('.').parse::<f32>() {
                Ok(v) if !on_type_scale(v) => out.push(format!("{num} at line {}", n + 1)),
                _ => {}
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scales_grow_and_keep_to_whole_steps() {
        assert!(TYPE.windows(2).all(|w| w[0] < w[1]), "the type scale grows");
        assert!(TYPE.iter().all(|s| s.fract() == 0.), "no half sizes");
        assert!(SPACE.windows(2).all(|w| w[0] < w[1]));
        assert!(SPACE.iter().all(|s| s % 4. == 0.), "spacing comes in steps of 4");
        assert!([ROW, TABLE_ROW, FORM_ROW, STATUS].iter().all(|s| s % 4. == 0.));
    }

    #[test]
    fn a_size_off_the_scale_is_found_and_a_name_is_not() {
        let src = "a.text_size(px(12.))\nb.text_size(px(12.5)).text_size(px(17.))\nc.text_size(px(scale::LABEL))";
        assert_eq!(off_scale(src), vec!["12.5 at line 2".to_string(), "17. at line 2".to_string()]);
    }

    /// Every file of the kit keeps to the type scale: a label is one size in Settings, in a report and in the 3D view.
    #[test]
    fn no_file_of_the_kit_has_a_text_size_of_its_own() {
        let mut found = vec![];
        for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "rs")) {
            let src = std::fs::read_to_string(&f).unwrap();
            // The tests of this file have sizes off the scale on purpose.
            let src = if f.ends_with("scale.rs") { src.split("#[cfg(test)]").next().unwrap_or_default() } else { src.as_str() };
            found.extend(off_scale(src).into_iter().map(|s| format!("{}: {s}", f.display())));
        }
        assert!(found.is_empty(), "{}", found.join("\n"));
    }

    /// The kit's own layout parts keep to the scale they hand out.
    #[test]
    fn the_layout_parts_of_the_kit_use_the_scale() {
        for (name, src) in [("dock.rs", include_str!("dock.rs")), ("status.rs", include_str!("status.rs")), ("tabs.rs", include_str!("tabs.rs")), ("everywhere.rs", include_str!("everywhere.rs"))] {
            assert_eq!(off_scale(src), Vec::<String>::new(), "{name}");
            assert!(src.contains("scale::"), "{name} takes its sizes from the scale");
        }
    }
}
