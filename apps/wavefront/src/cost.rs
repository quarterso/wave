//! `wave cost LIST.csv PRICES.csv, budget <= 500 EUR` (row 59): what the tolerances of a lens cost, and what a looser or a tighter one would.
//! `wave quote LENS.csv STEPS.csv, pieces 100` (row 137): the steps to make a lens (grind, polish, test, coat) with their prices, for a quote.
//!
//! Wave has no prices of its own: every number comes from the table that is typed in, with its source. A tolerance is bought at the cheapest grade that
//! is at least as tight. What the table does not hold has no price, and a sum without it is not judged.

use std::collections::BTreeMap;

use super::cmd::*;
use super::{fmt, reconcile, tab, unit, Outcome};

pub const HELP: &str = "\
wave cost: the price of the tolerances of a lens

usage:
  wave cost LIST.csv PRICES.csv [, budget <= 500 EUR] [--json]

LIST.csv is the list that wave tolerances writes. PRICES.csv has the heading kind,tolerance,unit,price_eur,source (or price_usd and so on), one row for
each grade: radius,0.2,%,40,quote 1234. The kinds are those of the list: radius, thickness, tilt, decenter, index, wedge. The price is for one such
tolerance on one piece.
Each tolerance is bought at the cheapest grade that is at least as tight. The answer has the price of each, what the next looser grade would save and
what the next tighter one would add, and the sum of all with every tolerance doubled and halved.
Not checked: a tolerance tighter than every grade of the table, or a price without a source. Tolerances in % and in mm are only compared where the
list has the nominal size.

exit codes: 0 done (and the budget holds), 2 a file or line that cannot be read, 3 over the budget, 5 not checked
";

pub const HELP_QUOTE: &str = "\
wave quote: the steps to make a lens, with their prices, for a quote

usage:
  wave quote LENS.csv STEPS.csv, pieces 100 [, budget <= 9000 EUR] [--to quote.csv] [--json]

LENS.csv is the prescription that wave rays reads. STEPS.csv has the heading step,for,setup_eur,piece_eur,source (or _usd and so on), one row for a step:
  grind,surface,120,14,quote 1234       for every glass surface; for can also be flat, curved, element, lens or the name of one surface
setup is paid once for each surface, element or lens that needs the step, piece for each of the pieces.
grind, polish, test and coat have to be there for every glass surface (coat,1,0,0,left bare says that surface 1 has no coating); what is missing, or has
no source, makes the quote Not checked. A flat or curved row, and one for a named surface, goes before surface for the same step.
--to writes the table: item, step, radius, semi diameter, glass, setup, piece, sum for all pieces, source.

exit codes: 0 done (and the budget holds), 2 a file or line that cannot be read, 3 over the budget, 5 not checked
";

/// The money word of a heading: "price_eur" gives "EUR".
fn money(path: &str, h: &str, before: &str) -> Result<String, String> {
    let m = h.strip_prefix(before).unwrap_or("");
    if m.len() == 3 && m.chars().all(|c| c.is_ascii_alphabetic()) {
        Ok(m.to_uppercase())
    } else {
        Err(format!("{path}: the column {before}... ends in the three letters of its money, such as {before}eur"))
    }
}

/// The one limit that both take.
fn budget(cells: &[String], money: &str) -> Result<(Option<Span>, Vec<String>), String> {
    let (mut found, mut rest) = (None, vec![]);
    for c in cells {
        if !c.contains("<=") && !c.contains(">=") {
            rest.push(c.clone());
            continue;
        }
        let l = span(c)?;
        if l.name != "budget" || l.lo.is_finite() || l.unit.to_uppercase() != money || found.replace(l).is_some() {
            return Err(format!("\"{c}\": write it once, as budget <= 500 {money}; the table is in {money}"));
        }
    }
    Ok((found, rest))
}

fn all_cells(cli: &Cli) -> Vec<String> {
    cli.lines.iter().flat_map(|l| cells(l)).map(String::from).collect()
}

struct Grade {
    /// In mm, degrees, % or no unit.
    size: f64,
    kind_of: String,
    text: String,
    price: f64,
    source: String,
}

/// A tolerance in the unit of its kind of size.
fn sized(v: f64, u: &str) -> Option<(f64, String)> {
    if u.is_empty() {
        return Some((v, String::new()));
    }
    unit(u).map(|(d, k)| (v * k, format!("{d:?}")))
}

/// Only an index has no unit by nature. A radius of 0.05 without one is 0.05 mm or 0.05 %, also when both files leave it out.
fn has_its_unit(kind: &str, kind_of: &str) -> bool {
    !kind_of.is_empty() || kind == "index"
}

/// The cheapest grade that is at least as tight as `size`.
fn buy(grades: &[Grade], size: f64) -> Option<&Grade> {
    grades.iter().filter(|g| Op::Le.holds(g.size, size)).min_by(|a, b| a.price.total_cmp(&b.price).then(b.size.total_cmp(&a.size)))
}

pub fn run(args: &[String]) -> Outcome {
    answered(HELP, args, work)
}

fn work(args: &[String]) -> Result<Outcome, String> {
    let cli = parse("cost", args, 2)?;
    let (list, prices) = (&cli.files[0], &cli.files[1]);
    let p = read_text(prices).and_then(|x| tab::read(prices, &x))?;
    if p.head.len() != 5 || p.head[..3] != ["kind", "tolerance", "unit"] || p.head[4] != "source" {
        return Err(format!("{prices}: the heading is kind,tolerance,unit,price_eur,source"));
    }
    let money = money(prices, &p.head[3], "price_")?;
    const KINDS: [&str; 6] = ["radius", "thickness", "tilt", "decenter", "index", "wedge"];
    let mut grades: BTreeMap<String, Vec<Grade>> = BTreeMap::new();
    for (n, r) in &p.rows {
        let kind = r[0].to_lowercase();
        let (v, price) = (tab::num(prices, *n, "tolerance", &r[1])?, tab::num(prices, *n, "price", &r[3])?);
        let got = sized(v, &r[2]).filter(|g| v > 0. && price >= 0. && KINDS.contains(&kind.as_str()) && has_its_unit(&kind, &g.1));
        let (size, kind_of) = got.ok_or_else(|| format!("{prices}: line {n}: a kind of {}, a tolerance above 0 with its unit, and a price of 0 or more", KINDS.join(", ")))?;
        let list = grades.entry(kind).or_default();
        if list.iter().any(|g| g.kind_of == kind_of && (g.size - size).abs() <= 1e-12 * size) {
            return Err(format!("{prices}: line {n}: this grade is there twice"));
        }
        list.push(Grade { size, kind_of, text: format!("{} {}", fmt(v), r[2]).trim().to_string(), price, source: r[4].clone() });
    }
    let t = read_text(list).and_then(|x| tab::read(list, &x))?;
    if t.head != ["item", "surfaces", "kind", "nominal", "nominal_unit", "tolerance", "tolerance_unit"] {
        return Err(format!("{list}: this is not a list that wave tolerances writes"));
    }
    if t.rows.is_empty() {
        return Err(format!("{list}: no tolerances"));
    }
    let (limit, rest) = budget(&all_cells(&cli), &money)?;
    if let Some(c) = rest.first() {
        return Err(format!("\"{c}\" is not read by cost; see: wave cost --help"));
    }
    let mut items = vec![];
    // As typed, doubled, halved. None: a tolerance has no price.
    let mut sums: [Option<f64>; 3] = [Some(0.); 3];
    let mut unsourced = false;
    for (n, r) in &t.rows {
        let v = tab::num(list, *n, "tolerance", &r[5])?;
        let what = format!("{} {}", r[0], r[2]);
        let (size, kind_of) = sized(v, &r[6]).filter(|g| v > 0. && has_its_unit(&r[2].to_lowercase(), &g.1)).ok_or_else(|| format!("{list}: line {n}: a tolerance above 0 with its unit"))?;
        let kind = r[2].to_lowercase();
        // Grades in the same kind of unit; a grade in % is turned into the length it means here, and the other way round.
        let nominal = r[3].parse::<f64>().ok().filter(|x| *x != 0. && r[4] == "mm").map(f64::abs);
        let fits: Vec<Grade> = grades.get(&kind).map_or(vec![], |g| {
            g.iter()
                .filter_map(|g| {
                    let size = if g.kind_of == kind_of {
                        g.size
                    } else {
                        match (g.kind_of.as_str(), kind_of.as_str(), nominal) {
                            ("Percent", "Length", Some(x)) => g.size / 100. * x,
                            ("Length", "Percent", Some(x)) => g.size / x * 100.,
                            _ => return None,
                        }
                    };
                    Some(Grade { size, kind_of: kind_of.clone(), text: g.text.clone(), price: g.price, source: g.source.clone() })
                })
                .collect()
        });
        for (s, k) in sums.iter_mut().zip([1., 2., 0.5]) {
            *s = s.zip(buy(&fits, size * k)).map(|(s, g)| s + g.price);
        }
        let asked = format!("{} {}", fmt(v), r[6]).trim().to_string();
        let Some(g) = buy(&fits, size) else {
            let why = if fits.is_empty() { "the table has no price for this kind and unit" } else { "it is tighter than every grade of the table" };
            items.push(Item::nc(&what, format!("{asked}: {why}")));
            continue;
        };
        unsourced |= g.source.is_empty();
        // The nearest grade that is looser and cheaper, and the nearest that is tighter.
        let looser = fits.iter().filter(|x| !Op::Le.holds(x.size, size) && x.price < g.price).min_by(|a, b| a.size.total_cmp(&b.size));
        let tighter = fits.iter().filter(|x| x.size < g.size * (1. - 1e-12)).max_by(|a, b| a.size.total_cmp(&b.size));
        let mut text = format!("{asked} costs {} {money} (grade {}, {})", fmt(g.price), g.text, if g.source.is_empty() { "no source" } else { &g.source });
        if let Some(l) = looser {
            text.push_str(&format!("; {} would save {}", l.text, fmt(g.price - l.price)));
        }
        if let Some(x) = tighter {
            text.push_str(&format!("; {} would add {}", x.text, fmt(x.price - g.price)));
        }
        items.push(Item::tagged("Cost", &what, V::Pass, text));
    }
    if unsourced {
        items.push(Item::nc("source of the prices", "a price that was used has no source".into()));
    }
    let show = |s: Option<f64>| s.map_or("no price for all".to_string(), |s| format!("{} {money}", fmt(s)));
    items.push(Item::tagged("Sum", "as typed", V::Pass, show(sums[0])));
    items.push(Item::tagged("Sum", "every tolerance doubled", V::Pass, show(sums[1])));
    items.push(Item::tagged("Sum", "every tolerance halved", V::Pass, show(sums[2])));
    if let Some(l) = limit {
        items.push(judge(&l, sums[0], !t.dropped && !p.dropped));
    }
    if t.dropped || p.dropped {
        items.push(lost("tolerances or prices"));
    }
    let mut notes = vec!["The prices are those of your table. Whether the lens still works with other tolerances: wave tolerate --help.".to_string()];
    // A tighter grade that is cheaper is a slip in the table more often than a bargain.
    for (kind, g) in &grades {
        if g.iter().any(|a| g.iter().any(|b| a.kind_of == b.kind_of && a.size < b.size && a.price < b.price)) {
            notes.push(format!("In the table a tighter {kind} is cheaper than a looser one; look at those rows."));
        }
    }
    Ok(finish(&format!("{} tolerances.", t.rows.len()), &notes, &items, cli.json))
}

fn judge(l: &Span, sum: Option<f64>, whole: bool) -> Item {
    match sum {
        // A sum with a part missing can only grow.
        None => Item::nc("budget", "not every part has a price".into()),
        Some(s) => match l.verdict(s, s) {
            V::Pass if !whole => Item::nc("budget", "a file may be cut".into()),
            v => Item::new("budget", v, format!("{} {} against {}", fmt(s), l.unit, l.show())),
        },
    }
}

const NEEDED: [&str; 4] = ["grind", "polish", "test", "coat"];

struct Step {
    name: String,
    whom: String,
    setup: f64,
    piece: f64,
    source: String,
}

pub fn run_quote(args: &[String]) -> Outcome {
    answered(HELP_QUOTE, args, work_quote)
}

fn work_quote(args: &[String]) -> Result<Outcome, String> {
    let (to, words) = take_to(args, ".csv")?;
    let cli = parse("quote", &words, 2)?;
    let lens = reconcile::read(&cli.files[0])?;
    let path = &cli.files[1];
    let t = read_text(path).and_then(|x| tab::read(path, &x))?;
    if t.head.len() != 5 || t.head[..2] != ["step", "for"] || t.head[4] != "source" {
        return Err(format!("{path}: the heading is step,for,setup_eur,piece_eur,source"));
    }
    let money = money(path, &t.head[2], "setup_")?;
    if self::money(path, &t.head[3], "piece_")? != money {
        return Err(format!("{path}: setup and piece are in different money"));
    }
    let mut steps: Vec<Step> = vec![];
    for (n, r) in &t.rows {
        let s = Step { name: r[0].to_lowercase(), whom: r[1].to_lowercase(), setup: tab::num(path, *n, "setup", &r[2])?, piece: tab::num(path, *n, "piece", &r[3])?, source: r[4].clone() };
        let known = ["surface", "flat", "curved", "element", "lens"].contains(&s.whom.as_str()) || lens.surfaces.iter().any(|x| x.name == s.whom);
        if s.name.is_empty() || !known || s.setup < 0. || s.piece < 0. {
            return Err(format!("{path}: line {n}: a step, whom it is for (surface, flat, curved, element, lens or a surface of the lens) and prices of 0 or more"));
        }
        if steps.iter().any(|x| x.name == s.name && x.whom == s.whom) {
            return Err(format!("{path}: line {n}: this step is there twice"));
        }
        steps.push(s);
    }
    let (limit, rest) = budget(&all_cells(&cli), &money)?;
    let [pieces] = rest.as_slice() else { return Err("write how many: pieces 100".into()) };
    let count = pieces.to_lowercase().strip_prefix("pieces ").and_then(|p| p.trim().parse::<u32>().ok()).filter(|p| *p > 0).ok_or_else(|| format!("\"{pieces}\": write it as pieces 100"))?;
    let pieces = f64::from(count);
    // A surface is made when there is glass on one side of it; between two glasses it is a cemented pair and both sides are made.
    let mirror = |g: &str| g == "MIRROR";
    let mut jobs: Vec<(String, usize, String)> = vec![];
    let mut elements: Vec<(String, usize)> = vec![];
    for (i, s) in lens.surfaces.iter().enumerate() {
        let before = if i == 0 { "AIR" } else { lens.surfaces[i - 1].glass.as_str() };
        if mirror(&s.glass) {
            jobs.push((format!("surface {}", s.name), i, "MIRROR".into()));
            continue;
        }
        let both = before != "AIR" && !mirror(before) && s.glass != "AIR";
        for g in [before, s.glass.as_str()] {
            if g != "AIR" && !mirror(g) {
                jobs.push((if both { format!("surface {} of the {g}", s.name) } else { format!("surface {}", s.name) }, i, g.to_string()));
            }
        }
        if s.glass != "AIR" {
            elements.push((format!("element {}", elements.len() + 1), i));
        }
    }
    if jobs.is_empty() {
        return Err(format!("{}: the lens has no glass", cli.files[0]));
    }
    let mut items = vec![];
    let mut out = format!("item,step,radius_mm,semi_diameter_mm,glass,setup_{0},piece_{0},sum_{0},source\n", money.to_lowercase());
    let (mut sum, mut missing, mut unsourced) = (0_f64, false, 0);
    let mut names: Vec<&str> = vec![];
    for s in &steps {
        if !names.contains(&s.name.as_str()) {
            names.push(&s.name);
        }
    }
    let mut put = |item: &str, i: Option<usize>, glass: &str, s: &Step| {
        let all = s.setup + s.piece * pieces;
        sum += all;
        unsourced += usize::from(s.source.is_empty());
        let size = |v: Option<f64>| v.map_or(String::new(), |v| if v.is_infinite() { "inf".into() } else { fmt(v) });
        let (r, semi) = i.map_or((String::new(), String::new()), |i| (size(lens.surfaces[i].values[0]), size(lens.surfaces[i].values[2])));
        out.push_str(&format!("{item},{},{r},{semi},{glass},{},{},{},{}\n", s.name, fmt(s.setup), fmt(s.piece), fmt(all), s.source));
        Item::tagged("Step", &format!("{item} {}", s.name), V::Pass, format!("setup {}, piece {}, {} {money} for all{}", fmt(s.setup), fmt(s.piece), fmt(all), if s.source.is_empty() { ", no source" } else { "" }))
    };
    for (item, i, glass) in &jobs {
        let surface = &lens.surfaces[*i];
        let shape = if surface.values[0].is_some_and(f64::is_infinite) { "flat" } else { "curved" };
        for name in names.iter().copied().chain(NEEDED.into_iter().filter(|n| !names.contains(n))) {
            // The nearest rule counts: this surface, then its shape, then every surface.
            let rule = [surface.name.as_str(), shape, "surface"].into_iter().find_map(|w| steps.iter().find(|s| s.name == name && s.whom == w));
            match rule {
                Some(s) => items.push(put(item, Some(*i), glass, s)),
                None if NEEDED.contains(&name) => {
                    missing = true;
                    items.push(Item::nc(&format!("{item} {name}"), "the table has no price for it".into()));
                }
                None => {}
            }
        }
    }
    for (item, i) in &elements {
        for s in steps.iter().filter(|s| s.whom == "element") {
            items.push(put(item, None, &lens.surfaces[*i].glass, s));
        }
    }
    for s in steps.iter().filter(|s| s.whom == "lens") {
        items.push(put("lens", None, "", s));
    }
    if unsourced > 0 {
        items.push(Item::nc("source of the prices", format!("{unsourced} prices that were used have no source")));
    }
    items.push(Item::tagged("Sum", "all pieces", V::Pass, format!("{} {money}{}, {} for a piece", fmt(sum), if missing { " and what has no price" } else { "" }, fmt(sum / pieces))));
    let cut = lens.dropped || t.dropped;
    if let Some(l) = limit {
        // What is missing only adds: a budget that is broken already stays broken.
        items.push(if missing && l.verdict(sum, sum) == V::Pass { judge(&l, None, true) } else { judge(&l, Some(sum), !cut) });
    }
    if cut {
        items.push(lost("surfaces or steps"));
    }
    let mut notes = vec!["The prices are those of your table. Material, scrap, transport and tax are only in it if the table has them.".to_string()];
    if let Some(p) = to {
        write_new(&p, &out)?;
        notes.push(format!("Written to {p}."));
    }
    Ok(finish(&format!("{count} pieces of a lens with {} glass surfaces and {} elements.", jobs.len(), elements.len()), &notes, &items, cli.json))
}
