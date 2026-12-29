//! `wave glare veiling, spot 0.8 cd/m2, field 500 cd/m2, dark 0.1 cd/m2, veiling glare index <= 1 %` (row 61, the second half):
//! the veiling glare index from two readings of a luminance meter, and the dark reading.
//!
//! DEFINITION, printed in every answer: veiling glare index = (spot - dark) / (field - dark), where `field` is the reading of the bright field,
//! `spot` the reading of the black spot placed in that field (its image seen through the lens), and `dark` the reading with no light. The meter must
//! be linear, and the dark reading is taken away from both. A person who works to a standard with another definition has to compare it with this one.
//! The three readings are typed in ONE unit (cd/m2, nit, lux, counts: anything linear); a mixed unit is refused, never converted.
//! `reading error 2 %` (relative, on each of the three readings) or `reading error 0.01 cd/m2` (absolute, the unit of the readings) makes a bracket:
//! the highest index is (spot + e - (dark - e)) / ((field - e) - (dark + e)) and the lowest the other way round. `<=` is PASS only when the
//! highest is within the limit, FAIL only when the lowest is beyond it, and Not checked between. Without an error typed the readings stand as they are.
//! Refused (exit 2): a reading that is not a number, a negative one, a field not above the dark reading, a spot above the field, a limit that is not
//! `veiling glare index <= N %`. NOT CHECKED: a spot reading at or below the dark reading (the index is below what the meter can tell; it is never 0 %),
//! and a bright field that the error leaves no larger than the dark reading.

use super::cmd::*;
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave glare veiling: the veiling glare index from two readings of a luminance meter

usage:
  wave glare veiling, spot 0.8 cd/m2, field 500 cd/m2, dark 0.1 cd/m2, veiling glare index <= 1 % [, reading error 2 %] [--json]

veiling glare index = (spot - dark) / (field - dark), where
  field   the reading of the bright field (a lit surface seen through the lens)
  spot    the reading of the black spot in that field, its image in the picture of the lens
  dark    the reading with no light on the meter, which is taken away from both
All three are typed, in one unit that you write (cd/m2, nit, lux or counts): the meter must be linear. A mixed unit is refused. A dark reading of 0 is
written 0 cd/m2. The limit is veiling glare index <= 1 % (or a fraction). reading error 2 % (each reading may be 2 % off) or reading error 0.01 cd/m2
gives the lowest and the highest index; the limit holds only when the highest is within it, fails only when the lowest is beyond it, and is Not checked
between. A spot reading at or below the dark reading is Not checked (the glare is under what the meter can tell, and is never read as 0 %). A field not
above the dark reading, a spot above the field, a negative reading or a missing unit is refused. A curve of point source transmittance is the other
half of this command: wave glare CURVE.csv, pst <= 1e-6, at 30 deg.
The definition above is the one used; compare it with the one your standard gives before you quote the number.

exit codes: 0 held, 2 a line that cannot be read, 3 the limit fails, 5 not checked
";

fn unit_key(u: &str) -> String {
    let t: String = u.to_lowercase().split_whitespace().collect();
    match t.as_str() {
        "cd/m^2" | "cd/m²" | "nit" | "nits" | "cd/m2" => "cd/m2".into(),
        "lx" | "lux" => "lux".into(),
        _ => t,
    }
}

fn sig(v: f64) -> String {
    if v == 0. || v.abs() >= 0.0005 {
        d3(v)
    } else {
        format!("{v:.2e}")
    }
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("glare veiling", args, 0) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.len() != 1 {
        return bad("glare veiling needs one line of inputs; see: wave glare --help");
    }
    let (mut spot, mut field, mut dark): (Option<(f64, String)>, Option<(f64, String)>, Option<(f64, String)>) = (None, None, None);
    let (mut lim, mut err): (Option<f64>, Option<(f64, bool, String)>) = (None, None);
    for c in cells(&cli.lines[0]) {
        let low = c.to_lowercase();
        let r: Result<(), String> = (|| {
            let reading = |word: &str, slot: &mut Option<(f64, String)>| -> Result<(), String> {
                let (v, u) = number_and_unit(c.get(word.len()..).unwrap_or("")).ok_or_else(|| format!("\"{c}\": {word} needs a number and its unit, such as {word} 0.8 cd/m2"))?;
                if u.is_empty() {
                    return Err(format!("\"{c}\": the unit of the reading is asked for, never guessed: {word} 0.8 cd/m2"));
                }
                if v < 0. {
                    return Err(format!("\"{c}\": a reading is 0 or more (the dark reading is taken away apart)"));
                }
                if slot.replace((v, unit_key(&u))).is_some() {
                    return Err(format!("{word} is given twice"));
                }
                Ok(())
            };
            if low.starts_with("spot") {
                reading("spot", &mut spot)
            } else if low.starts_with("field") {
                reading("field", &mut field)
            } else if low.starts_with("dark") {
                reading("dark", &mut dark)
            } else if low.starts_with("veiling glare") {
                let l = limit(c)?;
                if l.name != "veiling glare index" && l.name != "veiling glare" {
                    return Err(format!("\"{c}\": the limit is written veiling glare index <= 1 %"));
                }
                if l.op != Op::Le {
                    return Err(format!("\"{c}\": a veiling glare index takes <= (less is better): veiling glare index <= 1 %"));
                }
                let v = match l.unit.to_lowercase().as_str() {
                    "%" => l.value / 100.,
                    "fraction" => l.value,
                    _ => return Err(format!("\"{c}\": the limit needs its unit, % or fraction")),
                };
                if !(0. ..=1.).contains(&v) {
                    return Err(format!("\"{c}\": a veiling glare index is from 0 to 100 %"));
                }
                if lim.replace(v).is_some() {
                    return Err("two limits in one line".into());
                }
                Ok(())
            } else if low.starts_with("reading error") {
                let (v, u) = number_and_unit(&c["reading error".len()..]).ok_or_else(|| format!("\"{c}\": reading error needs a number and its unit: reading error 2 %"))?;
                if !(v > 0.) {
                    return Err(format!("\"{c}\": the reading error is above 0 (leave it out for none)"));
                }
                let (rel, key) = if u == "%" { (true, String::new()) } else if u.is_empty() { return Err(format!("\"{c}\": the reading error needs its unit: % or the unit of the readings")) } else { (false, unit_key(&u)) };
                if rel && v >= 100. {
                    return Err(format!("\"{c}\": a relative reading error is under 100 %"));
                }
                if err.replace((v, rel, key)).is_some() {
                    return Err("reading error is given twice".into());
                }
                Ok(())
            } else {
                Err(format!("\"{c}\" is not an input of glare veiling: spot, field, dark, veiling glare index <= .., reading error"))
            }
        })();
        if let Err(e) = r {
            return bad(&e);
        }
    }
    let (Some((s, us)), Some((f, uf)), Some((d, ud))) = (spot, field, dark) else { return bad("glare veiling needs spot, field and dark readings, each with its unit: nothing is assumed (a dark reading of 0 is written dark 0 cd/m2)") };
    let Some(lim) = lim else { return bad("glare veiling needs a limit: veiling glare index <= 1 %. It is never assumed") };
    if us != uf || uf != ud {
        return bad(&format!("the three readings are in different units ({us}, {uf}, {ud}): write them in one unit; nothing is converted"));
    }
    if !(f > d) {
        return bad("the field reading is not above the dark reading: there is no bright field to compare with");
    }
    if s > f {
        return bad("the spot reading is above the field reading: a black spot is not brighter than its field. Check the two readings");
    }
    let e_abs = match &err {
        None => 0.,
        Some((v, true, _)) => v / 100.,
        Some((v, false, k)) => {
            if *k != us {
                return bad(&format!("the reading error is in {k} and the readings in {us}: use the same unit, or %"));
            }
            *v
        }
    };
    // For a relative error each reading has its own size; for an absolute error it is one number.
    let rel = matches!(err, Some((_, true, _)));
    let bound = |x: f64| if rel { x * e_abs } else { e_abs };
    let (hi_num, lo_den) = ((s + bound(s)) - (d - bound(d)), (f - bound(f)) - (d + bound(d)));
    let (lo_num, hi_den) = ((s - bound(s)) - (d + bound(d)), (f + bound(f)) - (d - bound(d)));
    let index = (s - d) / (f - d);
    let pct = |v: f64| format!("{} %", sig(v * 100.));
    let u = &us;
    let mut items = vec![
        Item::tagged("INFO", "definition", V::Pass, "veiling glare index = (spot - dark) / (field - dark): the black spot in the bright field and the field itself, each less the dark reading; the meter must be linear".to_string()),
        Item::tagged("INFO", "readings", V::Pass, format!("spot {} {u}, field {} {u}, dark {} {u}{}", fmt(s), fmt(f), fmt(d), match &err { None => "; no reading error typed, the readings stand as they are".to_string(), Some((v, true, _)) => format!("; each reading may be {} % off", fmt(*v)), Some((v, false, _)) => format!("; each reading may be {} {u} off", fmt(*v)) })),
    ];
    let what = format!("veiling glare index <= {}", pct(lim));
    if !(s > d) {
        items.push(Item::tagged("INFO", "index", V::Pass, format!("spot {} {u} is {} the dark reading {} {u}", fmt(s), if s == d { "equal to" } else { "below" }, fmt(d))));
        items.push(Item::nc(&what, "the spot reading is not above the dark reading: the glare is under what this meter can tell, so the index is not 0 % but unknown. Read the spot with a longer exposure or a more sensitive range".into()));
        return finish("wave glare veiling: veiling glare index from two readings", &[], &items, cli.json);
    }
    items.push(Item::tagged("INFO", "index", V::Pass, format!("({} - {}) / ({} - {}) = {} / {} = {}", fmt(s), fmt(d), fmt(f), fmt(d), fmt(s - d), fmt(f - d), pct(index))));
    if err.is_some() {
        if !(lo_den > 0. && hi_den > 0.) {
            items.push(Item::nc(&what, format!("with the reading error the field is not above the dark reading (field least {} {u}, dark most {} {u}): the index has no bound", fmt(f - bound(f)), fmt(d + bound(d)))));
            return finish("wave glare veiling: veiling glare index from two readings", &[], &items, cli.json);
        }
        let (hi, lo) = (hi_num / lo_den, (lo_num / hi_den).max(0.));
        items.push(Item::tagged("INFO", "bracket", V::Pass, format!("the index lies between {} and {} for the typed reading error", pct(lo), pct(hi))));
        if Op::Le.holds(hi, lim) {
            items.push(Item::new(&what, V::Pass, format!("highest {} (margin {}); index {}", pct(hi), pct(lim - hi), pct(index))));
        } else if !Op::Le.holds(lo, lim) {
            items.push(Item::new(&what, V::Fail, format!("lowest {} (margin {}); index {}", pct(lo), pct(lim - lo), pct(index))));
        } else {
            items.push(Item::nc(&what, format!("the limit lies inside the bracket {} to {}: the reading error is too large to tell", pct(lo), pct(hi))));
        }
    } else if Op::Le.holds(index, lim) {
        items.push(Item::new(&what, V::Pass, format!("{} (margin {})", pct(index), pct(lim - index))));
    } else {
        items.push(Item::new(&what, V::Fail, format!("{} (margin {})", pct(index), pct(lim - index))));
    }
    let notes = vec!["a ratio of two readings: it is not worked out from a lens, and it is not a point source transmittance (wave glare CURVE.csv, pst <= ..)".to_string()];
    finish("wave glare veiling: veiling glare index from two readings", &notes, &items, cli.json)
}
