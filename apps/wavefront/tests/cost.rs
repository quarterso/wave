//! Rows 59 and 137: the price of tolerances and the steps of a quote, through the real program. All prices are made up.

mod common;
use common::{wavefront, Dir};

const LIST: &str = "item,surfaces,kind,nominal,nominal_unit,tolerance,tolerance_unit\n1,1,radius,50,mm,0.1,mm\n1,1,thickness,4,mm,0.05,mm\nE1,1-2,tilt,0,arcmin,2,arcmin\n";
const PRICES: &str = "kind,tolerance,unit,price_eur,source\nradius,0.5,%,20,quote 7\nradius,0.2,%,35,quote 7\nradius,0.1,%,80,quote 7\nthickness,0.1,mm,5,quote 7\nthickness,0.05,mm,9,quote 7\nthickness,20,um,30,quote 7\ntilt,3,arcmin,12,quote 7\ntilt,60,arcsec,25,quote 7\n";

// By hand: 0.1 mm of 50 mm is 0.2 %: 35. A thickness of 0.05 mm: 9. A tilt of 2 arcmin needs the grade of 1 arcmin: 25. In all 69 EUR.
// Doubled (0.4 %, 0.1 mm, 4 arcmin): 35 + 5 + 12 = 52. Halved (0.1 %, 0.025 mm, 1 arcmin): 80 + 30 + 25 = 135.
#[test]
fn row_59_the_cost_of_tolerances() {
    let d = Dir::new("j59");
    let (list, prices) = (d.file("list.csv", LIST), d.file("prices.csv", PRICES));
    let r = wavefront(&["cost", &list, &prices, "budget <= 70 EUR"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("Cost 1 radius").contains("costs 35 EUR") && r.line("Cost 1 radius").contains("0.5 % would save 15; 0.1 % would add 45"), "{}", r.out);
    assert!(r.line("Cost E1 tilt").contains("costs 25 EUR") && r.line("Cost E1 tilt").contains("3 arcmin would save 13"), "{}", r.out);
    assert!(r.line("Sum as typed").contains("69 EUR") && r.line("doubled").contains("52 EUR") && r.line("halved").contains("135 EUR"), "{}", r.out);
    assert_eq!(wavefront(&["cost", &list, &prices, "budget <= 68 EUR"]).code, 3);
    // Tighter than the table goes: no price is made up, and the budget is not judged.
    let tight = d.file("tight.csv", &LIST.replace("0.1,mm\n", "0.01,mm\n"));
    let r = wavefront(&["cost", &tight, &prices, "budget <= 1000 EUR"]);
    assert!(r.code == 5 && r.line("Not checked 1 radius").contains("tighter than every grade") && r.out.contains("Not checked budget"), "{}{}", r.out, r.err);
    // A price without a source, and a budget in other money.
    let bare = d.file("bare.csv", &PRICES.replace("0.2,%,35,quote 7", "0.2,%,35,"));
    assert_eq!(wavefront(&["cost", &list, &bare, "budget <= 70 EUR"]).code, 5);
    assert_eq!(wavefront(&["cost", &list, &prices, "budget <= 70 USD"]).code, 2);
    // Every list that Wave writes can be priced.
    let lens = d.file("lens.csv", "surface,radius_mm,thickness_mm,glass\n1,50,4,N-BK7\n2,inf,46,air\n");
    let made = d.0.join("made.csv").to_string_lossy().into_owned();
    let r = wavefront(&["tolerances", &lens, "radius 0.2 %, thickness 0.05 mm, tilt 2 arcmin, decenter none, index none, wedge none", "--to", &made]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(wavefront(&["cost", &made, &prices]).line("Sum as typed").contains("69 EUR"));
}

const LENS: &str = "surface,radius_mm,thickness_mm,glass,semi_diameter_mm\n1,50,4,N-BK7,6\n2,inf,46,air,6\n";
const STEPS: &str = "step,for,setup_eur,piece_eur,source\ngrind,curved,100,10,quote 7\ngrind,flat,50,4,quote 7\npolish,surface,80,12,quote 7\ntest,surface,20,3,quote 7\ncoat,surface,200,2,quote 7\ncoat,2,0,0,left bare\ncentre,element,30,5,quote 7\npack,lens,0,1,quote 7\n";

// By hand for 100 pieces. Surface 1: 100 + 1000, 80 + 1200, 20 + 300, 200 + 200 = 3100. Surface 2: 50 + 400, 1280, 320, 0 = 2050.
// Centring 30 + 500, packing 100: in all 5780 EUR, 57.8 for a piece.
#[test]
fn row_137_the_steps_and_prices_of_a_fabrication_quote() {
    let d = Dir::new("j137");
    let (lens, steps) = (d.file("lens.csv", LENS), d.file("steps.csv", STEPS));
    let to = d.0.join("quote.csv").to_string_lossy().into_owned();
    let r = wavefront(&["quote", &lens, &steps, "pieces 100, budget <= 5800 EUR", "--to", &to]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("Sum all pieces").contains("5780 EUR, 57.8 for a piece"), "{}", r.out);
    let table = std::fs::read_to_string(&to).unwrap();
    assert_eq!(table.lines().count(), 11, "{table}");
    assert!(table.contains("surface 1,grind,50,6,N-BK7,100,10,1100,quote 7\n") && table.contains("surface 2,grind,inf,6,N-BK7,50,4,450,quote 7\n") && table.contains("surface 2,coat,inf,6,N-BK7,0,0,0,left bare\n"), "{table}");
    assert_eq!(wavefront(&["quote", &lens, &steps, "pieces 100, budget <= 5700 EUR"]).code, 3);
    // A step without a price: the quote is open, and the budget gives no PASS. One that is broken without it stays broken.
    let open = d.file("open.csv", &STEPS.replace("test,surface,20,3,quote 7\n", ""));
    let r = wavefront(&["quote", &lens, &open, "pieces 100, budget <= 9000 EUR"]);
    assert!(r.code == 5 && r.out.contains("Not checked surface 1 test") && r.out.contains("Not checked budget"), "{}{}", r.out, r.err);
    assert_eq!(wavefront(&["quote", &lens, &open, "pieces 100, budget <= 5000 EUR"]).code, 3);
    let bare = d.file("bare.csv", &STEPS.replace("pack,lens,0,1,quote 7", "pack,lens,0,1,"));
    assert_eq!(wavefront(&["quote", &lens, &bare, "pieces 100"]).code, 5);
    // A cemented surface is made twice, once on each glass.
    let pair = d.file("pair.csv", "surface,radius_mm,thickness_mm,glass,semi_diameter_mm\n1,50,4,N-BK7,6\n2,-50,2,N-SF5,6\n3,-200,46,air,6\n");
    let r = wavefront(&["quote", &pair, &d.file("s.csv", &STEPS.replace("coat,2,0,0,left bare\n", "")), "pieces 1"]);
    assert!(r.code == 0 && r.out.contains("4 glass surfaces and 2 elements") && r.out.contains("surface 2 of the N-SF5 polish"), "{}{}", r.out, r.err);
    assert_eq!(wavefront(&["quote", &lens, &steps]).code, 2);
    assert_eq!(wavefront(&["quote", &lens, &d.file("w.csv", &STEPS.replace("coat,2,", "coat,9,")), "pieces 1"]).code, 2);
}

// A radius tolerance of 0.05 without a unit in the list, and a grade of 0.05 without one in the prices: 0.05 mm of 50 mm is 0.1 %, so the two
// can be twice one another, and they were bought as one size: 10 EUR held a budget of 20. An index has no unit, and is still bought.
#[test]
fn a_tolerance_without_a_unit_in_both_files_is_not_priced() {
    let d = Dir::new("j59b");
    let go = |list: &str, prices: &str| {
        let l = d.file("list.csv", &format!("item,surfaces,kind,nominal,nominal_unit,tolerance,tolerance_unit\n{list}"));
        let p = d.file("prices.csv", &format!("kind,tolerance,unit,price_eur,source\n{prices}"));
        wavefront(&["cost", &l, &p, "budget <= 20 EUR"])
    };
    let r = go("1,1,radius,50,mm,0.05,\n", "radius,0.05,,10,quote 7\n");
    assert!(r.code == 2 && r.out.is_empty() && r.err.contains("with its unit"), "{}{}", r.out, r.err);
    let r = go("1,1,radius,50,mm,0.05,\n", "radius,0.05,mm,10,quote 7\n");
    assert!(r.code == 2 && r.err.contains("with its unit"), "{}{}", r.out, r.err);
    assert_eq!(go("1,1,radius,50,mm,0.05,mm\n", "radius,0.05,mm,10,quote 7\n").code, 0);
    assert_eq!(go("E1,1-2,index,1.5168,,0.001,\n", "index,0.001,,10,quote 7\n").code, 0);
}
