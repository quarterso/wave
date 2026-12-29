//! Row 81 (round 9): `wave sensitivity stack STACK.csv, medium index 1, substrate index 1.52, design wavelength 550 nm, incidence 0 deg, layers 5, ...`.
//! Made-up stacks, H 2.35, L 1.38, medium 1, substrate 1.52, 550 nm; every number below was worked in a separate Python script (ref/stack.py, 22 December,
//! complex arithmetic of the module cmath, the same splitmix64 recipe) and not by the Rust code.
//!   Quarter wave stacks at normal incidence, closed form Y = (nH/nL)^(2p) nH^2 / ns for H(LH)^p, R = ((n0 - Y)/(n0 + Y))^2:
//!     H L H L H: Y 30.55253, R 87.7245 %, T 12.2755 %, R + T 1.0000000.   H L H L: Y = (nH/nL)^4 ns, R 73.0825 %, T 26.9175 %.
//!     One layer H: R = ((n0 ns - nH^2)/(n0 ns + nH^2))^2 = 32.3005 %.  At a quarter wave R is at its extreme: the slope per nm is 0 for every layer.
//!   H L H at 30 deg: s R 73.951 % T 26.049 %; p R 60.795 % T 39.205 %; mean R 67.373 % T 32.627 %.  Slopes of p per nm of layer 1, 2, 3: 0.120, 0.097, 0.095 %.
//!   Brewster: one layer of the substrate's own index at atan(1.52) = 56.659292653523 deg, p: R 0, T 1 (a layer of the substrate index is no layer at all);
//!     s: R = Fresnel 15.669 %, T 84.331 %.  Total internal reflection, medium 1.52, layer 1.38 (200 nm), substrate 1.0, 50 deg, s: R 100 %, T 0.
//!     Frustrated: medium 1.52, air gap 300 nm, substrate 1.52, 50 deg, p: R 94.183 %, T 5.817 %.
//!   Trials: 5 quarter layers, each normal sigma 1 nm, limit 87.72 %, 10000 trials, seed 3: 9397 pass, 93.970 %, Wilson 95 %: 93.486 % to 94.420 %, mean R 87.700 %, highest 87.724 %.
//!     H L H at 30 deg p with errors (normal 2 nm, uniform 3 nm, normal 1 % of the layer), limit 60.8 %, seed 5, 10000 trials: 5302 pass, 53.020 %, 52.041 % to 53.997 %,
//!     mean 60.717 %, highest 61.219 %.  The same with mean polarisation and limit 61 %: 0 pass, upper end 0.038 %.
//!   One layer H 1.38 quarter, normal sigma 5 nm, limit 1.28 %, 20000 trials, seed 7: 13839 pass 69.195 % 68.552 % to 69.831 % (the same as wave sensitivity);
//!     uniform 8 nm: 12890 pass, 64.450 %, 63.784 % to 65.111 %.

mod common;
use common::{wavefront, Dir, Run};

const HEAD: &str = "index,thickness_nm,error\n";
const BASE: &str = "medium index 1, substrate index 1.52, design wavelength 550 nm";

fn five(err: &str) -> String {
    let mut s = HEAD.to_string();
    for n in ["2.35", "1.38", "2.35", "1.38", "2.35"] {
        s.push_str(&format!("{n},quarter,{err}\n"));
    }
    s
}

fn go(d: &Dir, file: &str, spec: &str) -> Run {
    let f = d.file("stack.csv", file);
    wavefront(&["sensitivity", "stack", &f, spec])
}

const HLH: &str = "index,thickness_nm,error\n2.35,quarter,normal sigma 2 nm\n1.38,quarter,uniform 3 nm\n2.35,quarter,normal sigma 1 %\n";

#[test]
fn the_quarter_wave_stack_against_its_closed_form_and_energy_balance() {
    let d = Dir::new("st1");
    let r = go(&d, &five("normal sigma 1 nm"), &format!("{BASE}, incidence 0 deg, layers 5, reflectance <= 87.72 %, yield >= 90 %, confidence 95 %, trials 10000, seed 3"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("wave sensitivity stack: a stack under random errors"), "{}", r.out);
    let n = r.line("INFO nominal");
    assert!(n.contains("reflectance 87.725 %, transmittance 12.275 %; R + T = 1.000000000"), "{n}");
    assert!(r.line("INFO stack").contains("5 layers from the medium (index 1) to the substrate (index 1.52); design wavelength 550 nm; incidence 0 deg, polarisation none typed"), "{}", r.out);
    assert!(r.line("INFO layers").contains("layer 1: index 2.35, thickness 58.511 nm (a quarter wave), error normal, sigma 1 nm; layer 2: index 1.38, thickness 99.638 nm (a quarter wave)"), "{}", r.out);
    let s = r.line("INFO sensitivity");
    assert!(s.contains("layer 1: 0.000 % per nm; layer 2: 0.000 % per nm; layer 3: 0.000 % per nm; layer 4: 0.000 % per nm; layer 5: 0.000 % per nm"), "{s}");
    let y = r.line("PASS yield");
    assert!(y.contains("yield 93.970 % (9397 of 10000), sampling interval 93.486 % to 94.420 % at 95 % confidence (seed 3)") && y.contains("(margin 3.486 % on its lower end)"), "{y}");
    assert!(r.line("INFO trials").contains("mean reflectance 87.700 %; the highest seen in the trials 87.724 %"), "{}", r.out);
    assert!(r.line("random trials").contains("10000 trials, seed 3; one error drawn for each layer"), "{}", r.out);
    // Four layers (H L H L) and one layer (H): the even stack and the single layer of the same closed forms.
    let four = "index,thickness_nm,error\n2.35,quarter,normal sigma 1 nm\n1.38,quarter,normal sigma 1 nm\n2.35,quarter,normal sigma 1 nm\n1.38,quarter,normal sigma 1 nm\n";
    let r = go(&d, four, &format!("{BASE}, incidence 0 deg, layers 4, reflectance <= 99 %, yield >= 90 %, confidence 95 %, trials 1000"));
    assert!(r.line("INFO nominal").contains("reflectance 73.083 %, transmittance 26.917 %"), "{}", r.out);
    let one = "index,thickness_nm,error\n2.35,quarter,normal sigma 1 nm\n";
    let r = go(&d, one, &format!("{BASE}, incidence 0 deg, layers 1, reflectance <= 99 %, yield >= 90 %, confidence 95 %, trials 1000"));
    assert!(r.line("INFO nominal").contains("reflectance 32.300 %, transmittance 67.700 %"), "{}", r.out);
}

#[test]
fn one_layer_gives_the_answer_of_the_command_for_one_layer() {
    let d = Dir::new("st2");
    let old = wavefront(&["sensitivity", "medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm, thickness error normal sigma 5 nm, reflectance <= 1.28 %, yield >= 60 %, confidence 95 %, trials 20000, seed 7"]);
    let one = "index,thickness_nm,error\n1.38,quarter,normal sigma 5 nm\n";
    let new = go(&d, one, &format!("{BASE}, incidence 0 deg, layers 1, reflectance <= 1.28 %, yield >= 60 %, confidence 95 %, trials 20000, seed 7"));
    let cut = |o: &str| -> String {
        let l = o.lines().find(|l| l.contains("sampling interval")).unwrap_or("NO LINE WITH A SAMPLING INTERVAL");
        l.find("yield 6").map_or(l.to_string(), |i| l[i..].to_string())
    };
    assert_eq!(cut(&old.out), cut(&new.out), "{}{}", old.out, new.out);
    assert!(cut(&new.out).starts_with("yield 69.195 % (13839 of 20000), sampling interval 68.552 % to 69.831 % at 95 % confidence (seed 7)"), "{}", new.out);
    assert!(old.line("mean reflectance").contains("mean reflectance 1.279 %") && new.line("mean reflectance").contains("mean reflectance 1.279 %"), "{}", new.out);
    // The unit is a choice: the same layer in micrometres, the error in micrometres, and a uniform error.
    let um = "index,thickness_um,error\n1.38,0.0996376811594,normal sigma 0.005 um\n";
    let r = go(&d, um, &format!("{BASE}, incidence 0 deg, layers 1, reflectance <= 1.28 %, yield >= 60 %, confidence 95 %, trials 20000, seed 7"));
    assert!(cut(&r.out).starts_with("yield 69.195 % (13839 of 20000)"), "{}", r.out);
    let un = "index,thickness_nm,error\n1.38,quarter,uniform 8 nm\n";
    let r = go(&d, un, &format!("{BASE}, incidence 0 deg, layers 1, reflectance <= 1.28 %, yield >= 60 %, confidence 95 %, trials 20000, seed 7"));
    assert!(cut(&r.out).starts_with("yield 64.450 % (12890 of 20000), sampling interval 63.784 % to 65.111 %"), "{}", r.out);
}

#[test]
fn oblique_incidence_and_the_polarisations() {
    let d = Dir::new("st3");
    let spec = |p: &str, lim: &str| format!("{BASE}, incidence 30 deg, polarisation {p}, layers 3, reflectance <= {lim} %, yield >= 40 %, confidence 95 %, trials 10000, seed 5");
    let r = go(&d, HLH, &spec("p", "60.8"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO nominal").contains("reflectance 60.795 %, transmittance 39.205 %"), "{}", r.out);
    assert!(r.line("INFO stack").contains("incidence 30 deg, polarisation p"), "{}", r.out);
    assert!(r.line("INFO layers").contains("layer 3: index 2.35, thickness 58.511 nm (a quarter wave), error normal, sigma 0.585106 nm"), "{}", r.out);
    assert!(r.line("INFO sensitivity").contains("layer 1: 0.120 % per nm; layer 2: 0.097 % per nm; layer 3: 0.095 % per nm"), "{}", r.out);
    let y = r.line("PASS yield");
    assert!(y.contains("yield 53.020 % (5302 of 10000), sampling interval 52.041 % to 53.997 %"), "{y}");
    assert!(r.line("INFO trials").contains("mean reflectance 60.717 %; the highest seen in the trials 61.219 %"), "{}", r.out);
    let r = go(&d, HLH, &spec("s", "99"));
    assert!(r.line("INFO nominal").contains("reflectance 73.951 %, transmittance 26.049 %"), "{}", r.out);
    let r = go(&d, HLH, &spec("mean", "61"));
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("INFO nominal").contains("reflectance 67.373 %, transmittance 32.627 %"), "{}", r.out);
    assert!(r.line("FAIL yield").contains("yield 0.000 % (0 of 10000), sampling interval 0.000 % to 0.038 %") && r.line("FAIL yield").contains("margin -39.962 % on its upper end"), "{}", r.out);
}

#[test]
fn brewster_total_reflection_and_a_frustrated_gap_keep_the_balance() {
    let d = Dir::new("st4");
    let layer = |n: &str, t: &str| format!("index,thickness_nm,error\n{n},{t},normal sigma 1 nm\n");
    let run = |file: String, base: &str, extra: &str| go(&d, &file, &format!("{base}, {extra}, layers 1, reflectance <= 100 %, yield >= 50 %, confidence 95 %, trials 1000, seed 1"));
    // A layer of the substrate's own index is no layer: at Brewster's angle p is not reflected at all.
    let r = run(layer("1.52", "100"), BASE, "incidence 56.659292653523 deg, polarisation p");
    assert!(r.line("INFO nominal").contains("reflectance 0.000 %, transmittance 100.000 %; R + T = 1.000000000"), "{}", r.out);
    let r = run(layer("1.52", "100"), BASE, "incidence 56.659292653523 deg, polarisation s");
    assert!(r.line("INFO nominal").contains("reflectance 15.669 %, transmittance 84.331 %"), "{}", r.out);
    // Beyond the critical angle: the layer and the substrate carry nothing away.
    let tir = "medium index 1.52, substrate index 1.0, design wavelength 550 nm";
    let r = run(layer("1.38", "200"), tir, "incidence 50 deg, polarisation s");
    assert!(r.line("INFO nominal").contains("reflectance 100.000 %, transmittance 0.000 %; R + T = 1.000000000"), "{}", r.out);
    let gap = "medium index 1.52, substrate index 1.52, design wavelength 550 nm";
    let r = go(&d, &layer("1", "300"), &format!("{gap}, incidence 50 deg, polarisation p, layers 1, reflectance <= 100 %, yield >= 50 %, confidence 95 %, trials 1000, seed 1"));
    assert!(r.line("INFO nominal").contains("reflectance 94.183 %, transmittance 5.817 %; R + T = 1.000000000"), "{}", r.out);
}

#[test]
fn the_verdict_follows_the_interval_and_a_missing_input_is_refused() {
    let d = Dir::new("st5");
    let spec = |y: &str| format!("{BASE}, incidence 0 deg, layers 5, reflectance <= 87.72 %, yield >= {y} %, confidence 95 %, trials 10000, seed 3");
    // Interval 93.486 % to 94.420 %.
    assert_eq!(go(&d, &five("normal sigma 1 nm"), &spec("93.48")).code, 0);
    assert_eq!(go(&d, &five("normal sigma 1 nm"), &spec("93.49")).code, 5);
    assert_eq!(go(&d, &five("normal sigma 1 nm"), &spec("94.41")).code, 5);
    assert_eq!(go(&d, &five("normal sigma 1 nm"), &spec("94.43")).code, 3);
    let r = go(&d, &five("normal sigma 1 nm"), &spec("94.43"));
    assert!(r.line("FAIL yield").contains("the whole interval is below the required yield"), "{}", r.out);
    // The same seed repeats; another seed does not.
    let a = go(&d, &five("normal sigma 1 nm"), &spec("90"));
    let b = go(&d, &five("normal sigma 1 nm"), &spec("90"));
    assert_eq!(a.out, b.out);
    let c = go(&d, &five("normal sigma 1 nm"), &spec("90").replace("seed 3", "seed 4"));
    assert_ne!(a.out, c.out);
}

#[test]
fn bad_input_is_refused_with_its_reason() {
    let d = Dir::new("st6");
    let ok = format!("{BASE}, incidence 0 deg, layers 3, reflectance <= 70 %, yield >= 50 %, confidence 95 %");
    let bad = |file: &str, spec: &str, want: &str| {
        let r = go(&d, file, spec);
        assert_eq!(r.code, 2, "{spec} / {file}: {}{}", r.out, r.err);
        assert!(r.out.is_empty() && r.err.contains(want), "wanted {want:?} in {}", r.err);
    };
    // The line.
    bad(HLH, &ok.replace("medium index 1, ", ""), "needs medium index");
    bad(HLH, &ok.replace("incidence 0 deg, ", ""), "needs medium index, substrate index, design wavelength and incidence");
    bad(HLH, &ok.replace("layers 3, ", ""), "needs layers N");
    bad(HLH, &ok.replace("layers 3", "layers 4"), "the file has 3 layers and layers 4 was typed");
    bad(HLH, &ok.replace("incidence 0 deg", "incidence 30 deg"), "needs its polarisation");
    bad(HLH, &ok.replace("incidence 0 deg", "incidence 90 deg"), "from 0 up to, not including, 90 deg");
    bad(HLH, &ok.replace("incidence 0 deg", "incidence 30"), "needs its unit");
    bad(HLH, &ok.replace("incidence 0 deg", "incidence 10 deg, polarisation q"), "s, p or mean");
    bad(HLH, &ok.replace("confidence 95 %", "confidence 97 %"), "90 %, 95 %, 99 % or 99.9 %");
    bad(HLH, &format!("{ok}, trials 50"), "from 100 to 5000000");
    bad(HLH, &format!("{ok}, seed 7, seed 8"), "seed is given twice");
    bad(HLH, &format!("{ok}, band 450 .. 650 nm, step 50 nm"), "design wavelength only");
    bad(HLH, &format!("{ok}, colour red"), "is not an input of sensitivity stack");
    bad(HLH, &ok.replace("medium index 1", "medium index NaN"), "needs a number");
    bad(HLH, &ok.replace("reflectance <= 70 %", "reflectance <= 170 %"), "from 0 to 100 %");
    bad(HLH, &ok.replace("reflectance <= 70 %", "reflectance >= 70 %"), "reflectance <= 2 %");
    bad(HLH, &ok.replace("reflectance <= 70 %", "reflectance <= 70"), "needs its unit");
    bad(HLH, &ok.replace("design wavelength 550 nm", "design wavelength 550"), "nm or um");
    // The file.
    bad("", &ok, "no heading line");
    bad(HEAD, &ok, "no layers");
    bad("index,thickness_nm,error\n1.38,quarter,normal sigma 1 nm\n1.38,quarter,normal sigma 1 nm\n", &ok, "the file has 2 layers");
    bad("index,thickness_nm,error\n1,38,quarter,normal sigma 1 nm\n", &ok.replace("layers 3", "layers 1"), "line 2 has 4 cells");
    bad("index,thickness_nm,error\n1.38,quarter,\n", &ok.replace("layers 3", "layers 1"), "the error \"\" is written");
    bad("index,thickness_nm,error\n1.38,quarter,normal sigma 1\n", &ok.replace("layers 3", "layers 1"), "needs its unit");
    bad("index,thickness_nm,error\n1.38,quarter,normal sigma 30 nm\n", &ok.replace("layers 3", "layers 1"), "not below a fifth");
    bad("index,thickness_nm,error\n1.38,quarter,uniform 120 nm\n", &ok.replace("layers 3", "layers 1"), "not below the thickness");
    bad("index,thickness_nm,error\n1.38,quarter,normal sigma 0 nm\n", &ok.replace("layers 3", "layers 1"), "above 0");
    bad("index,thickness_nm,error\n1.38,quarter,gauss 1 nm\n", &ok.replace("layers 3", "layers 1"), "is written normal sigma");
    bad("index,thickness_nm,error\n1.38,-5,normal sigma 1 nm\n", &ok.replace("layers 3", "layers 1"), "above 0");
    bad("index,thickness_nm,error\n1.38,0,normal sigma 1 nm\n", &ok.replace("layers 3", "layers 1"), "above 0");
    bad("index,thickness_nm,error\n1.38,,normal sigma 1 nm\n", &ok.replace("layers 3", "layers 1"), "is blank");
    bad("index,thickness_nm,error\n1.38,thick,normal sigma 1 nm\n", &ok.replace("layers 3", "layers 1"), "not a number");
    bad("index,thickness_nm,error\ninf,50,normal sigma 1 nm\n", &ok.replace("layers 3", "layers 1"), "not a number");
    bad("index,thickness_nm,error\n0.9,50,normal sigma 1 nm\n", &ok.replace("layers 3", "layers 1"), "from 1 to 100");
    bad("index,thickness_nm,error,k\n1.38,50,normal sigma 1 nm,0.01\n", &ok.replace("layers 3", "layers 1"), "absorbing layer");
    bad("index,thickness,error\n1.38,50,normal sigma 1 nm\n", &ok.replace("layers 3", "layers 1"), "its unit is asked for");
    bad("index,thickness_nm,error,index\n1.38,50,normal sigma 1 nm,1\n", &ok.replace("layers 3", "layers 1"), "stands twice");
    bad("index,thickness_nm\n1.38,50\n", &ok.replace("layers 3", "layers 1"), "no error column");
    bad("index,thickness_nm,error,colour\n1.38,50,normal sigma 1 nm,red\n", &ok.replace("layers 3", "layers 1"), "nothing is skipped in silence");
    // A file cut at a line end has one layer too few; a cut inside the last line is refused too.
    bad(&HLH[..HLH.rfind("2.35").unwrap()], &ok, "the file has 2 layers");
    let r = wavefront(&["sensitivity", "stack", "/no/such/file.csv", &ok]);
    assert_eq!(r.code, 2);
}

#[test]
fn a_last_line_with_no_line_end_is_not_passed() {
    let d = Dir::new("st7");
    // Layers 2 typed, the file has 3 rows but the last has no line end: the row is dropped, so it counts 2 and the answer is Not checked.
    let cut = HLH.trim_end_matches('\n');
    let r = go(&d, cut, &format!("{BASE}, incidence 0 deg, layers 2, reflectance <= 99 %, yield >= 1 %, confidence 95 %, trials 1000"));
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked whole file").contains("the last line has no line end"), "{}", r.out);
}

#[test]
fn json_and_help() {
    let d = Dir::new("st8");
    let f = d.file("stack.csv", &five("normal sigma 1 nm"));
    let r = wavefront(&["sensitivity", "stack", &f, &format!("{BASE}, incidence 0 deg, layers 5, reflectance <= 87.72 %, yield >= 90 %, confidence 95 %, trials 10000, seed 3"), "--json"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let v: serde_json::Value = serde_json::from_str(&r.out).unwrap();
    assert_eq!(v["exit_code"], 0);
    assert!(v["items"].as_array().unwrap().iter().any(|i| i["result"] == "PASS" && i["text"].as_str().unwrap().contains("9397 of 10000")), "{}", r.out);
    let h = wavefront(&["sensitivity", "stack", "--help"]);
    assert_eq!(h.code, 0);
    assert!(h.out.contains("wave sensitivity stack"), "{}", h.out);
    assert!(wavefront(&["sensitivity", "--help"]).out.contains("wave sensitivity stack --help"));
}
