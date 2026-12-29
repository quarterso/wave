//! One rule for a row that a comma may have split: 2,4 typed for 2.4 is two cells, and every cell behind it stands one column too
//! far to the right. The measured file, the tables (`tab`) and `compare` all ask here.
//!
//! A row is in doubt when two things hold. Something in it stands where it does not belong: a number in a column of words, a word
//! in a column of numbers, or anything behind the last column with a name. And the row makes sense when two cells beside each other
//! are read as one number and all cells behind them are moved back one place. The file cannot tell which of the two was meant, so
//! it is refused and the message says how to write each of them. A row that makes no sense moved back is read as it stands.

use super::{bright, norm, number_and_unit, unit};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Holds {
    /// Behind the last column that has a name.
    Nameless,
    /// The value of a measured file: a plain number, never blank.
    Value,
    Number,
    /// The frequency or the field of a measured file: a number, the name of a point, or nothing for a quantity that has none.
    Point,
    Unit,
    /// The quantity of a measured file: a word, never blank.
    Quantity,
    /// The name of a part or a row. Anything can stand there, and a number is as good as a word.
    Label,
    /// Words, or nothing.
    Text,
    /// The name of the column says nothing, and its cells are words, or it is empty but for one cell.
    Loose,
    /// The name of the column says nothing, and its cells are numbers.
    Filled,
}
use Holds::*;

/// A column with one of these in its name holds words.
const TEXT: [&str; 13] = ["note", "notes", "remark", "remarks", "comment", "comments", "maker", "manufacturer", "vendor", "supplier", "brand", "description", "operator"];

/// Units that `unit` does not know, in the name of a column or behind a number.
const MORE_UNITS: [&str; 20] = ["nm", "px", "e", "w", "mw", "uw", "hz", "khz", "mhz", "ghz", "db", "dbi", "dbuv/m", "ms", "k", "waves", "fringes", "eur", "usd", "pct"];

fn is_unit(u: &str) -> bool {
    unit(u).is_some() || MORE_UNITS.contains(&u.to_lowercase().as_str())
}

fn plain(c: &str) -> bool {
    c.parse::<f64>().is_ok()
}

/// A number, or a number with a unit that is known.
fn is_number(c: &str) -> bool {
    plain(c) || number_and_unit(c.strip_prefix("field ").unwrap_or(c)).is_some_and(|(_, u)| is_unit(&u))
}

/// Something that is no number, and no sign for a number that is missing.
fn is_word(c: &str) -> bool {
    !c.is_empty() && !is_number(c) && !["-", "--", "n/a", "na", "none"].contains(&c.to_lowercase().as_str())
}

/// Whether these two cells can be one number that a comma split: 2 and 4 of 2,4, or 1 and 234.5 of 1,234.5.
fn pair(a: &str, b: &str) -> bool {
    let digits = a.strip_prefix(['-', '+']).unwrap_or(a);
    if digits.is_empty() || !digits.bytes().all(|x| x.is_ascii_digit()) {
        return false;
    }
    let n = b.bytes().take_while(|x| x.is_ascii_digit()).count();
    let thousands = n == 3 && digits.len() <= 3 && !digits.starts_with('0');
    n > 0 && (thousands || !b[n..].starts_with('.')) && is_number(b)
}

/// What a column holds, by its name. None when the name does not say.
fn by_name(h: &str) -> Option<Holds> {
    let h = norm(h);
    let last = h.rsplit(' ').next().unwrap_or("").trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']'));
    Some(match h.as_str() {
        "value" => Value,
        "quantity" => Quantity,
        "frequency" | "field" => Point,
        "x" | "y" | "z" | "r" | "n" | "k" | "nd" | "vd" | "width" | "height" | "radius" | "thickness" | "wavelength" | "defocus" | "temperature" | "distance" | "angle" | "cost" | "price" | "density" | "conic" | "index" | "mtf" | "gain" | "power" | "intensity"
        | "signal" | "counts" | "count" | "sag" | "pixel" => Number,
        "id" | "item" | "name" | "surface" | "surfaces" | "step" | "part" | "part number" | "serial" | "serial number" | "sample" | "lot" | "batch" | "run" | "group" | "row" | "line" | "order" | "element" | "sensor" | "glass" | "material" | "lens" | "layer" => Label,
        "source" | "licence" | "license" | "kind" | "orientation" | "polarisation" | "polarization" | "eye" | "status" | "reason" | "stock" => Text,
        _ if last == "unit" => Unit,
        _ if is_unit(last) => Number,
        _ if h.split(' ').any(|w| TEXT.contains(&w)) => Text,
        _ => return None,
    })
}

/// What a column holds, by its cells. A number counts as one only in a row where no number can be split.
fn by_cells<S: AsRef<str>>(rows: &[(usize, Vec<S>)], paired: &[bool], k: usize) -> Holds {
    let (mut filled, mut number) = (0, false);
    for ((_, cells), split) in rows.iter().zip(paired) {
        let c = cells[k].as_ref();
        if is_word(c) {
            return Loose;
        }
        filled += usize::from(!c.is_empty());
        number |= !*split && is_number(c);
    }
    if number {
        Number
    } else if filled == 1 && rows.len() > 1 {
        Loose
    } else {
        Filled
    }
}

/// The first of the two cells that may be one number, when the row is in doubt.
fn split_at<S: AsRef<str>>(holds: &[Holds], cells: &[S]) -> Option<usize> {
    let n = holds.len();
    let at = |k: usize| cells.get(k).map_or("", |c| c.as_ref());
    let over = (0..n).any(|k| holds[k] == Nameless && !at(k).is_empty());
    // These have no frequency and no field.
    let placeless = holds.iter().position(|h| *h == Quantity).is_some_and(|q| {
        let q = norm(at(q));
        matches!(q.as_str(), "eye relief" | "eyebox width" | "eyebox height") || q.starts_with("tolerance ")
    });
    let misplaced = |k: usize| {
        let c = at(k);
        match holds[k] {
            Nameless => !c.is_empty(),
            Unit | Quantity | Text | Loose => is_number(c),
            Point => placeless && is_number(c),
            Number | Value => is_word(c),
            Label | Filled => false,
        }
    };
    // Whether the cell behind column k makes sense in it.
    let fits = |k: usize| {
        let (old, new) = (at(k), at(k + 1));
        // Moved back, a number would be gone from its column: 2048 and 1536 are a width and a height. With a cell behind the last
        // column that has a name, the empty one can be an empty one that was moved.
        let blank = new.is_empty() && (!is_number(old) || (over && holds.get(k + 1).is_some_and(|h| *h != Nameless)));
        match holds[k] {
            Value => plain(new),
            Quantity => is_word(new),
            Unit => !plain(new),
            Point => is_number(new) || bright::label(new).is_some() || blank || (placeless && new.is_empty()),
            Number => is_number(new) || blank,
            Filled => is_number(new) || blank || (over && !new.is_empty()),
            Nameless | Label | Text | Loose => true,
        }
    };
    (0..n.saturating_sub(1)).rev().find(|&i| {
        let can = match holds[i] {
            Value | Number | Filled | Loose => plain(at(i + 1)),
            Point => true,
            _ => false,
        };
        can && pair(at(i), at(i + 1)) && (i + 1..n).any(&misplaced) && (i + 1..n).all(&fits)
    })
}

/// Refuses a table with a row that a comma may have split. `rows` have the number of their line, and as many cells as `head`.
pub(super) fn refuse<S: AsRef<str>>(head: &[String], rows: &[(usize, Vec<S>)]) -> Result<(), String> {
    // A first column with no name is an index, as pandas writes one: a shift to the right never fills it.
    for (n, cells) in rows {
        if head.iter().zip(cells).skip(1).any(|(h, c)| h.is_empty() && plain(c.as_ref())) {
            return Err(format!("line {n} has a number in a column with no name (a decimal comma splits a number in two). Write a point, or give the column a name in the first line"));
        }
    }
    let paired: Vec<bool> = rows.iter().map(|(_, c)| c.windows(2).any(|w| pair(w[0].as_ref(), w[1].as_ref()))).collect();
    if !paired.contains(&true) {
        return Ok(());
    }
    let named = head.len() - head.iter().rev().take_while(|h| h.is_empty()).count();
    let holds: Vec<Holds> = (0..head.len())
        .map(|k| match head[k].is_empty() {
            true if k == 0 => Label,
            true if k >= named => Nameless,
            true => Loose,
            false => by_name(&head[k]).unwrap_or_else(|| by_cells(rows, &paired, k)),
        })
        .collect();
    for ((n, cells), _) in rows.iter().zip(&paired).filter(|r| *r.1) {
        if let Some(i) = split_at(&holds, cells) {
            let (a, b) = (cells[i].as_ref(), cells[i + 1].as_ref());
            let one = if b.find('.') == Some(3) { format!("{a}{b}") } else { format!("{a}.{b}") };
            return Err(format!("line {n} has {a} and {b} beside each other, and they may be one number that a comma split (a decimal comma). In a text editor, write {one} if they are one number, or {a}.0 for the first if they are two"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    /// The answer for a text with a header, all rows as wide as it.
    fn asked(text: &str) -> Result<(), String> {
        let mut lines = text.lines().map(|l| l.split(',').map(String::from).collect::<Vec<_>>());
        let head = lines.next().unwrap();
        let rows: Vec<(usize, Vec<String>)> = lines.enumerate().map(|(i, c)| (i + 2, c)).collect();
        assert!(rows.iter().all(|r| r.1.len() == head.len()), "{text}");
        super::refuse(&head, &rows)
    }

    #[test]
    fn a_row_that_makes_sense_moved_back_is_refused() {
        for (text, one, two) in [
            // The second half is in an empty column of words, with a widened header and without.
            ("quantity,field,unit,value,note,\neye relief,,mm,13,,ask Ana\ndistortion,1.0,%,2,4,", "2.4", "2.0"),
            ("quantity,field,unit,value,note\ndistortion,1.0,%,2,4", "2.4", "2.0"),
            ("sensor,pixel_um,diagonal_mm,qe_percent,read_noise_e,maker,\nIMX1,3.45,11.1,72,2,5,\nIMX2,3.45,11.1,72,1.9,Sony,old stock", "2.5", "2.0"),
            ("sensor,read_noise_e,maker,\nIMX1,2,5,Sony", "2.5", "2.0"),
            // The name of the column says nothing, but its cells do.
            ("sensor,read_noise_e,zulieferer\nIMX1,2,5\nIMX2,1.9,Sony", "2.5", "2.0"),
            ("sensor,read_noise_e,zulieferer\nIMX1,2,5\nIMX2,1.9,", "2.5", "2.0"),
            // The cost was blank, and so the maker looks blank.
            ("sensor,read_noise_e,cost_eur,maker,\nIMX1,2,5,,Sony", "2.5", "2.0"),
            // The field is split, the unit has a number, and an eye relief has no field.
            ("quantity,unit,value,field,note\ndistortion,%,1.4,0,7", "0.7", "0.0"),
            ("quantity,unit,value,field,\ndistortion,%,1.4,0,7 deg", "0.7 deg", "0.0"),
            ("quantity,value,unit\nmtf,0,9", "0.9", "0.0"),
            ("quantity,unit,value,field\neye relief,mm,13,5", "13.5", "13.0"),
            // A comma for thousands.
            ("quantity,unit,value,note\ntolerance a,um,1,234.5", "1234.5", "1.0"),
        ] {
            let e = asked(text).expect_err(text);
            assert!(e.contains("decimal comma") && e.contains(&format!("write {one} if")) && e.contains(&format!("or {two} for")), "{text}: {e}");
        }
        // The way out for two numbers.
        assert_eq!(asked("quantity,field,unit,value,note,\ndistortion,1.0,%,2.0,4,"), Ok(()));
        assert_eq!(asked("sensor,read_noise_e,maker,\nIMX1,2.0,5,Sony"), Ok(()));
    }

    #[test]
    fn a_number_in_a_column_with_no_name_is_refused() {
        for text in ["quantity,unit,value,\ntolerance a,um,1,234.5", "quantity,unit,value,\ntolerance a,um,1.4,7", "quantity,value,,unit\ntolerance a,1,234.5,um"] {
            assert!(asked(text).is_err_and(|e| e.contains("no name") && e.contains("decimal comma")), "{text}");
        }
        // The index of a table from pandas.
        assert_eq!(asked(",name,cost\n0,A,2\n1,B,3"), Ok(()));
    }

    #[test]
    fn a_row_that_makes_no_sense_moved_back_is_read() {
        for text in [
            "quantity,frequency,field,value,unit,\nrelative illumination,,0,100,%,centre\nrelative illumination,,1,41,%,corner",
            "sensor,pixel_um,diagonal_mm,qe_percent,read_noise_e,width_px,height_px,\nIMX1,3.45,11.1,72,1.5,2048,1536,in stock",
            "sensor,pixel_um,diagonal_mm,qe_percent,read_noise_e,width_px,height_px,,\nIMX1,3.45,11.1,72,1.5,2048,1536,,in stock",
            ",sensor,pixel_um,diagonal_mm,qe_percent,read_noise_e,width_px,height_px\n0,IMX1,3.45,11.1,72,1.5,2048,1536",
            // Whole numbers side by side, with nothing where it does not belong.
            "name,x,y,width,height,group\nC,0,0,100,100,centre\nK,100,0,100,100,corner",
            "name,x,y,width,height,group\nC,0,0,100,100,1\nK,100,0,100,100,",
            "x_mm,y_mm,sag\n1,2,3\n1,3,\n2,3,4",
            "material,wavelength_nm,n,k,source,licence\nX,550,2,0,table 3,CC",
            "quantity,field,unit,value,part\ndistortion,1.0,%,2,17",
            "quantity,field,unit,value,wavelength\ndistortion,1.0,%,2,550",
            "quantity,frequency,field,value,unit\nstrehl ratio,,0,1,",
            "quantity,field,unit,value,note\ndistortion,1.0,%,2,bench 4",
            "quantity,field,unit,value,note\ndistortion,1.0,%,1.4,4",
        ] {
            assert_eq!(asked(text), Ok(()), "{text}");
        }
    }
}
