//! `wave materials TABLE.csv, material TiO2, at 550 nm, n >= 2.3` (row 82): the index of coating materials from your own table: what is in it,
//! where each number comes from and whether it may be used, and n and k at a wavelength. `wave multilayer` reads the same table.
//!
//! Wave ships no table: films differ from one coating plant to the next, and tables have owners. Between two wavelengths of the table the number
//! lies on a straight line, and a limit is judged against both neighbors, not against that line.

use std::collections::BTreeMap;

use super::cmd::*;
use super::rays::mm;
use super::{fmt, tab, Outcome};

pub const HELP: &str = "\
wave materials: index tables of coating materials

usage:
  wave materials TABLE.csv                                             what is in the table
  wave materials TABLE.csv, material TiO2, at 550 nm, n >= 2.3, k <= 0.001 [--json]

TABLE.csv has the heading material,wavelength_nm,n,k,source,licence, one row for each material and wavelength. k is the extinction coefficient (0 or
more; the index is n - i k). source says who measured it, on what film; licence says on what terms you may use it. A material without both words is
Not checked: nobody could trace its number or be sure that it may be used.
  material TiO2     one or more          at 550 nm     one or more
  n >= 2.3, k <= 0.001                   limits at each wavelength; between two wavelengths of the table both have to hold
Nothing is read outside the table, or between two wavelengths that lie more than a tenth apart.

exit codes: 0 all held (or no limits), 2 a file or line that cannot be read, 3 a limit failed, 5 not checked
";

pub(super) struct Material {
    /// Wavelength in nm, n and k, by rising wavelength.
    pub rows: Vec<[f64; 3]>,
    source: Vec<String>,
    licence: Vec<String>,
}

pub(super) struct Table {
    pub all: BTreeMap<String, Material>,
    pub dropped: bool,
}

impl Material {
    /// The rows on both sides of a wavelength; twice the same one when it is in the table.
    pub fn around(&self, name: &str, w: f64) -> Result<([f64; 3], [f64; 3]), String> {
        if let Some(r) = self.rows.iter().find(|r| (r[0] - w).abs() <= 1e-6) {
            return Ok((*r, *r));
        }
        let i = self.rows.iter().position(|r| r[0] > w).filter(|i| *i > 0);
        let Some(i) = i else { return Err(format!("the table of {name} runs from {} to {} nm and says nothing at {} nm", fmt(self.rows[0][0]), fmt(self.rows[self.rows.len() - 1][0]), fmt(w))) };
        let (a, b) = (self.rows[i - 1], self.rows[i]);
        if b[0] - a[0] > 0.1 * w {
            return Err(format!("the table of {name} has nothing between {} and {} nm, too far apart for {} nm", fmt(a[0]), fmt(b[0]), fmt(w)));
        }
        Ok((a, b))
    }

    /// n and k on the straight line between the neighbors.
    pub fn at(&self, name: &str, w: f64) -> Result<(f64, f64), String> {
        let (a, b) = self.around(name, w)?;
        let f = if b[0] > a[0] { (w - a[0]) / (b[0] - a[0]) } else { 0. };
        Ok((a[1] + f * (b[1] - a[1]), a[2] + f * (b[2] - a[2])))
    }

    /// Why the numbers cannot be traced or used, if so.
    pub fn untraced(&self) -> Option<&'static str> {
        let blank = |v: &[String]| v.iter().any(|x| x.is_empty());
        match (blank(&self.source), blank(&self.licence)) {
            (true, true) => Some("rows without a source and without a licence"),
            (true, false) => Some("rows without a source"),
            (false, true) => Some("rows without a licence"),
            _ => None,
        }
    }
}

pub(super) fn load(path: &str) -> Result<Table, String> {
    let t = read_text(path).and_then(|x| tab::read(path, &x))?;
    if t.head != ["material", "wavelength_nm", "n", "k", "source", "licence"] {
        return Err(format!("{path}: the heading is material,wavelength_nm,n,k,source,licence"));
    }
    let mut all: BTreeMap<String, Material> = BTreeMap::new();
    for (n, r) in &t.rows {
        let name = r[0].to_uppercase();
        let v = [tab::num(path, *n, "wavelength", &r[1])?, tab::num(path, *n, "n", &r[2])?, tab::num(path, *n, "k", &r[3])?];
        if name.is_empty() || name == "AIR" || !(v[0] > 0.) || !(v[1] > 0. && v[1] <= 20.) || !(0. ..=100.).contains(&v[2]) {
            return Err(format!("{path}: line {n}: a material (not air), a wavelength above 0 nm, n above 0 and up to 20, and k from 0 to 100"));
        }
        let m = all.entry(name).or_insert_with(|| Material { rows: vec![], source: vec![], licence: vec![] });
        if m.rows.iter().any(|x| (x[0] - v[0]).abs() <= 1e-6) {
            return Err(format!("{path}: line {n}: this material and wavelength is there twice"));
        }
        m.rows.push(v);
        for (list, word) in [(&mut m.source, &r[4]), (&mut m.licence, &r[5])] {
            if !list.contains(word) {
                list.push(word.clone());
            }
        }
    }
    if all.is_empty() {
        return Err(format!("{path}: no rows"));
    }
    all.values_mut().for_each(|m| m.rows.sort_by(|a, b| a[0].total_cmp(&b[0])));
    Ok(Table { all, dropped: t.dropped })
}

pub fn run(args: &[String]) -> Outcome {
    answered(HELP, args, work)
}

fn work(args: &[String]) -> Result<Outcome, String> {
    let cli = parse("materials", args, 1)?;
    let t = load(&cli.files[0])?;
    let (mut names, mut waves): (Vec<String>, Vec<f64>) = (vec![], vec![]);
    let mut limits: Vec<Span> = vec![];
    for cell in cli.lines.iter().flat_map(|l| cells(l)) {
        let low = cell.to_lowercase();
        if let Some(m) = low.strip_prefix("material ") {
            let m = m.trim().to_uppercase();
            if !t.all.contains_key(&m) {
                return Err(format!("\"{cell}\": the table has no such material; it has {}", t.all.keys().cloned().collect::<Vec<_>>().join(", ")));
            }
            names.push(m);
        } else if let Some(w) = low.strip_prefix("at ") {
            waves.push(mm(w).map(|v| v * 1e6).filter(|v| *v > 0.).ok_or_else(|| format!("\"{cell}\": write it as at 550 nm"))?);
        } else {
            let l = span(cell)?;
            if !(l.name == "n" || l.name == "k") || !l.unit.is_empty() || limits.iter().any(|x| x.name == l.name) {
                return Err(format!("\"{cell}\": the limits are on n and k, without a unit, each once"));
            }
            limits.push(l);
        }
    }
    let mut items = vec![];
    if waves.is_empty() {
        if !limits.is_empty() {
            return Err("a limit needs a wavelength: at 550 nm".into());
        }
        for (name, m) in t.all.iter().filter(|x| names.is_empty() || names.contains(x.0)) {
            let text = format!("{} wavelengths from {} to {} nm; source: {}; licence: {}", m.rows.len(), fmt(m.rows[0][0]), fmt(m.rows[m.rows.len() - 1][0]), m.source.join(" / "), m.licence.join(" / "));
            items.push(match m.untraced() {
                Some(why) => Item::nc(name, format!("{text}. It has {why}")),
                None => Item::tagged("Material", name, V::Pass, text),
            });
        }
    } else if names.is_empty() {
        return Err("say which material: material TiO2".into());
    }
    for name in names.iter().filter(|_| !waves.is_empty()) {
        let m = &t.all[name];
        for w in &waves {
            let what = format!("{name} at {} nm", fmt(*w));
            let ((a, b), (n, k)) = match (m.around(name, *w), m.at(name, *w)) {
                (Ok(x), Ok(y)) => (x, y),
                (Err(e), _) | (_, Err(e)) => {
                    items.push(Item::nc(&what, e));
                    continue;
                }
            };
            let how = if b[0] > a[0] { format!(", between {} and {} nm of the table", fmt(a[0]), fmt(b[0])) } else { ", in the table".to_string() };
            items.push(Item::tagged("Index", &what, V::Pass, format!("n {}, k {}{how}; source: {}", fmt(n), fmt(k), m.source.join(" / "))));
            if let Some(why) = m.untraced() {
                items.push(Item::nc(&format!("source of {name}"), format!("the table has {why}")));
            }
            for l in &limits {
                let (i, v) = if l.name == "n" { (1, n) } else { (2, k) };
                let text = format!("{} against {}", fmt(v), l.show());
                let what = format!("{} of {what}", l.name);
                items.push(match l.verdict(a[i].min(b[i]), a[i].max(b[i])) {
                    V::NotChecked => Item::nc(&what, format!("{text}; the neighbors in the table, {} and {}, lie on both sides of the limit", fmt(a[i]), fmt(b[i]))),
                    v => Item::new(&what, v, text),
                });
            }
        }
    }
    if t.dropped {
        items.push(lost("rows"));
    }
    Ok(finish(&format!("{} materials in the table.", t.all.len()), &["The index of a film depends on how it was made; the table is yours and is not judged.".to_string()], &items, cli.json))
}
