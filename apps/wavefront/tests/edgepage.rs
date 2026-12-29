//! `wave edge ... --to report.html`: the page to hand over says what the words of the command say, through the real program.

mod common;
#[path = "common/drawn.rs"]
mod drawn;
use common::{wavefront, Dir, Run};
use drawn::Drawn;

/// Three edges in a row and a flat part: MTF50 0.30, 0.25 and 0.20 cy/px by formula, and none.
fn picture(d: &Dir) -> String {
    let mut p = Drawn::grey(400, 100);
    for (i, f) in [0.30, 0.25, 0.20].iter().enumerate() {
        p.edge([100 * i, 0, 100, 100], *f);
    }
    p.save(&d.0.join("chart.png"))
}

fn count(text: &str, what: &str) -> usize {
    text.matches(what).count()
}

/// The page and the words have the same number of each result.
fn same(r: &Run, page: &str) {
    for (word, class) in [("PASS ", "good\">PASS"), ("FAIL ", "bad\">FAIL"), ("Not checked ", "open\">Not checked")] {
        let lines = r.out.lines().filter(|l| l.starts_with(word)).count();
        assert_eq!(count(page, &format!("<b class=\"{class}</b>")), lines, "{word} in the page and in {}", r.out);
    }
}

#[test]
fn the_page_has_the_verdicts_the_curves_the_picture_and_the_unit() {
    let d = Dir::new("edgepage");
    let p = picture(&d);
    let l = d.file("regions.csv", "name,x,y,width,height,group\nmid <b>,0,0,100,100,centre\nleft,100,0,100,100,part way\nfar,200,0,100,100,corner\n");
    let to = d.0.join("report.html");
    let line = format!("regions {l}, linear, picture height 2592 px, unit SN 0042, mtf50 >= 0.18 cy/px, corner mean mtf50 >= 0.25 cy/px, weighted mean mtf50 >= 1300 LW/PH");
    let r = wavefront(&["edge", &p, &line, "--to", to.to_str().unwrap()]);
    // The corner mean of 0.20 against 0.25 fails, and one failed line makes the unit fail. (0.30 + 0.75 x 0.25 + 0.25 x 0.20) / 2 = 0.26875 is 1393 LW/PH and passes.
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("Unit SN 0042. 3 regions"), "{}", r.out);
    let page = std::fs::read_to_string(&to).unwrap();
    same(&r, &page);
    assert!(page.contains("1 of 5 checks failed") && page.contains("Unit number: SN 0042."), "{page}");
    // The limits stand there as they were typed, without a prefix such as 250 mcy/px or 1.30 kLW/PH.
    for text in ["MTF50 in cy/px", "≥ 0.25<", "MTF50 in LW/PH", "≥ 1300<"] {
        assert!(page.contains(text), "{text}");
    }
    assert!(!page.contains("mcy/px") && !page.contains("kLW/PH"));
    // The table of groups holds the same words as the command.
    let mean = r.line("Weighted mean:").trim_start_matches("Weighted mean: ").to_string();
    assert!(page.contains(&mean), "{mean}");
    // The picture with three boxes, one curve for each edge, and the sums of both files.
    assert_eq!(count(&page, "<image href=\"data:image/png;base64,"), 1);
    assert_eq!(count(&page, "stroke-width=\"2.5\""), 3);
    assert_eq!(count(&page, "<figcaption>MTF of "), 3);
    for file in [&p, &l] {
        assert!(page.contains(&quarter_report::sha256_file(std::path::Path::new(file)).unwrap()), "{file}");
    }
    // A name is never a tag.
    assert!(page.contains("mid &lt;b&gt;") && !page.contains("mid <b>"));
    // A page that is there is never written over.
    let again = wavefront(&["edge", &p, &line, "--to", to.to_str().unwrap()]);
    assert!(again.code == 2 && std::fs::read_to_string(&to).unwrap() == page, "{}{}", again.out, again.err);
}

// What must not look like a pass: an edge without an MTF, alone and in a list. The limit stands on the page as Not checked.
#[test]
fn a_page_without_an_answer_is_not_green() {
    let d = Dir::new("edgepage-open");
    let p = picture(&d);
    let one = d.0.join("one.html");
    let r = wavefront(&["edge", &p, "area 300 0 100 100, linear, mtf50 >= 0.1 cy/px", "--to", one.to_str().unwrap()]);
    let page = std::fs::read_to_string(&one).unwrap();
    assert!(r.code == 5 && page.contains("Not everything was checked") && page.contains("Unit number: not typed."), "{}{}", r.out, r.err);
    same(&r, &page);
    let l = d.file("regions.csv", "name,x,y,width,height,group\ngood,0,0,100,100,centre\nflat,300,0,100,100,centre\n");
    let two = d.0.join("two.html");
    let r = wavefront(&["edge", &p, &format!("regions {l}, linear, mtf50 >= 0.1 cy/px, centre mean mtf50 >= 0.1 cy/px"), "--to", two.to_str().unwrap()]);
    let page = std::fs::read_to_string(&two).unwrap();
    assert!(r.code == 5 && page.contains("Not everything was checked") && page.contains("stroke-dasharray=\"6 4\""), "{}{}", r.out, r.err);
    same(&r, &page);
    // Without a limit the page shows what was read and says that nothing was held.
    let three = d.0.join("three.html");
    let r = wavefront(&["edge", &p, "area 0 0 100 100, linear", "--to", three.to_str().unwrap()]);
    let page = std::fs::read_to_string(&three).unwrap();
    assert!(r.code == 0 && page.contains("No limits were set") && !page.contains("PASS"), "{}{}", r.out, r.err);
}

/// Windows PowerShell writes UTF-16. The sum of the regions on the page is the one of the file, and not of its text.
#[test]
fn a_utf16_file_of_regions_has_its_own_sum_on_the_page() {
    let d = Dir::new("edgepage-utf16");
    let p = picture(&d);
    let (l, to) = (d.0.join("regions.csv"), d.0.join("report.html"));
    let text = "name,x,y,width,height,group\nmid,0,0,100,100,centre\n";
    std::fs::write(&l, std::iter::once(0xFEFF).chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect::<Vec<u8>>()).unwrap();
    let r = wavefront(&["edge", &p, &format!("regions {}, linear, mtf50 >= 0.18 cy/px", l.display()), "--to", to.to_str().unwrap()]);
    assert_ne!(r.code, 2, "{}{}", r.out, r.err);
    assert!(std::fs::read_to_string(&to).unwrap().contains(&quarter_report::sha256_file(&l).unwrap()));
}
