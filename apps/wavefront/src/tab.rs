//! A small CSV reader for the commands of round 5 (emissions, coating, nyquist, dispersion, layer, grating, extinction, linewidth).
//! The first line is a heading and is never a row of numbers; a row with another number of cells than the heading refuses the file
//! (a decimal comma makes one more cell); a last line with no line end is left out and the caller is told (`dropped`).

pub struct Table {
    pub head: Vec<String>,
    /// The line number in the file, and the cells.
    pub rows: Vec<(usize, Vec<String>)>,
    pub dropped: bool,
}

pub fn read(name: &str, text: &str) -> Result<Table, String> {
    let whole = text.ends_with('\n');
    let phys: Vec<&str> = text.trim_start_matches('\u{feff}').lines().collect();
    let mut head: Option<Vec<String>> = None;
    let mut rows: Vec<(usize, Vec<String>)> = vec![];
    let mut dropped = false;
    for (i, line) in phys.iter().enumerate() {
        let n = i + 1;
        let t = line.trim();
        if super::is_comment(t) || super::cleared(text, n, t) {
            continue;
        }
        let mut cs: Vec<String> = t.split(',').map(|c| c.trim().to_string()).collect();
        if head.is_none() {
            if cs.iter().any(|c| c.parse::<f64>().is_ok()) {
                return Err(format!("{name}: line {n}: the first line must be a heading with the names of the columns, and it holds a number"));
            }
            head = Some(cs.iter().map(|c| c.to_lowercase()).collect());
            continue;
        }
        if i + 1 == phys.len() && !whole {
            dropped = true;
            continue;
        }
        let h = head.as_ref().expect("heading read");
        // A row may stop before the columns at the end that have no name.
        let named = h.len() - h.iter().rev().take_while(|c| c.is_empty()).count();
        if cs.len() >= named && cs.len() < h.len() {
            cs.resize(h.len(), String::new());
        }
        if cs.len() != h.len() {
            return Err(format!("{name}: line {n} has {} cells, the heading has {} (a decimal comma splits a number in two)", cs.len(), h.len()));
        }
        rows.push((n, cs));
    }
    let Some(mut head) = head else { return Err(format!("{name}: no heading line")) };
    super::shift::refuse(&head, &rows).map_err(|e| format!("{name}: {e}"))?;
    // Excel's padding: columns at the end with no name and nothing in any row. With text in one row it is a column.
    while head.last().is_some_and(|c| c.is_empty()) && rows.iter().all(|r| r.1.last().is_some_and(|c| c.is_empty())) {
        head.pop();
        rows.iter_mut().for_each(|r| _ = r.1.pop());
    }
    Ok(Table { head, rows, dropped })
}

/// The first column whose heading begins with `prefix`.
pub fn find(head: &[String], prefix: &str) -> Option<usize> {
    head.iter().position(|h| h.starts_with(prefix))
}

/// What stands after the name in a heading: `frequency_mhz` gives `mhz`.
pub fn unit_of(h: &str, prefix: &str) -> String {
    h[prefix.len()..].trim_matches(|c: char| c == '_' || c == ' ' || c == '(' || c == ')').to_string()
}

/// A number from a cell. A blank is never 0; NaN, inf and a word are refused with their line.
pub fn num(name: &str, n: usize, what: &str, c: &str) -> Result<f64, String> {
    if c.is_empty() {
        return Err(format!("{name}: line {n}: the {what} is blank; a blank is never read as 0"));
    }
    c.parse::<f64>().ok().filter(|v| v.is_finite() && v.abs() < 1e15).ok_or_else(|| format!("{name}: line {n}: \"{c}\" is not a number ({what})"))
}

/// Checks that the heading holds these column prefixes and no other column.
pub fn only(name: &str, head: &[String], allowed: &[&str]) -> Result<(), String> {
    for h in head {
        if h.is_empty() {
            return Err(format!("{name}: a column has no name in the heading, and this command does not read it. Take that column out"));
        }
        if !allowed.iter().any(|a| h.starts_with(a)) {
            return Err(format!("{name}: the column \"{h}\" is not one that this command reads ({}); nothing is skipped in silence", allowed.join(", ")));
        }
    }
    for (k, h) in head.iter().enumerate() {
        if head[..k].iter().any(|g| g == h) {
            return Err(format!("{name}: the column \"{h}\" stands twice"));
        }
    }
    Ok(())
}

/// A column that must be there.
pub fn need(name: &str, head: &[String], prefix: &str, hint: &str) -> Result<usize, String> {
    find(head, prefix).ok_or_else(|| format!("{name}: the heading has no {prefix} column ({hint})"))
}

pub fn median(v: &mut Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    if v.is_empty() {
        0.
    } else {
        v[v.len() / 2]
    }
}

#[cfg(test)]
mod tests {
    /// A table saved by Excel may have commas at the end of every row, and rows of commas alone.
    #[test]
    fn the_padding_of_excel_is_no_column_and_no_row() {
        let t = super::read("t.csv", "angle_deg,power_mw,,\n,,,\n0,5,,\n15,4.7\n,,,\n").unwrap();
        assert_eq!((t.head.len(), t.rows.len(), t.dropped), (2, 2, false));
        // Commas at the very end with no line end may be the start of a row that was cut off.
        assert!(super::read("t.csv", "angle_deg,power_mw\n0,5\n,").unwrap().dropped);
    }

    /// A column with no name stays a column while a row has something in it, and a decimal comma still splits a number.
    #[test]
    fn a_column_with_no_name_and_a_note_in_one_row_is_read() {
        let t = super::read("t.csv", "name,cost,\nA,2,old stock\nB,3,\nC,4\n").unwrap();
        assert_eq!((t.head.len(), t.rows.iter().map(|r| r.1.len()).collect::<Vec<_>>()), (3, vec![3, 3, 3]));
        assert!(super::only("t.csv", &t.head, &["name", "cost"]).is_err_and(|e| e.contains("no name in the heading")));
        assert!(super::read("t.csv", "angle_deg,power_mw,,\n15,4,7\n").is_err_and(|e| e.contains("decimal comma")));
        // Noise 2,5: without the refusal it is 2, and the maker is 5.
        assert!(super::read("t.csv", "sensor,read_noise_e,maker,\nIMX1,2,5,Sony\n").is_err_and(|e| e.contains("decimal comma")));
        assert!(super::read("t.csv", "sensor,read_noise_e,maker,\nIMX1,2,5,\nIMX2,1.9,Sony,old stock\n").is_err_and(|e| e.contains("t.csv: line 2 has 2 and 5")));
        // A width and a height with a remark behind them, and a table with a row number in front.
        for t in ["sensor,read_noise_e,width_px,height_px,\nIMX1,1.5,2048,1536,in stock\n", ",sensor,read_noise_e,width_px,height_px\n0,IMX1,1.5,2048,1536\n"] {
            assert_eq!(super::read("t.csv", t).map(|t| t.rows.len()), Ok(1), "{t}");
        }
        // A row that is wider than the heading was not padded by a spreadsheet.
        assert!(super::read("t.csv", "angle_deg,power_mw\n15,4,\n").is_err_and(|e| e.contains("decimal comma")));
    }
}
