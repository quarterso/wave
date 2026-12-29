//! Row 140 (round 8): `wave calibrate LINES.csv, order 2, max residual <= 0.03 nm, use pixels 100 .. 1900`. Made-up lines, wavelength = 350 +
//! 0.30 p + 2e-5 p^2 plus a small error, at the pixels 100 400 700 1000 1300 1600 1900:
//!   380.210 473.180 569.815 670.000 773.790 881.220 992.185 nm (errors +0.010 -0.020 +0.015 0 -0.010 +0.020 -0.015)
//! Worked a second way with numpy.polyfit (and a leave-one-out written in numpy) on 22 December:
//!   order 2: c0 349.998995, c1 0.300008201, c2 1.99947090e-5; residuals +0.0102 -0.0214 +0.0129 -0.0019 -0.0107 +0.0214 -0.0105;
//!   max 0.021429; rms with 4 degrees of freedom 0.018819. Fitted wavelength 380.1998 at pixel 100, 992.1955 at 1900, 349.999 at 0, 1047.898 at 2047.
//!   Leave one out: the largest studentised error is 1.58 (pixel 400 and 1600): no line stands out.
//!   Add 0.5 nm to the line at pixel 1000 (670.5): the others predict it +0.4971 nm away, 18.7 times the expected error: it does not belong.
//!   Order 1: max residual 9.0079. Four lines at pixels 0 2 4 6 with 10.1 9.92 9.94 10.16, order 1: residuals +0.1 -0.1 -0.1 +0.1.
//!   Five lines 0 100 200 300 400 with 500 400 350 360 430, order 2: the vertex of the fit is at pixel 231.5, it turns back.

mod common;
use common::{wavefront, Dir, Run};

const P: [f64; 7] = [100., 400., 700., 1000., 1300., 1600., 1900.];
const W: [f64; 7] = [380.21, 473.18, 569.815, 670.0, 773.79, 881.22, 992.185];

fn lines(head: &str, scale: f64, w: &[f64]) -> String {
    let mut s = format!("{head}\n");
    for (p, w) in P.iter().zip(w) {
        s.push_str(&format!("{p},{}\n", w * scale));
    }
    s
}

fn clean() -> String {
    lines("pixel,wavelength_nm", 1., &W)
}

fn go(d: &Dir, text: &str, spec: &str) -> Run {
    let f = d.file("lines.csv", text);
    wavefront(&["calibrate", &f, spec])
}

#[test]
fn the_fit_the_residuals_and_the_limits() {
    let d = Dir::new("ca1");
    let r = go(&d, &clean(), "order 2, max residual <= 0.03 nm, rms residual <= 0.02 nm, use pixels 100 .. 1900");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("wave calibrate: lines.csv (7 lines, order 2 fit)"), "{}", r.out);
    let f = r.line("wavelength in nm =");
    assert!(f.contains("+3.4999899") && f.contains("p^0") && f.contains("+3.0000820") && f.contains("p^1") && f.contains("+1.99947") && f.contains("p^2") && f.contains("order 2, 7 lines from pixel 100 to 1900"), "{f}");
    let res = r.line("residuals (known minus fitted)");
    assert!(res.contains("pixel 100: +0.0102 nm; pixel 400: -0.0214 nm; pixel 700: +0.0129 nm; pixel 1000: -0.0019 nm; pixel 1300: -0.0107 nm; pixel 1600: +0.0214 nm; pixel 1900: -0.0105 nm"), "{res}");
    let m = r.line("max residual <=");
    assert!(m.starts_with("PASS ") && m.contains("0.0214 nm (margin 0.0086 nm; 7 lines, 4 degrees of freedom)"), "{m}");
    let m = r.line("rms residual <=");
    assert!(m.starts_with("PASS ") && m.contains("0.0188 nm (margin 0.0012 nm; 7 lines, 4 degrees of freedom)"), "{m}");
    assert!(r.line("line that does not belong").starts_with("PASS ") && r.out.contains("no line stands out"), "{}", r.out);
    assert!(r.line("fit is one-to-one").starts_with("PASS "), "{}", r.out);
    let u = r.line("pixels in use");
    assert!(u.starts_with("PASS ") && u.contains("100 to 1900 lie between the first line (pixel 100) and the last (pixel 1900): no extrapolation (380.200 nm at pixel 100, 992.195 nm at pixel 1900)"), "{u}");
}

#[test]
fn a_limit_just_past_fails_and_exactly_at_it_holds() {
    let d = Dir::new("ca2");
    let r = go(&d, &clean(), "order 2, max residual <= 0.02 nm, rms residual <= 0.018 nm");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("max residual <=").starts_with("FAIL ") && r.line("max residual <=").contains("0.0214 nm (margin -0.0014 nm"), "{}", r.out);
    assert!(r.line("rms residual <=").starts_with("FAIL ") && r.line("rms residual <=").contains("0.0188 nm (margin -0.0008 nm"), "{}", r.out);
    // Residuals of +0.1 -0.1 -0.1 +0.1 about a straight line: the largest is 0.1 (the outlier test needs more lines, so the answer as a whole is Not checked).
    let four = "pixel,wavelength_nm\n0,10.1\n2,9.92\n4,9.94\n6,10.16\n";
    let r = go(&d, four, "order 1, max residual <= 0.1 nm");
    assert!(r.line("max residual <=").starts_with("PASS "), "{}", r.out);
    let r = go(&d, four, "order 1, max residual <= 0.099 nm");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("max residual <=").starts_with("FAIL "), "{}", r.out);
    let r = go(&d, four, "order 1, max residual <= 0.1 nm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("line that does not belong").contains("4 lines for an order 1 fit: at least 5 are needed to test a line by leaving it out"), "{}", r.out);
    // A straight line through a curve: far off.
    let r = go(&d, &clean(), "order 1, max residual <= 0.5 nm");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("max residual <=").contains("9.0079 nm"), "{}", r.out);
}

#[test]
fn a_line_that_does_not_belong_is_named() {
    let d = Dir::new("ca3");
    let mut w = W;
    w[3] += 0.5;
    let r = go(&d, &lines("pixel,wavelength_nm", 1., &w), "order 2, max residual <= 0.4 nm");
    assert_eq!(r.code, 3, "the limit holds but a line does not belong: {}", r.out);
    assert!(r.line("max residual <=").starts_with("PASS "), "{}", r.out);
    let l = r.line("line that does not belong");
    assert!(l.starts_with("FAIL ") && l.contains("the line at pixel 1000 with the known wavelength 670.5 nm: the other lines predict it +0.4971 nm away, 18.7 times the expected error. Leave it out and run again"), "{l}");
    assert_eq!(r.out.matches("does not belong").count(), 1, "only the one line is named: {}", r.out);
    // Too few lines to test one.
    let r = go(&d, &lines("pixel,wavelength_nm", 1., &w).lines().take(6).map(|l| format!("{l}\n")).collect::<String>(), "order 2");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("line that does not belong").contains("at least 6 are needed"), "{}", r.out);
}

#[test]
fn pixels_outside_the_lines_are_extrapolated_and_told() {
    let d = Dir::new("ca4");
    let r = go(&d, &clean(), "order 2, use pixels 0 .. 2047");
    assert_eq!(r.code, 5, "{}", r.out);
    let u = r.line("pixels in use");
    assert!(u.starts_with("Not checked ") && u.contains("reach 100 px below the first line (pixel 100) and 147 px above the last (pixel 1900), 12.07 % of the pixels in use: the fit is extrapolated there and no residual covers it (349.999 nm at pixel 0, 1047.898 nm at pixel 2047)"), "{u}");
    let r = go(&d, &clean(), "order 2, max residual <= 0.03 nm");
    assert_eq!(r.code, 0, "{}", r.out);
    let e = r.line("extrapolation");
    assert!(e.starts_with("INFO ") && e.contains("no pixels in use were typed: any pixel below 100 or above 1900 is extrapolated"), "{e}");
    // Only one end outside.
    let r = go(&d, &clean(), "order 2, use pixels 100 .. 2000");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("pixels in use").contains("reach 0 px below the first line (pixel 100) and 100 px above the last (pixel 1900), 5.26 % of the pixels in use"), "{}", r.out);
}

#[test]
fn a_fit_that_turns_back_is_a_fail() {
    let d = Dir::new("ca5");
    let t = "pixel,wavelength_nm\n0,500\n100,400\n200,350\n300,360\n400,430\n";
    let r = go(&d, t, "order 2");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("fit is one-to-one").starts_with("FAIL ") && r.line("fit is one-to-one").contains("turns back near pixel 231"), "{}", r.out);
    // A falling wavelength is no fault.
    let falling = "pixel,wavelength_nm\n0,900\n100,800\n200,700\n300,600\n400,500\n500,400\n600,300\n";
    let r = go(&d, falling, "order 1, max residual <= 0.001 nm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}

#[test]
fn lines_as_many_as_the_curve_has_numbers_say_nothing_and_fewer_are_refused() {
    let d = Dir::new("ca6");
    let three: String = clean().lines().enumerate().filter(|(i, _)| [0, 1, 4, 7].contains(i)).map(|(_, l)| format!("{l}\n")).collect();
    let r = go(&d, &three, "order 2, max residual <= 1 nm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("3 lines for an order 2 fit: the curve passes through every line, the residuals are 0 by construction and say nothing"), "{}", r.out);
    let r = go(&d, &three, "order 3, max residual <= 1 nm");
    assert_eq!(r.code, 2, "{}", r.out);
    assert!(r.err.contains("order 3 needs at least 4 lines and the file has 3"), "{}", r.err);
}

#[test]
fn the_same_lines_in_um_or_in_another_order_give_the_same_answer() {
    let d = Dir::new("ca7");
    let spec = "order 2, max residual <= 0.03 nm, use pixels 100 .. 1900";
    let base = go(&d, &clean(), spec);
    let um = go(&d, &lines("Pixel,Wavelength_um", 0.001, &W), spec);
    assert_eq!(um.code, 0, "{}{}", um.out, um.err);
    for w in ["residuals", "max residual <=", "line that does not belong"] {
        assert_eq!(um.line(w), base.line(w), "{w}");
    }
    let mut rows: Vec<String> = clean().lines().skip(1).map(String::from).collect();
    rows.reverse();
    let rev = format!("pixel,wavelength_nm\n{}\n", rows.join("\n"));
    let r = go(&d, &rev, spec);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert_eq!(r.line("max residual <="), base.line("max residual <="));
    let r = go(&d, &clean(), "order 2, max residual <= 30 pm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("max residual <=").contains("0.0214 nm (margin 0.0086 nm"), "{}", r.out);
}

#[test]
fn bad_lines_and_bad_limits_are_refused_with_exit_code_2() {
    let d = Dir::new("ca8");
    let spec = "order 1, max residual <= 0.1 nm";
    let head = "pixel,wavelength_nm\n";
    let ok = "10,400\n20,410\n30,420\n";
    for (name, text, why) in [
        ("empty file", String::new(), "no heading line"),
        ("header only", head.to_string(), "needs at least 2 lines and the file has 0"),
        ("NaN", format!("{head}{ok}40,NaN\n"), "is not a number"),
        ("infinity", format!("{head}{ok}40,inf\n"), "is not a number"),
        ("blank", format!("{head}{ok}40,\n"), "blank"),
        ("text", format!("{head}{ok}40,green\n"), "is not a number"),
        ("decimal comma", format!("{head}{ok}40,430,5\n"), "3 cells"),
        ("two lines at one pixel", format!("{head}{ok}30,430\n"), "two lines at the pixel 30"),
        ("one line twice", format!("{head}{ok}40,420\n"), "given twice (the same line twice)"),
        ("negative pixel", format!("{head}{ok}-4,430\n"), "0 or more"),
        ("wavelength of zero", format!("{head}{ok}40,0\n"), "above 0"),
        ("no pixel column", "wavelength_nm\n400\n".to_string(), "no pixel column"),
        ("no wavelength column", "pixel\n4\n".to_string(), "one of wavelength_nm and wavelength_um"),
        ("two wavelength columns", "pixel,wavelength_nm,wavelength_um\n4,400,0.4\n".to_string(), "one of wavelength_nm and wavelength_um"),
        ("an unknown column", "pixel,wavelength_nm,snr\n4,400,3\n".to_string(), "not one that this command reads"),
        ("wavelength without a unit", "pixel,wavelength\n4,400\n".to_string(), "not one that this command reads"),
        ("a column twice", "pixel,pixel,wavelength_nm\n4,4,400\n".to_string(), "stands twice"),
    ] {
        let r = go(&d, &text, spec);
        assert_eq!(r.code, 2, "{name}: {}{}", r.out, r.err);
        assert!(r.err.contains(why), "{name}: {}", r.err);
    }
    let base = clean();
    for (spec, why) in [
        ("max residual <= 0.1 nm", "the order of the fit is not typed"),
        ("order 0", "from 1 to 5"),
        ("order 6", "from 1 to 5"),
        ("order 2.5", "from 1 to 5"),
        ("order 2, order 3", "two orders"),
        ("order 2, max residual >= 0.1 nm", "takes <="),
        ("order 2, max residual <= 0.1", "nm, um or pm"),
        ("order 2, max residual <= 0.1 cm", "nm, um or pm"),
        ("order 2, max residual <= -0.1 nm", "0 or more"),
        ("order 2, max residual <= 0.1 nm, max residual <= 0.2 nm", "given twice"),
        ("order 2, mean residual <= 0.1 nm", "not a quantity of calibrate"),
        ("order 2, use pixels 10 .. 5", "rise from 0 or more"),
        ("order 2, use pixels 10", "use pixels 0 .. 2047"),
        ("order 2, use pixels 0 .. 100 nm", "plain numbers"),
        ("order 2, use pixels 0 .. 10, use pixels 0 .. 20", "two ranges"),
        ("order 2, max residual 0.1 nm", "no >= or <="),
    ] {
        let r = go(&d, &base, spec);
        assert_eq!(r.code, 2, "{spec}: {}{}", r.out, r.err);
        assert!(r.err.contains(why), "{spec}: {}", r.err);
    }
    let cut = base.trim_end().to_string();
    let r = go(&d, &cut, "order 2, max residual <= 0.03 nm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("the last line has no line end"), "{}", r.out);
    let r = wavefront(&["calibrate", "/nonexistent/l.csv", "order 2"]);
    assert_eq!(r.code, 2, "{}", r.err);
    let f = d.file("l.csv", &base);
    let r = wavefront(&["calibrate", &f, "order 2, max residual <= 0.03 nm", "--json"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("\"result\":\"PASS\"") && r.out.contains("\"exit_code\":0"), "{}", r.out);
}
