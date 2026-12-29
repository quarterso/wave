//! The report as an Excel workbook: the limits, every table as a sheet of its own, and what it was made of. Numbers are
//! numbers in plain units, and a text is never a formula, whatever it begins with.

use std::io::{Cursor, Write};

use crate::page::safe;
use crate::{Cell, Part, Report, Table};

fn column(mut i: usize) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, char::from(b'A' + (i % 26) as u8));
        if i < 26 {
            return s;
        }
        i = i / 26 - 1;
    }
}

fn sheet(t: &Table) -> String {
    let head = t.head.iter().map(|h| Cell::Text(h.clone())).collect::<Vec<_>>();
    let long = |c: &Cell| match c { Cell::Text(s) => s.chars().count(), Cell::Value(..) | Cell::Shown(..) => 16, Cell::Empty => 0 };
    let wide = |i: usize| t.rows.iter().take(500).chain([&head]).filter_map(|r| r.get(i)).map(long).max().unwrap_or(8).clamp(8, 60) + 2;
    let cols: String = (0..t.head.len()).map(|i| format!("<col min=\"{0}\" max=\"{0}\" width=\"{1}\" customWidth=\"1\"/>", i + 1, wide(i))).collect();
    let body: String = [&head].into_iter().chain(&t.rows).enumerate().map(|(y, r)| {
        let cells: String = r.iter().enumerate().map(|(x, c)| {
            let (at, style) = (format!("{}{}", column(x), y + 1), if y == 0 { " s=\"1\"" } else { "" });
            let wrap = if y > 0 && matches!(c, Cell::Text(s) if s.chars().count() > 50) { " s=\"2\"" } else { style };
            match c {
                // Excel takes 32,767 letters in a cell, and calls a file with more damaged.
                Cell::Text(s) => format!("<c r=\"{at}\"{wrap} t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", safe(&s.chars().take(32_000).collect::<String>())),
                Cell::Value(v, _) | Cell::Shown(v, _) if v.is_finite() => format!("<c r=\"{at}\"><v>{v:e}</v></c>"),
                _ => String::new(),
            }
        }).collect();
        format!("<row r=\"{}\">{cells}</row>", y + 1)
    }).collect();
    let cols = if cols.is_empty() { String::new() } else { format!("<cols>{cols}</cols>") };
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews>{cols}<sheetData>{body}</sheetData></worksheet>")
}

/// The limits with their answers, in the order in which they were written.
pub fn verdicts(r: &Report) -> Table {
    let n = |v: Option<f64>| v.map_or(Cell::Empty, |v| Cell::Value(v, ""));
    // A column that nothing is written in is no column: the Reason of a limit that held is empty.
    let reason = r.verdicts.iter().any(|v| !v.answer.why().is_empty());
    let head = r.places.iter().cloned().chain(["Measurement", "Value", "Value as shown", "Lower limit", "Upper limit", "Unit"].map(String::from)).chain(r.margins.then(|| ["Margin", "Margin (%)"].map(String::from)).into_iter().flatten()).chain(["Result".to_string()]).chain(reason.then(|| "Reason".to_string())).collect();
    let rows = r.verdicts.iter().map(|v| {
        let mut row: Vec<Cell> = (0..r.places.len()).map(|i| v.place.get(i).map_or(Cell::Empty, |p| p.as_str().into())).collect();
        row.extend([v.what.as_str().into(), n(v.value), v.found.as_str().into(), n(v.least), n(v.most), v.unit.as_str().into()]);
        if r.margins {
            let m = v.margin();
            row.extend([m.map_or(Cell::Empty, |m| Cell::Value(m.amount, "")), m.and_then(|m| m.percent).map_or(Cell::Empty, |p| Cell::Value(p, ""))]);
        }
        row.push(v.answer.word().into());
        if reason {
            row.push(v.answer.why().into());
        }
        row
    }).collect();
    Table { title: "Limits".into(), head, rows }
}

/// What was not checked, with the reason: the same list as the top of the page.
pub fn not_checked(r: &Report) -> Table {
    let rows = r.not_checked().into_iter().map(|o| vec![Cell::from(o.kind), Cell::from(o.what), Cell::from(o.why)]).collect();
    Table { title: "Not checked".into(), head: ["What", "Which", "Why"].map(String::from).into(), rows }
}

/// The sign-off block as a sheet of its own: the result in the shared words, what was not checked, and a row for each signer
/// with an empty cell to sign in. A name or date that is not known stays an empty cell.
pub fn sign_off(r: &Report) -> Option<Table> {
    let sign = r.sign.as_ref()?;
    let text = |s: &str| if s.is_empty() { Cell::Empty } else { Cell::from(s) };
    let mut rows = vec![vec![Cell::from("Result of the checks"), Cell::from(r.result()), Cell::Empty, Cell::Empty]];
    let open = r.not_checked();
    if open.is_empty() {
        rows.push(vec![Cell::from("Not checked"), Cell::from(r.none_open("Nothing was left unchecked.")), Cell::Empty, Cell::Empty]);
    }
    rows.extend(open.into_iter().map(|o| vec![Cell::from("Not checked"), Cell::from(o.line()), Cell::Empty, Cell::Empty]));
    rows.extend(sign.signers.iter().map(|x| vec![Cell::from(x.role.as_str()), text(&x.name), Cell::Empty, text(&x.date)]));
    Some(Table { title: "Sign-off".into(), head: ["Item", "Value or name", "Signature", "Date"].map(String::from).into(), rows })
}

/// Every sheet of the workbook, in order.
fn sheets(r: &Report) -> Vec<Table> {
    let mut all = vec![];
    if !r.verdicts.is_empty() {
        all.push(verdicts(r));
    }
    all.extend(r.parts.iter().filter_map(|p| match p { 
        Part::Table(t) | Part::Sheet(t) => Some(t.clone()),
        Part::Code(c) => Some(Table { title: c.title.clone(), head: ["", "Line", "Source"].map(String::from).into(), rows: c.lines.iter().zip(c.first..).map(|(l, n)| vec![if c.marked == Some(n) { "this line".into() } else { Cell::Empty }, Cell::Value(n.into(), ""), l.as_str().into()]).collect() }),
        _ => None,
    }));
    let two = |a: &str, b: &str| vec![Cell::from(a), Cell::from(b)];
    let mut about = vec![two("Title", &r.title), two("Company", &r.company), two("Generated by", &r.made_by), two("Date", &r.date), two("Summary", &r.summary)];
    // A row that nothing is written in is no row.
    about.retain(|row| row[0] != Cell::from("Company") || !r.company.is_empty());
    if r.own.is_some() {
        about.insert(4, two("Result", &r.headline()));
    }
    about.extend(r.by_word.iter().map(|s| two("Not checked here: a person's statement", s)));
    about.extend(r.not_read.iter().map(|s| two(r.unread(), s)));
    about.extend(r.unproven.iter().map(|(what, why)| two("Reader not proven on real files", &format!("{what}: {why}"))));
    about.extend(r.aside.iter().map(|s| two("Not used", s)));
    about.extend(r.how.iter().map(|s| two("Method", s)));
    about.extend(r.settings.iter().map(|(n, v)| two(n, v)));
    about.extend(r.sources.iter().map(|s| two(&s.name, &format!("SHA-256 {}", s.sha256))));
    about.push(two("", &r.last_word));
    all.push(not_checked(r));
    all.extend(sign_off(r));
    all.push(Table { title: "About".into(), head: vec!["Item".into(), "Value".into()], rows: about });
    all
}

/// A name that Excel takes: 31 letters at most, none of its own signs, and each only once.
fn names(all: &[Table]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for (i, t) in all.iter().enumerate() {
        let bare: String = t.title.chars().map(|c| if matches!(c, '[' | ']' | ':' | '*' | '?' | '/' | '\\' | '\'') || c.is_control() { ' ' } else { c }).take(31).collect();
        let bare = if bare.trim().is_empty() { format!("Sheet {}", i + 1) } else { bare.trim().to_string() };
        let taken = |n: &str, out: &[String]| out.iter().any(|o| o.to_lowercase() == n.to_lowercase());
        let mut name = bare.clone();
        let mut k = 2;
        while taken(&name, &out) {
            name = format!("{} {k}", bare.chars().take(27).collect::<String>());
            k += 1;
        }
        out.push(name);
    }
    out
}

pub fn book(r: &Report) -> Result<Vec<u8>, String> {
    const X: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
    const O: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let all = sheets(r);
    if let Some(t) = all.iter().find(|t| t.rows.len() >= 1_048_576) {
        return Err(format!("\"{}\" has {} rows. Excel allows 1,048,575", t.title, t.rows.len()));
    }
    let names = names(&all);
    let each = |f: &dyn Fn(usize, &str) -> String| names.iter().enumerate().map(|(i, n)| f(i + 1, n)).collect::<String>();
    let mut parts = vec![
        ("[Content_Types].xml".to_string(), format!("{X}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>{}</Types>", each(&|i, _| format!("<Override PartName=\"/xl/worksheets/sheet{i}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>")))),
        ("_rels/.rels".into(), format!("{X}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{O}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>")),
        ("xl/workbook.xml".into(), format!("{X}<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"{O}\"><sheets>{}</sheets></workbook>", each(&|i, n| format!("<sheet name=\"{}\" sheetId=\"{i}\" r:id=\"rId{i}\"/>", safe(n))))),
        ("xl/_rels/workbook.xml.rels".into(), format!("{X}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{}<Relationship Id=\"rId{}\" Type=\"{O}/styles\" Target=\"styles.xml\"/></Relationships>", each(&|i, _| format!("<Relationship Id=\"rId{i}\" Type=\"{O}/worksheet\" Target=\"worksheets/sheet{i}.xml\"/>")), names.len() + 1)),
        ("xl/styles.xml".into(), format!("{X}<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font><font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts><fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills><borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs><cellXfs count=\"3\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/><xf numFmtId=\"0\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyFont=\"1\"/><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyAlignment=\"1\"><alignment vertical=\"top\" wrapText=\"1\"/></xf></cellXfs><cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles></styleSheet>")),
    ];
    parts.extend(all.iter().enumerate().map(|(i, t)| (format!("xl/worksheets/sheet{}.xml", i + 1), sheet(t))));
    let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
    for (name, body) in parts {
        z.start_file(name, zip::write::SimpleFileOptions::default()).map_err(|e| e.to_string())?;
        z.write_all(body.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(z.finish().map_err(|e| e.to_string())?.into_inner())
}

/// One table as CSV. A text that a spreadsheet would run as a formula gets a mark before it.
pub fn csv(t: &Table) -> String {
    let text = |s: &str| {
        let s = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{s}") } else { s.to_string() };
        if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
    };
    let head = t.head.iter().map(|h| text(h)).collect::<Vec<_>>().join(",") + "\n";
    t.rows.iter().fold(head, |o, r| o + &r.iter().map(|c| match c { Cell::Text(s) => text(s), Cell::Value(v, _) | Cell::Shown(v, _) => format!("{v}"), Cell::Empty => String::new() }).collect::<Vec<_>>().join(",") + "\n")
}
