//! `wave zmx` with tilts and decentres, through the real program. Expected values are worked by hand in the comments, or are those of
//! the same lens without its flat mirrors.

mod common;
use common::{wavefront, Dir, Run};

const TOP: &str = "MODE SEQ\nUNIT MM\nENPD 10\nFTYP 0 0 1 1\nXFLN 0\nYFLN 0\nWAVM 1 0.55 1\nPWAV 1\nSURF 0\n  TYPE STANDARD\n  DISZ INFINITY\n";

/// The words of a line from its colon up to `end`.
fn part<'a>(r: &'a Run, what: &str, end: &str) -> &'a str {
    let l = r.line(what);
    let l = l.split_once(": ").map_or(l, |x| x.1);
    l.split_once(end).map_or(l, |x| x.0)
}

/// Two flat mirrors move the image and change nothing else. The lens is 9 mm long; 30 mm on, 40 mm up and 23.2 mm on make 102.2 mm
/// from surface 1, and the image stands at y = 40, z = 9 + 30 + 23.2 = 62.2 mm.
#[test]
fn a_periscope_behind_a_lens_changes_only_where_the_image_stands() {
    let d = Dir::new("periscope");
    let plain = wavefront(&["zmx", &d.file("doublet.zmx", include_str!("../example/doublet.zmx"))]);
    let svg = d.0.join("picture.svg").to_string_lossy().into_owned();
    let lens = d.file("periscope.zmx", include_str!("../example/periscope.zmx"));
    let r = wavefront(&["zmx", &lens, "--to", &svg]);
    assert_eq!((plain.code, r.code), (0, 0), "{}{}", r.out, r.err);
    assert!(r.line("Place image").contains("x 0.000, y 40.000, z 62.200 mm"), "{}", r.out);
    assert!(r.line("First order image distance").contains("23.200 mm") && r.line("First order image distance").contains("102.200 mm from surface 1"), "{}", r.out);
    assert!(r.line("First order axis ray").contains("x 0.000 mm, y 0.000 mm"), "{}", r.out);
    assert_eq!(part(&plain, "First order focal length", " at "), part(&r, "First order focal length", " at "));
    for field in ["field 0 deg", "field 2 deg", "field 3 deg"] {
        assert_eq!(part(&plain, &format!("Spot {field}"), ", centroid"), part(&r, &format!("Spot {field}"), ", centroid"));
        assert_eq!(part(&plain, &format!("Encircled {field}"), "zzz"), part(&r, &format!("Encircled {field}"), "zzz"));
        assert_eq!(part(&plain, &format!("Wavefront {field}"), "zzz"), part(&r, &format!("Wavefront {field}"), "zzz"));
    }
    // What has no meaning here is not shown, and that is said.
    assert!(!r.out.contains("Seidel sum:") && r.out.contains("Not worked out for such a lens: Seidel sums"), "{}", r.out);
    let picture = std::fs::read_to_string(&svg).unwrap();
    assert!(picture.contains("Spot diagrams") && picture.contains("Diffraction MTF") && picture.contains("y up, z to the right") && !picture.contains("x up"));
    assert!(!picture.contains("NaN") && !picture.contains("inf") && picture.ends_with("</svg>\n"));
}

/// The plate of 10 mm, n = 1.5, at 30 deg moves the light by 5 (1 - 0.8660254 / 1.4142136) = 1.938 mm. Its back stands at y = -5 mm and
/// so does the origin of the image, which sees the light at 5 - 1.938 = 3.062 mm.
#[test]
fn a_tilted_window_moves_the_light_by_the_textbook_amount() {
    let d = Dir::new("window");
    let glass = d.file("index.csv", "glass,wavelength_nm,index\nPLATE,550,1.5\n");
    let lens = d.file("window.zmx", &format!("{TOP}SURF 1\n  STOP\n  DISZ 0\nSURF 2\n  TYPE COORDBRK\n  PARM 3 30\n  DISZ 0\nSURF 3\n  GLAS PLATE 0 0\n  DISZ 10\nSURF 4\n  DISZ 0\nSURF 5\n  TYPE COORDBRK\n  PARM 3 -30\n  DISZ 20\nSURF 6\n  DISZ 0\n"));
    let r = wavefront(&["zmx", &lens, "--index", &glass]);
    let l = r.line("First order axis ray");
    assert!(l.contains("y 3.062 mm") && l.contains("0.000 deg from where it came in"), "{l}");
    assert!(r.line("First order focal length").contains("the lens has no power"), "{}", r.out);
}

/// A lens decentred by 3 mm with the stop on it: the light passes 3 mm beside the middle of the stop, which is Not checked, and the cell
/// aim stop puts it right. Tolerances, tables, distortion and optimization are refused by name.
#[test]
fn what_is_not_worked_out_for_a_decentred_lens_is_said() {
    let d = Dir::new("decentred");
    let lens = d.file("lens.zmx", &format!("{TOP}SURF 1\n  TYPE COORDBRK\n  PARM 2 3\n  DISZ 0\nSURF 2\n  STOP\n  CURV 0.02\n  GLAS N-BK7 0 0\n  DISZ 4\nSURF 3\n  CURV -0.02\n  DISZ 47\nSURF 4\n  DISZ 0\n"));
    let r = wavefront(&["zmx", &lens]);
    assert!(r.code == 5 && r.line("Not checked stop field 0 deg").contains("passes 3.000 mm from the middle"), "{}{}", r.out, r.err);
    let r = wavefront(&["zmx", &lens, "aim stop"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("Stop field 0 deg").contains("x 0.000 mm, y 3.000 mm"), "{}", r.out);
    let to = d.0.join("table.csv").to_string_lossy().into_owned();
    let r = wavefront(&["zmx", &lens, "aim stop, distortion <= 2 %, tilt 2 arcmin", "--save-lens", &to]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    for what in ["Not checked distortion field 0 deg", "Not checked tolerances", "Not checked tables"] {
        assert!(r.out.contains(what), "{what}: {}", r.out);
    }
    assert!(!std::path::Path::new(&to).exists());
    for cell in ["target focal length 60 mm within 0.1 mm, vary radius 2 30 .. 90 mm", "focus paraxial"] {
        let r = wavefront(&["zmx", &lens, cell]);
        assert!(r.code == 5 && r.out.contains("Not checked not supported") && !r.out.contains("Spot field"), "{cell}: {}{}", r.out, r.err);
    }
}

/// The second mirror folds in the plane across that of the first: the light goes up by 40 mm, then 23.2 mm to the side of -x. A tilt of
/// 90 deg about z before the image turns the image axes against the pupil: then there is no tangential or sagittal MTF.
#[test]
fn a_periscope_out_of_one_plane_is_drawn_from_two_sides() {
    let d = Dir::new("crossed");
    let text = include_str!("../example/periscope.zmx").replace("PARM 3 -45\n  PARM 4 0", "PARM 3 0\n  PARM 4 -45");
    let svg = d.0.join("picture.svg").to_string_lossy().into_owned();
    let r = wavefront(&["zmx", &d.file("crossed.zmx", &text), "--to", &svg]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("Place image").contains("x -23.200, y 40.000, z 39.000 mm"), "{}", r.out);
    let picture = std::fs::read_to_string(&svg).unwrap();
    assert!(picture.contains("y up, z to the right") && picture.contains("x up, z to the right") && picture.contains("Diffraction MTF"));
    let turned = text.replace("PARM 5 0\n  PARM 6 0\n  DISZ 23.2", "PARM 5 90\n  PARM 6 0\n  DISZ 23.2");
    assert!(turned != text);
    let svg = d.0.join("turned.svg").to_string_lossy().into_owned();
    let r = wavefront(&["zmx", &d.file("turned.zmx", &turned), "mtf 20 lp/mm >= 0.1", "--to", &svg]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked mtf 20 lp/mm field 0 deg").contains("turned against the pupil") && r.out.contains("Wavefront field 0 deg"), "{}", r.out);
    assert!(!std::fs::read_to_string(&svg).unwrap().contains("Diffraction MTF"));
}
