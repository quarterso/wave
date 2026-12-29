//! Every kind of file Wave reads, cut at every byte and opened through the command as a user does. A cut file never ends
//! the program, and never gives a PASS that the whole file does not give in the same words.

mod common;
use common::{example, Dir};

/// The PASS lines and the exit code. In this process: a panic fails the test with its place.
fn run(args: &[&str]) -> (Vec<String>, u8, String) {
    let o = wavefront::run(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>());
    let pass = o.stdout.lines().filter(|l| l.starts_with("PASS ")).map(String::from).collect();
    (pass, o.code, o.stdout)
}

/// Cuts `whole` at every byte, or at 400 places when it is over 20 KB, and runs the command on each. `args` holds "@" for the file.
fn cut(kind: &str, whole: &str, ext: &str, args: &[&str]) {
    let d = Dir::new(&format!("cut-{kind}"));
    let bytes = std::fs::read(whole).unwrap();
    let path = d.0.join(format!("f.{ext}")).to_string_lossy().into_owned();
    let go = |b: &[u8]| {
        std::fs::write(&path, b).unwrap();
        let a: Vec<String> = args.iter().map(|a| a.replace('@', &path)).collect();
        run(&a.iter().map(String::as_str).collect::<Vec<_>>())
    };
    let (all, code, out) = go(&bytes);
    assert!(code != 2 && !all.is_empty(), "{kind}: the whole file should give at least one PASS:\n{out}");
    let step = if bytes.len() > 20_000 { bytes.len().div_ceil(400) } else { 1 };
    for n in (0..bytes.len()).step_by(step) {
        let (pass, code, out) = go(&bytes[..n]);
        assert!([0, 2, 3, 5].contains(&code), "{kind} cut at {n}: exit {code}");
        for p in &pass {
            assert!(all.contains(p), "{kind} cut at {n} of {}: a PASS that the whole file does not give:\n{p}\n{out}", bytes.len());
        }
        if n == 0 {
            assert_eq!(code, 2, "{kind}: an empty file is refused");
        }
    }
}

#[test]
fn a_spec_cut_anywhere_gives_no_new_pass() {
    for k in ["headset", "brightness", "ri", "vr-lens", "lc", "lens"] {
        cut(&format!("spec-{k}"), &example(&format!("{k}-spec.csv")), "csv", &["check", "@", &example(&format!("{k}-measured.csv"))]);
    }
}

#[test]
fn a_measured_file_cut_anywhere_gives_no_new_pass() {
    for k in ["headset", "brightness", "ri", "vr-lens", "lc", "lens"] {
        cut(&format!("measured-{k}"), &example(&format!("{k}-measured.csv")), "csv", &["check", &example(&format!("{k}-spec.csv")), "@"]);
    }
}

/// The spec names no orientation. A file that ends after its tangential rows shows nothing of the sagittal ones that fail.
#[test]
fn a_measured_file_cut_between_the_two_mtf_curves_gives_no_pass() {
    let d = Dir::new("cut-orient");
    let (s, m) = (d.0.join("s.csv").to_string_lossy().into_owned(), d.0.join("m.csv").to_string_lossy().into_owned());
    std::fs::write(&s, "mtf, 30 lp/mm, field 0, >= 0.35\nmtf, 30 lp/mm, field 0.7, >= 0.35\n").unwrap();
    std::fs::write(&m, "quantity,frequency,field,value,unit,orientation\nmtf,30 lp/mm,0,0.50,,T\nmtf,30 lp/mm,0,0.49,,S\nmtf,30 lp/mm,0.7,0.45,,T\nmtf,30 lp/mm,0.7,0.20,,S\n").unwrap();
    cut("measured-orient", &m, "csv", &["check", &s, "@"]);
}

#[test]
fn a_design_file_cut_anywhere_gives_no_new_pass() {
    for k in ["laser-line", "layout"] {
        cut(&format!("design-{k}"), &example(&format!("{k}-design.csv")), "csv", &["calc", "@"]);
    }
}

#[test]
fn a_file_of_beam_widths_cut_anywhere_gives_no_new_pass() {
    // The number of planes is typed: a file that ends after a whole line does not show that lines are missing.
    cut("widths", &example("beam-widths.csv"), "csv", &["sum", "m2 @, wavelength 1064 nm, planes 12, m2 <= 1.5"]);
}

#[test]
fn a_sign_off_cut_anywhere_never_shows_half_a_name_or_half_a_date() {
    let d = Dir::new("cut-sign");
    let whole = std::fs::read(example("signoff.txt")).unwrap();
    let (s, m) = (example("vr-lens-spec.csv"), example("vr-lens-measured.csv"));
    for n in 0..=whole.len() {
        let f = d.0.join("s.txt").to_string_lossy().into_owned();
        std::fs::write(&f, &whole[..n]).unwrap();
        let (_, code, out) = run(&["check", &s, &m, "--sign", &f]);
        assert!(code == 2 || code == 3, "cut at {n}: {code}");
        for l in out.lines() {
            for (role, name, date) in [("Prepared by: ", "Ana Ruiz ", "2026-12-17"), ("Checked by: ", "Ben Lee ", "2026-12-18"), ("Approved by: ", "____", "____")] {
                if let Some(rest) = l.strip_prefix(role) {
                    assert!((rest.starts_with(name) && rest.contains(date)) || rest.starts_with("____"), "cut at {n}: {l}");
                }
            }
            if let Some(w) = l.strip_prefix("Statement, not checked here: ") {
                assert!(w.ends_with("30 minutes."), "cut at {n}: {l}");
            }
        }
    }
}
