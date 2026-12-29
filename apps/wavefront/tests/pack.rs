//! Rows 142, 144 and 146: the design report, the design review pack and the handover to production, through the real program. The lens is made up.

mod common;
#[path = "common/drawn.rs"]
mod drawn;
use common::{wavefront, Dir, Run};
use drawn::Drawn;

/// A paraboloid mirror cannot be used by ghosts and tolerances, so this is a thin lens with a flat back.
const LENS: &str = "surface,radius_mm,thickness_mm,glass,semi_diameter_mm\n1,50,4,N-BK7,8\n2,inf,94,air,8\n";

fn files(d: &Dir) {
    d.file("lens.csv", LENS);
    d.file("index.csv", "glass,wavelength_nm,index\nN-BK7,587.6,1.5168\n");
    d.file("spec.csv", "mtf, 30 lp/mm, field 0.7, >= 0.35\neyebox width, >= 10 mm\n");
    d.file("measured.csv", "quantity,frequency,field,value,unit\nmtf,30 lp/mm,0.7,0.41,\neyebox width,,,11.5,mm\n");
    d.file("list.csv", "item,surfaces,kind,nominal,nominal_unit,tolerance,tolerance_unit\n1,1,thickness,4,mm,0.05,mm\n");
    d.file("drawing.csv", "surface,radius_mm,thickness_mm,glass,semi_diameter_mm\n1,50,4,N-BK7,8\n2,inf,94,air,8\n");
    std::fs::write(d.0.join("dot.png"), b"\x89PNG\r\n\x1a\nnot looked into").unwrap();
}

fn pack(d: &Dir, name: &str, plan: &str) -> (Run, String) {
    let to = d.0.join(format!("{name}.html"));
    let r = wavefront(&["pack", &d.file(&format!("{name}.txt"), plan), "--to", &to.to_string_lossy()]);
    (r, std::fs::read_to_string(&to).unwrap_or_default())
}

const REPORT: &str = "kind design report\ntitle Relay <lens>\ntext Purpose: Show that the lens meets its spec.\nsection Requirements: check spec.csv measured.csv\nsection Lens data: prescription lens.csv\nfigure Layout of the lens: dot.png\n";

#[test]
fn row_142_the_design_report_has_requirements_results_margins_and_open_items() {
    let d = Dir::new("j142");
    files(&d);
    let (r, page) = pack(&d, "report", REPORT);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    // The margin by hand: 0.41 - 0.35 = +0.06.
    for want in ["<h1>Relay &lt;lens&gt;</h1>", "Design report, 2", "Show that the lens meets its spec.", "Requirements, results and margins", "+0.06", "Nothing is open.", "<h2>Lens data</h2>", "Figure 1. Layout of the lens", "data:image/png;base64,iVBORw0KGgpub3Q", "<td>measured.csv</td>"] {
        assert!(page.contains(want), "{want} is not in the page:\n{page}");
    }
    // A requirement that fails, an open item, and a requirement that nobody measured are in the list of open items.
    d.file("measured.csv", "quantity,frequency,field,value,unit\nmtf,30 lp/mm,0.7,0.30,\n");
    let (r, page) = pack(&d, "worse", &format!("{REPORT}open Coating supplier: not chosen yet\n"));
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    let open = page.split("<h2>Open items</h2>").nth(1).unwrap().split("<h2>").next().unwrap();
    assert!(open.contains("-0.05") && open.contains("eyebox width") && open.contains("not chosen yet"), "{open}");
    // Without the results there is no report that is complete, and a page is never written over.
    let (r, _) = pack(&d, "bare", "kind design report\ntitle T\nsection Lens data: prescription lens.csv\n");
    assert!(r.code == 5 && r.out.contains("Not checked requirements against results"), "{}{}", r.out, r.err);
    assert_eq!(pack(&d, "report", REPORT).0.code, 2);
    for wrong in ["title T\nsection A: check spec.csv measured.csv\n", "kind design report\ntitle T\nsection A: optimize lens.csv index.csv\n", "kind design report\ntitle T\nfigure A: lens.csv\nsection A: prescription lens.csv\n", "kind design report\ntitle T\n"] {
        assert_eq!(pack(&d, "wrong", wrong).0.code, 2, "{wrong}");
    }
}

const LIGHT: &str = "wavelength 587.6 nm, beam 5 mm, field 0 deg, focus best";

fn review() -> String {
    format!("kind design review\ntitle Relay lens\nsection Lens data: prescription lens.csv\nsection Spot: rays lens.csv index.csv, {LIGHT}, spot rms <= 50 um\nsection MTF: check spec.csv measured.csv\nsection Tolerances: tolerate sensitivity lens.csv index.csv list.csv, {LIGHT}, spot rms <= 50 um\nsection Stray light: ghosts lens.csv index.csv, {LIGHT}, reflectance 0.5 %, ghost light <= 0.01 %\n")
}

#[test]
fn row_144_the_design_review_pack_collects_lens_spot_mtf_tolerance_and_stray_light() {
    let d = Dir::new("j144");
    files(&d);
    let (r, page) = pack(&d, "review", &review());
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    for want in ["<h2>Lens data</h2>", "<h2>Spot</h2>", "<h2>MTF</h2>", "<h2>Tolerances</h2>", "<h2>Stray light</h2>", "ghost light surfaces 2 and 1", "spot rms field 0 deg", "Nothing is open."] {
        assert!(page.contains(want), "{want} is not in the page:\n{page}");
    }
    // Without stray light the pack is not complete. A check that says nothing of an MTF is no MTF.
    let less: String = review().lines().filter(|l| !l.contains("Stray")).map(|l| format!("{l}\n")).collect();
    let (r, _) = pack(&d, "less", &less);
    assert!(r.code == 5 && r.out.contains("Not checked stray light"), "{}{}", r.out, r.err);
    d.file("eye.csv", "eyebox width, >= 10 mm\n");
    let (r, _) = pack(&d, "blind", &review().replace("spec.csv", "eye.csv"));
    assert!(r.code == 5 && r.out.contains("Not checked MTF"), "{}{}", r.out, r.err);
    // The states of another lens do not belong to this review either.
    d.file("third.csv", &LENS.replace("1,50,", "1,53,"));
    d.file("states.txt", "state a: field 0 deg, target focal length 100 mm within 50 mm\nstate b: field 1 deg, target focal length 100 mm within 50 mm\n");
    let (r, _) = pack(&d, "states", &format!("{}section States: configs third.csv index.csv states.txt, wavelength 587.6 nm, beam 5 mm, focus paraxial, merit <= 1\n", review()));
    assert!(r.code == 5 && r.out.contains("the sections Lens data and States work on different lens files"), "{}{}", r.out, r.err);
    // Results of two different lenses do not make one review.
    d.file("other.csv", &LENS.replace("1,50,", "1,52,"));
    let (r, _) = pack(&d, "mixed", &review().replace("rays lens.csv", "rays other.csv"));
    assert!(r.code == 5 && r.out.contains("the sections Lens data and Spot work on different lens files"), "{}{}", r.out, r.err);
}

#[test]
fn row_146_the_handover_to_production_has_drawing_tolerances_and_test() {
    let d = Dir::new("j146");
    files(&d);
    d.file("drawing.txt", "surface 1, 3/3(1/0.5)\n");
    d.file("inspection.csv", "item,what,value,unit\nsurface 1,sagitta,2,fringes at 546.07 nm\nsurface 1,irregularity,200,nm\nsurface 1,symmetric irregularity,100,nm\n");
    let plan = "kind production handover\ntitle Relay lens\nsection Lens data: prescription lens.csv\nsection Drawing: iso drawing.txt inspection.csv\nsection Drawing and design: reconcile drawing.csv lens.csv\nsection Tolerance list: tolerances lens.csv, radius 0.2 %, thickness 0.05 mm, tilt 2 arcmin, decenter none, index none, wedge none\nsection Test: check spec.csv measured.csv\n";
    let (r, page) = pack(&d, "handover", plan);
    // Everything that production needs is there, whatever the drawing itself says.
    assert!(!r.out.contains("no section gives it") && !r.out.contains("did not run"), "{}{}", r.out, r.err);
    assert!(page.contains("Handover to production") && page.contains("E1,1-2,tilt,0,arcmin,2,arcmin") && page.contains("all 2 surfaces agree"), "{page}");
    // A drawing that differs from the design is a FAIL.
    d.file("drawing.csv", "surface,radius_mm,thickness_mm,glass,semi_diameter_mm\n1,51,4,N-BK7,8\n2,inf,94,air,8\n");
    let (r, page) = pack(&d, "differs", plan);
    assert!(r.code == 3 && page.contains("radius 51 on the drawing, 50 in the design"), "{}{}", r.out, r.err);
    // Each part that is left out is an open item.
    for (part, name) in [("Drawing: ", "drawing"), ("Drawing and design", "drawing against design"), ("Tolerance list", "tolerance list"), ("Test", "test")] {
        let less: String = plan.lines().filter(|l| !l.contains(&format!("section {part}"))).map(|l| format!("{l}\n")).collect();
        let (r, _) = pack(&d, &format!("less {name}"), &less);
        assert!(r.code != 0 && r.out.contains(&format!("Not checked {name}: ")), "{name}: {}{}", r.out, r.err);
    }
}

// Thickness 4 mm +/- 0.1 mm: 4.05 holds, 9 does not, and a thickness that nobody measured is open. The pack ran "wave iso" and showed nothing of it.
#[test]
fn a_part_that_is_too_thick_fails_the_pack_as_it_fails_the_drawing() {
    let d = Dir::new("jthick");
    files(&d);
    d.file("drawing.txt", "surface 1, 3/3(1); l = 546.07 nm\npart, thickness 4 mm +/- 0.1 mm\n");
    let plan = format!("{REPORT}section Drawing: iso drawing.txt inspection.csv\n");
    for (name, row, code, word, says) in [
        ("good", "part,thickness,4.05,mm\n", 0, "PASS", "part thickness: 4.05 mm against 3.9 .. 4.1 mm"),
        ("thick", "part,thickness,9,mm\n", 3, "FAIL", "part thickness: 9 mm against 3.9 .. 4.1 mm"),
        ("open", "", 5, "Not checked", "part thickness: not in the inspection; allowed 3.9 .. 4.1 mm"),
    ] {
        d.file("inspection.csv", &format!("item,what,value,unit\nsurface 1,sagitta,2,fringes at 546.07 nm\nsurface 1,irregularity,200,nm\n{row}"));
        let (r, page) = pack(&d, name, &plan);
        assert_eq!(r.code, code, "{name}: {}{}", r.out, r.err);
        assert!(r.out.contains(&format!("{word} Drawing: ")), "{name}: {}", r.out);
        assert!(page.contains(says) && page.contains(&format!("\">{word}</td><td>part thickness: ")), "{name}: {page}");
    }
}

/// A section can hold a folder with one picture of each unit against the limits. The folder lies beside the plan, its pictures are in the list of files, and
/// a folder that is not there leaves the section open.
#[test]
fn a_folder_of_units_is_read_beside_the_plan_and_its_pictures_are_listed() {
    let d = Dir::new("jlot");
    files(&d);
    std::fs::create_dir(d.0.join("units")).unwrap();
    let unit = |name: &str, mtf50: f64| {
        let mut p = Drawn::grey(100, 100);
        p.edge([0, 0, 100, 100], mtf50);
        p.save(&d.0.join("units").join(name));
    };
    unit("SN1.png", 0.30);
    unit("SN2.png", 0.24);
    let plan = |folder: &str| format!("{REPORT}section Units: edge {folder}, units 2, whole picture, linear, mtf50 >= 0.2 cy/px\n");
    let (r, page) = pack(&d, "good", &plan("units"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("PASS Units: ") && page.contains("<td>units/SN1.png</td>") && page.contains("<td>units/SN2.png</td>"), "{}{page}", r.out);
    // One unit is not sharp enough.
    unit("SN2.png", 0.12);
    let (r, page) = pack(&d, "soft", &plan("units"));
    assert!(r.code == 3 && r.out.contains("FAIL Units: ") && page.contains("unit SN2"), "{}{}", r.out, r.err);
    let (r, _) = pack(&d, "none", &plan("others"));
    assert!(r.code == 5 && r.out.contains("Not checked Units: the command did not run"), "{}{}", r.out, r.err);
}
