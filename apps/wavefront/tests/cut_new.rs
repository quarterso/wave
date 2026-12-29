//! The files that the commands of round 5 read (emissions scan and limits, coating curve, lens curve, polariser table, spectrum), cut at
//! every byte and opened through the command as a user does. A cut never ends the program, and a file that ends in the middle of a line (no
//! line end after its last byte) never gets exit 0 (all clear). A cut at a line end leaves a file that looks whole: CSV has no end mark.
//! The files are made up.

mod common;
use common::Dir;

fn run(args: &[String]) -> (u8, String) {
    let o = wavefront::run(args);
    (o.code, o.stdout)
}

/// `mk(path)` gives the arguments for a run with the cut file at `path`.
fn cut_all(kind: &str, whole: &str, mk: &dyn Fn(&str) -> Vec<String>) {
    let d = Dir::new(&format!("cutnew-{kind}"));
    let path = d.0.join("cut.csv").to_string_lossy().into_owned();
    std::fs::write(&path, whole).unwrap();
    let (code, out) = run(&mk(&path));
    assert!(code != 2, "{kind}: the whole file is refused:\n{out}");
    for n in 0..whole.len() {
        if !whole.is_char_boundary(n) {
            continue;
        }
        std::fs::write(&path, &whole[..n]).unwrap();
        let (code, out) = run(&mk(&path));
        assert!([0, 2, 3, 5].contains(&code), "{kind} cut at {n}: exit {code}");
        if n > 0 && !whole[..n].ends_with('\n') {
            assert_ne!(code, 0, "{kind} cut at {n} (the file ends in the middle of a line) gave all clear:\n{out}");
        }
    }
}

fn s(a: &[&str]) -> Vec<String> {
    a.iter().map(|x| x.to_string()).collect()
}

const SCAN: &str = "frequency_mhz,level_dbuv/m\n30,35\n50,38.5\n100,40\n200,36\n230,39\n300,45\n500,46\n1000,44\n";
const LIM: &str = "start_mhz,stop_mhz,at_start_dbuv/m,at_stop_dbuv/m,detector,distance_m\n30,230,40,40,quasi-peak,10\n230,1000,47,47,quasi-peak,10\n";

#[test]
fn an_emissions_scan_and_a_limit_file_cut_anywhere_are_no_all_clear() {
    let d = Dir::new("cutnew-emi-other");
    let (scan, lim) = (d.file("scan.csv", SCAN), d.file("lim.csv", LIM));
    cut_all("scan", SCAN, &|p| s(&["emissions", p, &lim, "detector quasi-peak, distance 10 m"]));
    cut_all("limits", LIM, &|p| s(&["emissions", &scan, p, "detector quasi-peak, distance 10 m"]));
}

#[test]
fn a_coating_curve_cut_anywhere_is_no_all_clear() {
    let a = "wavelength_nm,angle_deg,polarisation,reflectance_%\n450,0,s,1.0\n475,0,s,0.8\n500,0,s,0.6\n525,0,s,0.4\n550,0,s,0.2\n575,0,s,0.4\n600,0,s,0.6\n625,0,s,0.8\n650,0,s,1.0\n";
    cut_all("coating", a, &|p| s(&["coating", p, "reflectance max <= 1 %, band 450 .. 650 nm, angle 0 deg, pol s"]));
}

#[test]
fn a_lens_curve_a_polariser_table_and_a_spectrum_cut_anywhere_are_no_all_clear() {
    let c = "frequency_lp/mm,mtf\n0,1.0\n25,0.85\n50,0.70\n75,0.55\n100,0.40\n125,0.30\n150,0.20\n";
    cut_all("lens", c, &|p| vec!["nyquist".to_string(), format!("pixel 5 um, wavelength 500 nm, f number 4, mtf >= 0.3, curve {p}")]);
    let t = "angle_deg,power_mw\n0,5.011\n15,4.7\n30,3.8\n45,2.5\n60,1.3\n75,0.4\n90,0.011\n105,0.4\n120,1.3\n135,2.5\n150,3.8\n165,4.7\n180,5.011\n";
    cut_all("table", t, &|p| vec!["extinction".to_string(), format!("{p}, dark 0.001 mW, noise 0.002 mW, extinction ratio >= 400")]);
    let sp = "wavelength_nm,intensity\n499.3,0\n499.4,2\n499.5,10\n499.6,30\n499.7,55\n499.8,75\n499.9,90\n500.0,100\n500.1,90\n500.2,75\n500.3,55\n500.4,30\n500.5,10\n500.6,2\n500.7,0\n";
    cut_all("spectrum", sp, &|p| s(&["linewidth", p, "background none, fwhm <= 0.9 nm"]));
}
