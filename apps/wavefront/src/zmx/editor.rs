//! The lens that the window edits: a table of surfaces as a person types it, and what a trace of it says. The rays are
//! those of `wave zmx`; a lens is opened from a .zmx file or a LENS.csv table and saved as a .zmx file.
//!
//! The cells are text, so that a number that is being typed stays as typed. Nothing is worked out from a table with a cell
//! that cannot be read: the reason names the surface and the column.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{from_value, json, Value};

use super::super::rays::{airy, best, field_name, path, pupil, shoot, Focus, Index, Setup, Surf, Sys, FINE};
use super::super::{fmt, reconcile};
use super::{beam, catalogue, cloud, fields, read, read_text, system, File};

/// The most surfaces of a lens in the window.
pub const MOST_SURFACES: usize = 100;

/// One surface as typed. An empty radius, "inf" or 0 is flat; an empty glass is air; an empty aperture stops no ray.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Surface {
    pub radius: String,
    pub thickness: String,
    pub glass: String,
    /// Semi-diameter in mm.
    pub aperture: String,
    /// Whether rays outside the aperture are stopped: a typed aperture does, one that a file only draws does not.
    clips: bool,
    conic: f64,
    /// Even asphere terms of a file, kept as they were: the factor of r^4, r^6 and so on, in mm.
    asph: Vec<f64>,
}

/// A column of the surface table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Radius,
    Thickness,
    Glass,
    Aperture,
}

pub const COLUMNS: [Column; 4] = [Column::Radius, Column::Thickness, Column::Glass, Column::Aperture];

/// The cells above the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    Beam,
    Fields,
    Wavelengths,
}

pub const LIGHTS: [Light; 3] = [Light::Beam, Light::Fields, Light::Wavelengths];

#[derive(Clone, Debug, PartialEq)]
pub struct Lens {
    pub name: String,
    pub surfaces: Vec<Surface>,
    /// The surface that is the stop, from 0.
    pub stop: usize,
    /// Distance of the object before the first surface in mm; None is infinity.
    pub object: Option<f64>,
    /// Diameter of the entrance pupil in mm.
    pub beam: String,
    /// Degrees, or heights in mm for a near object, with spaces between.
    pub fields: String,
    /// In nm with spaces between; the first one sets the focal length.
    pub wavelengths: String,
    weights: Vec<f64>,
    vig: Vec<(f64, [f64; 4])>,
    /// Glass indices that came with the file.
    tables: BTreeMap<String, Vec<(f64, f64)>>,
    /// The .zmx file that Save writes. None until it was saved or was opened from a file that Save wrote.
    pub path: Option<PathBuf>,
}

/// One field: the rms and the farthest spot radius in um and the rays that an aperture stopped, or why there is no spot.
#[derive(Clone, Debug)]
pub struct FieldSpot {
    pub name: String,
    pub spot: Result<(f64, f64, usize), String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Surface,
    Axis,
    Image,
    /// A ray of the field with this number; false when it does not get through.
    Ray(usize, bool),
}

/// Lines and glass in mm: z along the axis, y across.
#[derive(Clone, Debug, Default)]
pub struct Drawing {
    pub glass: Vec<Vec<(f64, f64)>>,
    pub lines: Vec<(Ink, Vec<(f64, f64)>)>,
}

impl Drawing {
    /// Least and greatest z and y of all that is drawn.
    pub fn bounds(&self) -> (f64, f64, f64, f64) {
        self.lines.iter().flat_map(|l| l.1.iter()).fold((f64::MAX, f64::MIN, f64::MAX, f64::MIN), |b, p| (b.0.min(p.0), b.1.max(p.0), b.2.min(p.1), b.3.max(p.1)))
    }
}

/// What the lens does.
#[derive(Clone, Debug)]
pub struct Answer {
    /// mm. None when the lens has no power.
    pub focal: Option<f64>,
    /// From the last surface to the paraxial image, mm.
    pub back: Option<f64>,
    pub fnumber: Option<f64>,
    /// From the first surface to the image as typed, mm.
    pub track: f64,
    /// Airy radius on the axis, um.
    pub airy: Option<f64>,
    pub spots: Vec<FieldSpot>,
    pub drawing: Drawing,
}

fn surface(radius: &str, thickness: &str, glass: &str, aperture: &str) -> Surface {
    Surface { radius: radius.into(), thickness: thickness.into(), glass: glass.into(), aperture: aperture.into(), ..Surface::default() }
}

/// A number for a cell: up to 6 decimals, no zeros at the end.
fn short(v: f64) -> String {
    let t = format!("{v:.6}");
    let t = if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.') } else { &t };
    if t == "-0" { "0".into() } else { t.to_string() }
}

fn number(cell: &str) -> Option<f64> {
    cell.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

fn list(cell: &str, what: &str) -> Result<Vec<f64>, String> {
    let v: Option<Vec<f64>> = cell.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|w| !w.is_empty()).map(number).collect();
    match v {
        Some(v) if !v.is_empty() && v.len() <= 12 => Ok(v),
        _ => Err(format!("{what}: write one to twelve numbers with spaces between")),
    }
}

/// A surface in a draft: radius, thickness, glass, aperture, whether that stops rays, the conic and the asphere terms.
type Kept = (String, String, String, String, bool, f64, Vec<f64>);

/// What a typed table comes to.
struct Built {
    sys: Sys,
    s: Setup,
    weights: Vec<f64>,
    /// The semi-diameter that each surface is drawn with.
    drawn: Vec<f64>,
}

impl Lens {
    /// The start of a design: one N-BK7 lens of about 100 mm at f/5, its image at the best focus.
    pub fn new_design() -> Lens {
        let mut l = Lens {
            name: "New lens".into(),
            surfaces: vec![surface("60", "5", "N-BK7", "13"), surface("-360", "97", "", "13")],
            stop: 0,
            object: None,
            beam: "20".into(),
            fields: "0 2 4".into(),
            wavelengths: "587.6 486.1 656.3".into(),
            weights: vec![1.; 3],
            vig: vec![],
            tables: BTreeMap::new(),
            path: None,
        };
        // The made-up start is traceable, so this does not fail; if it did, the typed distance stays.
        if let Ok(focused) = l.focused() {
            l = focused;
        }
        l
    }

    /// The cemented doublet that is part of Wave.
    pub fn doublet() -> Lens {
        let mut l = Lens::from_zmx("doublet.zmx", include_str!("../../example/doublet.zmx")).unwrap_or_else(|_| Lens::new_design());
        l.name = "Example doublet".into();
        l
    }

    pub fn cell(&self, row: usize, column: Column) -> &str {
        let s = &self.surfaces[row];
        match column {
            Column::Radius => &s.radius,
            Column::Thickness => &s.thickness,
            Column::Glass => &s.glass,
            Column::Aperture => &s.aperture,
        }
    }

    pub fn set_cell(&mut self, row: usize, column: Column, text: &str) {
        let Some(s) = self.surfaces.get_mut(row) else { return };
        match column {
            Column::Radius => s.radius = text.into(),
            Column::Thickness => s.thickness = text.into(),
            Column::Glass => s.glass = text.into(),
            Column::Aperture => {
                if s.aperture != text {
                    s.aperture = text.into();
                    s.clips = true;
                }
            }
        }
    }

    pub fn light(&self, which: Light) -> &str {
        match which {
            Light::Beam => &self.beam,
            Light::Fields => &self.fields,
            Light::Wavelengths => &self.wavelengths,
        }
    }

    pub fn set_light(&mut self, which: Light, text: &str) {
        match which {
            Light::Beam => self.beam = text.into(),
            Light::Fields => self.fields = text.into(),
            Light::Wavelengths => self.wavelengths = text.into(),
        }
    }

    /// A flat air surface after `row`; the thickness before it is shared.
    pub fn insert_after(&mut self, row: usize) {
        if self.surfaces.len() >= MOST_SURFACES || row >= self.surfaces.len() {
            return;
        }
        let aperture = self.surfaces[row].aperture.clone();
        let mut new = surface("inf", "0", "", &aperture);
        // The new surface takes half of the way to what came next, so that the image stays where it is.
        if let Some(t) = number(&self.surfaces[row].thickness) {
            self.surfaces[row].thickness = short(t / 2.);
            new.thickness = short(t / 2.);
        }
        self.surfaces.insert(row + 1, new);
        if self.stop > row {
            self.stop += 1;
        }
    }

    pub fn remove(&mut self, row: usize) {
        if self.surfaces.len() <= 1 || row >= self.surfaces.len() {
            return;
        }
        let gone = self.surfaces.remove(row);
        // Its way goes to the surface before, so that what follows stays in place.
        if row > 0 {
            if let (Some(a), Some(b)) = (number(&self.surfaces[row - 1].thickness), number(&gone.thickness)) {
                self.surfaces[row - 1].thickness = short(a + b);
            }
        }
        if self.stop > row || self.stop >= self.surfaces.len() {
            self.stop = self.stop.saturating_sub(1);
        }
    }

    fn build(&self) -> Result<Built, String> {
        let waves = list(&self.wavelengths, "wavelengths in nm")?;
        if waves.iter().any(|w| !(*w > 100. && *w < 20000.)) {
            return Err("wavelengths in nm: each one from 100 to 20000".into());
        }
        let beam = number(&self.beam).filter(|v| *v > 0.).ok_or("beam diameter: a number above 0, in mm")?;
        let angles = list(&self.fields, if self.object.is_some() { "fields, heights in mm" } else { "fields in degrees" })?;
        if self.object.is_none() && angles.iter().any(|a| a.abs() >= 89.) {
            return Err("fields: an angle under 89 degrees".into());
        }
        let mut index = Index::new();
        let (mut surfs, mut drawn) = (vec![], vec![]);
        for (i, s) in self.surfaces.iter().enumerate() {
            let no = |what: &str| format!("surface {}: {what}", i + 1);
            let r = s.radius.trim();
            let c = if r.is_empty() || ["inf", "infinity", "flat"].iter().any(|w| r.eq_ignore_ascii_case(w)) {
                0.
            } else {
                let r = number(r).ok_or_else(|| no("the radius is a number in mm, or inf"))?;
                if r == 0. { 0. } else { 1. / r }
            };
            let t = number(&s.thickness).ok_or_else(|| no("the thickness is a number in mm"))?;
            let aperture = if s.aperture.trim().is_empty() { None } else { Some(number(&s.aperture).filter(|v| *v > 0.).ok_or_else(|| no("the aperture is a number above 0 in mm, or empty"))?) };
            let glass = match s.glass.trim().to_uppercase() {
                g if g.is_empty() || g == "AIR" => "AIR".to_string(),
                g if g.split_whitespace().count() > 1 => return Err(no("the name of a glass has no spaces")),
                g => g,
            };
            if glass != "AIR" && glass != "MIRROR" {
                let mut rows = vec![];
                for w in &waves {
                    let own = self.tables.get(&glass).and_then(|t| t.iter().find(|p| (p.0 - w).abs() <= 1e-3)).map(|p| p.1);
                    let n = own.or_else(|| catalogue(&glass, *w)).ok_or_else(|| no(&format!("the glass {glass} is not known at {} nm. Built in: N-BK7, N-K5, N-BAK4, F2, N-F2, N-SF5, N-SF11, SILICA, CAF2", fmt(*w))))?;
                    rows.push((*w, n));
                }
                index.insert(glass.clone(), rows);
            }
            surfs.push(Surf { name: (i + 1).to_string(), c, k: s.conic, t, semi: aperture.filter(|_| s.clips).unwrap_or(1e9), glass, dn: 0., poses: vec![], asph: s.asph.clone(), turn: None });
            drawn.push(aperture.unwrap_or(beam * 0.6));
        }
        let weights = if self.weights.len() == waves.len() { self.weights.clone() } else { vec![1.; waves.len()] };
        let sys = Sys { surfs, index, tilted: false };
        let s = Setup { waves, beam, object: self.object, fields: angles, stop: self.stop.min(self.surfaces.len() - 1), focus: Focus::Drawn, vignetting: true, vig: self.vig.clone() };
        Ok(Built { sys, s, weights, drawn })
    }

    /// Everything that the window shows. Err: why nothing can be worked out, naming the cell.
    pub fn answer(&self) -> Result<Answer, String> {
        let Built { sys, s, weights, drawn } = self.build()?;
        let ns = sys.indices(s.waves[0])?;
        let zp = pupil(&sys, &s)?;
        let (zs, image) = sys.places();
        let focal = sys.focal(&ns);
        let spots = s
            .fields
            .iter()
            .map(|f| FieldSpot {
                name: field_name(&s, *f),
                spot: cloud(&sys, &s, &weights, *f, image, FINE).map(|c| {
                    let (_, rms, far) = c.spot(0.);
                    (rms * 1000., far * 1000., c.hits.blocked)
                }),
            })
            .collect();

        let mut d = Drawing::default();
        let outlines: Vec<Vec<(f64, f64)>> = sys.surfs.iter().enumerate().map(|(i, surf)| (-20..=20).filter_map(|k| {
            let y = drawn[i] * f64::from(k) / 20.;
            surf.sag(y.abs()).map(|z| (zs[i] + z, y))
        }).collect()).collect();
        let (lo, hi) = outlines.iter().flatten().fold((0_f64.min(image), 0_f64.max(image)), |m, p| (m.0.min(p.0), m.1.max(p.0)));
        let front = lo - 0.15 * (hi - lo).max(s.beam);
        for i in 0..sys.surfs.len().saturating_sub(1) {
            if sys.surfs[i].glass != "AIR" && sys.surfs[i].glass != "MIRROR" {
                let mut shape = outlines[i].clone();
                shape.extend(outlines[i + 1].iter().rev());
                d.glass.push(shape);
            }
        }
        d.lines.push((Ink::Axis, vec![(front, 0.), (hi, 0.)]));
        for (k, field) in s.fields.iter().enumerate() {
            for j in -2..=2 {
                let (pts, through) = path(&sys, &s, &ns, zp, *field, f64::from(j) * s.beam / 4., front, Some(image));
                d.lines.push((Ink::Ray(k, through), pts));
            }
        }
        d.lines.extend(outlines.into_iter().map(|o| (Ink::Surface, o)));
        let (_, _, y0, y1) = d.bounds();
        d.lines.push((Ink::Image, vec![(image, y0), (image, y1)]));
        if d.lines.iter().flat_map(|l| l.1.iter()).any(|p| !(p.0.is_finite() && p.1.is_finite() && p.0.abs() < 1e9 && p.1.abs() < 1e9)) {
            return Err("the lens is too large or too small to draw".into());
        }
        Ok(Answer { focal, back: sys.back(&ns, s.object), fnumber: focal.map(|f| f.abs() / s.beam), track: image, airy: airy(&sys, &s).map(|r| r * 1000.), spots, drawing: d })
    }

    /// The same lens with the image where the rms spots of all fields are least.
    pub fn focused(&self) -> Result<Lens, String> {
        let Built { sys, s, .. } = self.build()?;
        let image = sys.places().1;
        let mut all = vec![];
        for f in &s.fields {
            all.push(shoot(&sys, &s, *f, image, FINE)?);
        }
        if all.iter().all(|h| h.at.len() < 3) {
            return Err("no rays arrive, so there is no best focus".into());
        }
        let t = sys.surfs[sys.surfs.len() - 1].t + best(&all);
        if !t.is_finite() || t.abs() > 1e7 {
            return Err("the best focus is too far away".into());
        }
        let mut l = self.clone();
        let last = l.surfaces.len() - 1;
        l.surfaces[last].thickness = short(t);
        Ok(l)
    }

    /// Reads a .zmx file, or a table with the heading surface,radius_mm,thickness_mm,glass. The note says what was assumed.
    pub fn open(file: &Path) -> Result<(Lens, Option<String>), String> {
        let at = file.display().to_string();
        let text = read_text(&at)?;
        if file.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv")) {
            return from_table(file, &text).map(|(l, n)| (l, Some(n)));
        }
        Lens::from_zmx(&at, &text).map(|l| (l, None))
    }

    /// A lens of a .zmx text. What the table cannot hold is named and the file is not opened, so that nothing of it is
    /// lost without a word.
    pub fn from_zmx(at: &str, text: &str) -> Result<Lens, String> {
        let f: File = read(text).map_err(|e| format!("{at}: {e}"))?;
        let mut bad: Vec<String> = f.lens_bad.iter().chain(&f.ray_bad).cloned().collect();
        if f.tilted || f.surfs.iter().any(|s| s.kind == "COORDBRK" || s.kind == "TILTSURF") {
            bad.push("tilted or decentred surfaces; the job Open a Zemax lens file traces them".into());
        }
        let stops: Vec<usize> = (0..f.surfs.len()).filter(|i| f.surfs[*i].stop).collect();
        let last = f.surfs.len() - 1;
        let stop = match stops.as_slice() {
            [i] if *i >= 1 && *i < last => i - 1,
            _ => {
                bad.push("no single stop on a surface of the lens".into());
                0
            }
        };
        if f.surfs.len() - 2 > MOST_SURFACES {
            bad.push(format!("more than {MOST_SURFACES} surfaces"));
        }
        if !bad.is_empty() {
            return Err(format!("{at} cannot be edited here: {}.", bad.join("; ")));
        }
        let mut list: Vec<(usize, f64, f64)> = f.waves.iter().filter(|w| *w.0 >= 1 && *w.0 <= f.waves_used.max(1)).map(|(n, w)| (*n, w.0 * 1000., w.1)).collect();
        list.sort_by_key(|w| (w.0 != f.primary, w.0));
        if list.is_empty() {
            return Err(format!("{at}: no wavelengths (WAVM)"));
        }
        let waves: Vec<f64> = list.iter().map(|w| w.1).collect();
        let object = Some(f.surfs[0].disz * f.unit).filter(|d| d.is_finite());
        let mut index = Index::new();
        for g in f.surfs.iter().filter_map(|s| s.glass.as_ref()) {
            let rows: Vec<(f64, f64)> = waves.iter().filter_map(|w| catalogue(g, *w).map(|n| (*w, n))).collect();
            index.insert(g.clone(), rows);
        }
        let sys = system(&f, index);
        let mut s = Setup { waves: waves.clone(), beam: 0., object, fields: vec![], stop, focus: Focus::Drawn, vignetting: true, vig: vec![] };
        // The aperture and the fields may need the glasses; when they are given as they are used here, they do not.
        let diameter = match f.enpd {
            Some(v) => v * f.unit,
            None => beam(&f, &sys, &s).map_err(|e| format!("{at}: {e}"))?,
        };
        s.beam = diameter;
        let plain = (f.field_type == 0 && object.is_none()) || (f.field_type == 1 && object.is_some());
        let (angles, vig) = match fields(&f, &sys, &s) {
            Ok(x) => x,
            Err(_) if plain && f.vig.iter().all(|v| v.iter().all(|x| *x == 0.)) && f.xfln.iter().all(|x| *x == 0.) && !f.yfln.is_empty() => {
                let k = if f.field_type == 1 { f.unit } else { 1. };
                (f.yfln.iter().take(f.fields.max(1)).map(|v| v * k).collect(), vec![])
            }
            Err(e) => return Err(format!("{at}: {e}")),
        };
        let surfaces = (1..last)
            .map(|i| {
                let (raw, got) = (&f.surfs[i], &sys.surfs[i - 1]);
                let semi = raw.clap.unwrap_or(raw.diam) * f.unit;
                Surface {
                    radius: if got.c == 0. { "inf".into() } else { short(1. / got.c) },
                    thickness: short(got.t),
                    glass: if got.glass == "AIR" { String::new() } else { got.glass.clone() },
                    aperture: if semi > 0. { short(semi) } else { String::new() },
                    clips: raw.clap.is_some() || raw.float,
                    conic: got.k,
                    asph: got.asph.clone(),
                }
            })
            .collect();
        let name = text.lines().find_map(|l| l.strip_prefix("NAME ")).map_or_else(|| super::super::cmd::base(at), |n| n.trim().to_string());
        Ok(Lens {
            name,
            surfaces,
            stop,
            object,
            beam: short(diameter),
            fields: angles.iter().map(|v| short(*v)).collect::<Vec<_>>().join(" "),
            wavelengths: waves.iter().map(|v| short(*v)).collect::<Vec<_>>().join(" "),
            weights: list.iter().map(|w| w.2).collect(),
            // By the field as its cell has it: the factors are found by the same number.
            vig: vig.into_iter().map(|(v, factors)| (short(v).parse().unwrap_or(v), factors)).collect(),
            tables: BTreeMap::new(),
            path: None,
        })
    }

    /// The lens as a sequential .zmx file in mm, which this window and `wave zmx` open.
    pub fn to_zmx(&self) -> Result<String, String> {
        let Built { sys, s, weights, drawn } = self.build()?;
        let join = |v: &[f64]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ");
        let n = s.fields.len();
        let mut o = format!("VERS 181220\nMODE SEQ\nNAME {}\nUNIT MM X W X CM MR CPMM\nENPD {}\n", self.name.replace(['\n', '\r'], " "), s.beam);
        o += &format!("FTYP {} 0 {n} {} 0 0 0\n", u8::from(s.object.is_some()), s.waves.len());
        o += &format!("XFLN {}\nYFLN {}\nFWGN {}\n", join(&vec![0.; n]), join(&s.fields), join(&vec![1.; n]));
        if !s.vig.is_empty() {
            for (k, key) in ["VDXN", "VDYN", "VCXN", "VCYN"].iter().enumerate() {
                let row: Vec<f64> = s.fields.iter().map(|f| s.vig.iter().find(|v| v.0 == *f).map_or(0., |v| v.1[k])).collect();
                o += &format!("{key} {}\n", join(&row));
            }
        }
        for (i, (w, weight)) in s.waves.iter().zip(&weights).enumerate() {
            o += &format!("WAVM {} {} {weight}\n", i + 1, w / 1000.);
        }
        o += &format!("PWAV 1\nSURF 0\n  TYPE STANDARD\n  CURV 0\n  DISZ {}\n", s.object.map_or("INFINITY".to_string(), |d| d.to_string()));
        for (i, x) in sys.surfs.iter().enumerate() {
            o += &format!("SURF {}\n", i + 1);
            if i == s.stop {
                o += "  STOP\n";
            }
            o += if x.asph.is_empty() { "  TYPE STANDARD\n" } else { "  TYPE EVENASPH\n" };
            o += &format!("  CURV {}\n  CONI {}\n  DISZ {}\n", x.c, x.k, x.t);
            if !x.asph.is_empty() {
                o += "  PARM 1 0\n";
                for (k, a) in x.asph.iter().enumerate() {
                    o += &format!("  PARM {} {a}\n", k + 2);
                }
            }
            if x.glass == "MIRROR" {
                o += "  GLAS MIRROR 0 0 1.5 40\n";
            } else if x.glass != "AIR" {
                o += &format!("  GLAS {} 0 0 1.5 40\n", x.glass);
            }
            if !self.surfaces[i].aperture.trim().is_empty() {
                o += &format!("  DIAM {}\n", drawn[i]);
                if self.surfaces[i].clips {
                    o += &format!("  CLAP 0 {} 0\n", drawn[i]);
                }
            }
        }
        o += &format!("SURF {}\n  TYPE STANDARD\n  CURV 0\n  DISZ 0\n", sys.surfs.len() + 1);
        Ok(o)
    }

    /// The glasses of the lens whose indices came from a table beside it. A .zmx file holds only the name of a glass.
    pub fn own_glasses(&self) -> Vec<String> {
        let mut all: Vec<String> = self.surfaces.iter().map(|s| s.glass.trim().to_uppercase()).filter(|g| g != "AIR" && g != "MIRROR" && self.tables.contains_key(g)).collect();
        all.sort();
        all.dedup();
        all
    }

    /// The lens with every cell as typed, for the draft that the window keeps. A cell that cannot be read is in it too, and
    /// a .zmx file has no room for one.
    pub fn to_draft(&self) -> String {
        let surfaces: Vec<Value> = self.surfaces.iter().map(|s| json!([s.radius, s.thickness, s.glass, s.aperture, s.clips, s.conic, s.asph])).collect();
        json!({
            "name": self.name, "surfaces": surfaces, "stop": self.stop, "object": self.object, "beam": self.beam, "fields": self.fields,
            "wavelengths": self.wavelengths, "weights": self.weights, "vig": self.vig, "tables": self.tables
        })
        .to_string()
    }

    /// The lens of a draft. An older Wave kept the text of a .zmx file.
    pub fn from_draft(text: &str) -> Result<Lens, String> {
        if !text.starts_with('{') {
            return Lens::from_zmx("lens.zmx", text);
        }
        let no = |e: serde_json::Error| format!("the draft: {e}");
        let v: Value = serde_json::from_str(text).map_err(no)?;
        let kept: Vec<Kept> = from_value(v["surfaces"].clone()).map_err(no)?;
        let surfaces: Vec<Surface> = kept.into_iter().map(|(radius, thickness, glass, aperture, clips, conic, asph)| Surface { radius, thickness, glass, aperture, clips, conic, asph }).collect();
        let stop: usize = from_value(v["stop"].clone()).map_err(no)?;
        if surfaces.len() > MOST_SURFACES || stop >= surfaces.len() {
            return Err("the draft: the surfaces or the stop are not those of a lens".into());
        }
        Ok(Lens {
            name: from_value(v["name"].clone()).map_err(no)?,
            surfaces,
            stop,
            object: from_value(v["object"].clone()).map_err(no)?,
            beam: from_value(v["beam"].clone()).map_err(no)?,
            fields: from_value(v["fields"].clone()).map_err(no)?,
            wavelengths: from_value(v["wavelengths"].clone()).map_err(no)?,
            weights: from_value(v["weights"].clone()).map_err(no)?,
            vig: from_value(v["vig"].clone()).map_err(no)?,
            tables: from_value(v["tables"].clone()).map_err(no)?,
            path: None,
        })
    }
}

/// A LENS.csv of `wave rays`. The table has no light, so a beam, one field on the axis and the wavelengths are chosen.
fn from_table(file: &Path, text: &str) -> Result<(Lens, String), String> {
    let at = file.display().to_string();
    let t = reconcile::read_from(&at, text)?;
    if t.dropped {
        return Err(format!("{at}: the last line has no line end, so the file may be cut"));
    }
    if t.surfaces.len() > MOST_SURFACES {
        return Err(format!("{at}: more than {MOST_SURFACES} surfaces"));
    }
    let cell = |v: Option<f64>| v.map_or(String::new(), |v| if v.is_finite() { short(v) } else { "inf".into() });
    let surfaces: Vec<Surface> = t
        .surfaces
        .iter()
        .map(|s| {
            let [r, th, semi, k] = s.values;
            Surface { radius: cell(r), thickness: cell(th), glass: if s.glass == "AIR" { String::new() } else { s.glass.clone() }, aperture: cell(semi), clips: semi.is_some(), conic: k.unwrap_or(0.), asph: vec![] }
        })
        .collect();
    // The index table that stands beside it: example-lens.csv goes with example-index.csv, and any lens with index.csv.
    let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut tables: BTreeMap<String, Vec<(f64, f64)>> = BTreeMap::new();
    let mut waves: Vec<f64> = vec![];
    for other in [name.replace("lens", "index"), "index.csv".into()] {
        let other = file.with_file_name(other);
        if other == file || !other.is_file() {
            continue;
        }
        let other_at = other.display().to_string();
        let rows = super::super::tab::read(&other_at, &read_text(&other_at)?)?;
        if rows.head != ["glass", "wavelength_nm", "index"] {
            continue;
        }
        for (_, row) in &rows.rows {
            if let (Some(w), Some(v)) = (number(&row[1]), number(&row[2]).filter(|v| (1. ..=5.).contains(v))) {
                tables.entry(row[0].to_uppercase()).or_default().push((w, v));
                if !waves.iter().any(|x| (x - w).abs() <= 1e-6) && waves.len() < 12 {
                    waves.push(w);
                }
            }
        }
        break;
    }
    if waves.is_empty() {
        waves.push(587.6);
    }
    let semi = surfaces.first().and_then(|s| number(&s.aperture));
    let diameter = semi.map_or(10., |v| short(v * 1.6).parse().unwrap_or(10.));
    let lens = Lens {
        name,
        surfaces,
        stop: 0,
        object: None,
        beam: short(diameter),
        fields: "0".into(),
        wavelengths: waves.iter().map(|v| short(*v)).collect::<Vec<_>>().join(" "),
        weights: vec![1.; waves.len()],
        vig: vec![],
        tables,
        path: None,
    };
    let note = format!("A table has no light: the beam is {} mm, the field is on the axis, the stop is surface 1. Change them above the table.", lens.beam);
    Ok((lens, note))
}

/// Whether a text is a lens that `open` takes, by what is in it.
pub fn is_lens(file: &Path, text: &str) -> bool {
    if file.extension().is_some_and(|e| e.eq_ignore_ascii_case("zmx")) {
        return true;
    }
    let head = text.trim_start_matches('\u{feff}').lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#')).unwrap_or_default().to_lowercase();
    let names: Vec<&str> = head.split(',').map(str::trim).collect();
    ["surface", "radius_mm", "thickness_mm", "glass", "semi_diameter_mm"].iter().all(|n| names.contains(n))
}

/// The lens and what it was before, for undo and redo.
#[derive(Clone, Debug)]
pub struct History {
    now: Lens,
    /// Which lens it is, by number. One that takes the place of another lens has the next one.
    which: u64,
    /// Each lens by its number as it was last saved or opened. None for one that was brought back: it is in no file.
    saved: BTreeMap<u64, Lens>,
    /// The steps, each with the number of its lens.
    before: Vec<(u64, Lens)>,
    after: Vec<(u64, Lens)>,
    /// Which cell was typed in last: letters typed one after the other in one cell are one step.
    last: Option<u64>,
}

const STEPS: usize = 200;

impl History {
    pub fn new(lens: Lens) -> History {
        History { saved: BTreeMap::from([(0, lens.clone())]), now: lens, which: 0, before: vec![], after: vec![], last: None }
    }

    pub fn now(&self) -> &Lens {
        &self.now
    }

    /// Whether the lens is another one than in its file, or than the one that Wave began it with.
    pub fn unsaved(&self) -> bool {
        self.saved.get(&self.which) != Some(&self.now)
    }

    /// The lens was brought back from last time: it is in no file.
    pub fn not_saved(&mut self) {
        self.saved.remove(&self.which);
    }

    /// A change. With the same `cell` as the change before, it is part of that step.
    pub fn change(&mut self, cell: Option<u64>, how: impl FnOnce(&mut Lens)) {
        let mut next = self.now.clone();
        how(&mut next);
        if next == self.now {
            return;
        }
        if cell.is_none() || cell != self.last {
            self.step(self.which, next);
        } else {
            self.now = next;
        }
        self.after.clear();
        self.last = cell;
    }

    /// The next lens is one step. The oldest step goes when there are many, but never the last one of a lens that is in no file.
    fn step(&mut self, which: u64, next: Lens) {
        self.before.push((std::mem::replace(&mut self.which, which), std::mem::replace(&mut self.now, next)));
        if self.before.len() > STEPS {
            let left = self.left();
            if let Some(old) = (0..self.before.len()).find(|i| !left.contains(i)) {
                self.before.remove(old);
            }
        }
    }

    /// The last step of each lens that another one took the place of, and that is in no file, oldest first.
    pub fn left(&self) -> Vec<usize> {
        let next = |i: usize| self.before.get(i + 1).map_or(self.which, |s| s.0);
        self.before.iter().enumerate().filter(|(i, s)| s.0 != next(*i) && self.saved.get(&s.0) != Some(&s.1)).map(|(i, _)| i).collect()
    }

    /// Undo up to the newest lens of [`History::left`]. False when there is none.
    pub fn undo_to_left(&mut self) -> bool {
        let Some(to) = self.left().last().copied() else { return false };
        while self.before.len() > to {
            self.undo();
        }
        true
    }

    /// All lenses that are in no file, for the draft that the window keeps: the oldest first and the one in front last. None when
    /// there is none.
    pub fn to_draft(&self) -> Option<String> {
        let front = self.unsaved().then_some(&self.now);
        let mut all: Vec<String> = self.left().into_iter().map(|i| &self.before[i].1).chain(front).map(Lens::to_draft).collect();
        if all.len() > 1 { Some(json!(all).to_string()) } else { all.pop() }
    }

    /// The lenses of a draft, in the order of [`History::to_draft`].
    pub fn from_draft(text: &str) -> Result<Vec<Lens>, String> {
        if !text.starts_with('[') {
            return Ok(vec![Lens::from_draft(text)?]);
        }
        let all: Vec<String> = serde_json::from_str(text).map_err(|e| format!("the draft: {e}"))?;
        all.iter().map(|l| Lens::from_draft(l)).collect()
    }

    /// Another lens in the place of this one, as it was opened or as Wave begins it. That is a step too.
    pub fn replace(&mut self, lens: Lens) {
        if lens != self.now {
            let last = self.before.iter().map(|s| s.0).max().unwrap_or(0).max(self.which);
            self.step(last + 1, lens);
            self.after.clear();
            self.last = None;
        }
        self.saved.insert(self.which, self.now.clone());
    }

    /// The place that Save wrote to. It is no step of its own. All steps of this lens have it from now on, or Undo would bring the
    /// file of before back and the next Save would write over that one. The steps of another lens keep theirs, unless it is this
    /// file, which holds that lens no more: Save asks where that one goes.
    pub fn saved_at(&mut self, file: PathBuf) {
        let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let which = self.which;
        let others = self.before.iter_mut().chain(self.after.iter_mut()).filter(|s| s.0 != which).map(|s| &mut s.1);
        for l in others.chain(self.saved.values_mut()).filter(|l| l.path.as_ref() == Some(&file)) {
            l.path = None;
        }
        let steps = self.before.iter_mut().chain(self.after.iter_mut()).filter(|s| s.0 == which).map(|s| &mut s.1);
        for l in steps.chain(std::iter::once(&mut self.now)) {
            l.name.clone_from(&name);
            l.path = Some(file.clone());
        }
        self.saved.insert(which, self.now.clone());
        self.last = None;
    }

    pub fn can_undo(&self) -> bool {
        !self.before.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.after.is_empty()
    }

    pub fn undo(&mut self) {
        if let Some((which, l)) = self.before.pop() {
            self.after.push((std::mem::replace(&mut self.which, which), std::mem::replace(&mut self.now, l)));
            self.last = None;
        }
    }

    pub fn redo(&mut self) {
        if let Some((which, l)) = self.after.pop() {
            self.before.push((std::mem::replace(&mut self.which, which), std::mem::replace(&mut self.now, l)));
            self.last = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, within: f64) -> bool {
        (a - b).abs() <= within
    }

    #[test]
    fn a_new_lens_has_the_focal_length_of_the_lens_makers_formula_and_a_focused_image() {
        let l = Lens::new_design();
        let a = l.answer().unwrap();
        // 1/f = (n-1) (1/R1 - 1/R2 + (n-1) t / (n R1 R2)), n of N-BK7 at 587.6 nm = 1.5168.
        let n = 1.5168;
        let f = 1. / ((n - 1.) * (1. / 60. + 1. / 360. + (n - 1.) * 5. / (n * 60. * -360.)));
        assert!(close(a.focal.unwrap(), f, 0.05), "{:?} against {f}", a.focal);
        assert!(close(a.fnumber.unwrap(), f / 20., 0.01));
        assert_eq!(a.spots.len(), 3);
        let on_axis = a.spots[0].spot.as_ref().unwrap().0;
        assert!(on_axis > 0. && on_axis < 100., "{on_axis}");
        assert!(a.drawing.lines.iter().filter(|l| matches!(l.0, Ink::Ray(_, true))).count() == 15 && a.drawing.glass.len() == 1);
        // Moved away from the focus the spot grows.
        let mut off = l.clone();
        let t = number(&off.surfaces[1].thickness).unwrap();
        off.set_cell(1, Column::Thickness, &short(t + 8.));
        assert!(off.answer().unwrap().spots[0].spot.as_ref().unwrap().0 > on_axis * 2.);
    }

    #[test]
    fn a_cell_that_cannot_be_read_is_named_and_gives_no_numbers() {
        let mut l = Lens::new_design();
        l.set_cell(0, Column::Radius, "6o");
        assert!(l.answer().unwrap_err().starts_with("surface 1: the radius"));
        l.set_cell(0, Column::Radius, "60");
        l.set_cell(0, Column::Glass, "unobtanium");
        assert!(l.answer().unwrap_err().contains("UNOBTANIUM is not known"));
        l.set_cell(0, Column::Glass, "f2");
        assert!(l.answer().is_ok());
        l.set_light(Light::Beam, "0");
        assert!(l.answer().unwrap_err().starts_with("beam diameter"));
    }

    #[test]
    fn an_aperture_that_is_typed_stops_rays() {
        let mut l = Lens::new_design();
        l.set_cell(1, Column::Aperture, "5");
        assert!(l.answer().unwrap().spots[0].spot.as_ref().unwrap().2 > 0);
    }

    #[test]
    fn a_saved_lens_is_opened_again_as_it_was_and_the_command_line_reads_it() {
        for lens in [Lens::new_design(), Lens::doublet()] {
            let text = lens.to_zmx().unwrap();
            let back = Lens::from_zmx("a.zmx", &text).unwrap();
            let (a, b) = (lens.answer().unwrap(), back.answer().unwrap());
            assert!(close(a.focal.unwrap(), b.focal.unwrap(), 1e-4), "{text}");
            assert!(close(a.spots[2].spot.as_ref().unwrap().0, b.spots[2].spot.as_ref().unwrap().0, 0.01));
            assert_eq!((back.surfaces.len(), back.stop, &back.fields, &back.wavelengths), (lens.surfaces.len(), lens.stop, &lens.fields, &lens.wavelengths));
            let dir = std::env::temp_dir().join(format!("wave-editor-{}-{}", std::process::id(), lens.surfaces.len()));
            std::fs::create_dir_all(&dir).unwrap();
            let file = dir.join("a.zmx");
            std::fs::write(&file, &text).unwrap();
            let out = crate::run(&["zmx".to_string(), file.display().to_string()]);
            // Exit 5 is read and traced with a number left Not checked: the wavefront of the single lens is too steep.
            assert!(out.code == 0 || out.code == 5, "{}{}", out.stdout, out.stderr);
            assert!(out.stdout.contains("First order focal length") && !out.stdout.contains("not supported"), "{}", out.stdout);
            assert_eq!(Lens::open(&file).unwrap().0.surfaces, back.surfaces);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// The cell of a field has 6 decimals. The vignetting of a field with more goes with it into the trace and the saved file.
    #[test]
    fn the_vignetting_of_a_field_with_many_decimals_is_kept() {
        let text = Lens::new_design().to_zmx().unwrap();
        let open = |more: &str| Lens::from_zmx("a.zmx", &text.replace("YFLN 0 2 4\n", &format!("YFLN 0 2 4.123456789\n{more}"))).unwrap();
        let (bare, lens) = (open(""), open("VCYN 0 0 0.3\n"));
        assert_eq!(lens.fields, "0 2 4.123457");
        let rms = |l: &Lens| l.answer().unwrap().spots[2].spot.as_ref().unwrap().0;
        assert!((rms(&lens) - rms(&bare)).abs() > 0.1, "the pupil of the last field is smaller: {} and {}", rms(&lens), rms(&bare));
        let saved = lens.to_zmx().unwrap();
        assert!(saved.contains("VCYN 0 0 0.3\n"), "{saved}");
    }

    /// A draft has every cell as it stands, also those that no .zmx file can hold. One that an older Wave kept is read too.
    #[test]
    fn a_draft_keeps_the_cells_that_cannot_be_read() {
        let mut l = Lens::doublet();
        l.set_cell(0, Column::Radius, "-");
        l.set_cell(1, Column::Glass, "unobtanium");
        l.set_light(Light::Fields, "0 2 x");
        assert!(l.to_zmx().is_err());
        assert_eq!(Lens::from_draft(&l.to_draft()).unwrap(), l);
        let old = Lens::new_design();
        assert_eq!(Lens::from_draft(&old.to_zmx().unwrap()).unwrap().surfaces, old.surfaces);
        assert!(Lens::from_draft("{}").is_err() && Lens::from_draft("half a lens").is_err());
    }

    #[test]
    fn a_tilted_lens_is_not_opened_for_editing() {
        let e = Lens::from_zmx("periscope.zmx", include_str!("../../example/periscope.zmx")).unwrap_err();
        assert!(e.contains("cannot be edited here"), "{e}");
    }

    #[test]
    fn a_table_is_opened_with_the_index_table_beside_it() {
        let dir = std::env::temp_dir().join(format!("wave-editor-table-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (lens, index) = (dir.join("my-lens.csv"), dir.join("my-index.csv"));
        std::fs::write(&lens, "surface,radius_mm,thickness_mm,glass,semi_diameter_mm\n1,50,4,house,10\n2,inf,95,air,10\n").unwrap();
        std::fs::write(&index, "glass,wavelength_nm,index\nhouse,550,1.5\n").unwrap();
        assert!(is_lens(&lens, &std::fs::read_to_string(&lens).unwrap()));
        let (l, note) = Lens::open(&lens).unwrap();
        assert!(note.is_some_and(|n| n.contains("field is on the axis")));
        // A plano-convex lens: f = R / (n - 1).
        assert!(close(l.answer().unwrap().focal.unwrap(), 100., 0.01));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn surfaces_are_added_and_removed_and_undone() {
        let mut h = History::new(Lens::new_design());
        let start = h.now().clone();
        h.change(None, |l| l.insert_after(0));
        assert_eq!((h.now().surfaces.len(), h.now().surfaces[0].thickness.as_str()), (3, "2.5"));
        h.change(None, |l| l.remove(1));
        assert_eq!(h.now().surfaces[0].thickness, "5");
        // Letters typed in one cell are one step.
        for text in ["6", "61", "61.5"] {
            h.change(Some(7), |l| l.set_cell(0, Column::Radius, text));
        }
        h.undo();
        assert_eq!(h.now().surfaces[0].radius, "60");
        h.redo();
        assert_eq!(h.now().surfaces[0].radius, "61.5");
        h.undo();
        h.undo();
        h.undo();
        assert_eq!(h.now(), &start);
        assert!(!h.can_undo() && h.can_redo());
    }

    /// Undo and Redo after Save as stay with the file that was written last. Another lens has its own file, and a lens that was
    /// never saved has none, also when both began as the same new lens.
    #[test]
    fn the_steps_of_a_lens_have_the_file_it_was_saved_to_last() {
        let at = |h: &History| h.now().path.as_ref().map(|p| p.display().to_string());
        let mut h = History::new(Lens::new_design());
        h.change(None, |l| l.set_cell(0, Column::Radius, "70"));
        h.saved_at("first.zmx".into());
        h.change(None, |l| l.set_cell(0, Column::Radius, "80"));
        h.undo();
        h.saved_at("second.zmx".into());
        h.undo();
        assert_eq!((at(&h).as_deref(), h.now().name.as_str()), (Some("second.zmx"), "second.zmx"));
        h.redo();
        h.redo();
        assert_eq!((at(&h).as_deref(), h.now().surfaces[0].radius.as_str()), (Some("second.zmx"), "80"));
        h.replace(Lens::new_design());
        assert_eq!(at(&h), None);
        h.change(None, |l| l.set_cell(0, Column::Radius, "90"));
        h.replace(Lens::new_design());
        h.saved_at("third.zmx".into());
        h.undo();
        assert_eq!(at(&h), None, "a lens that was not saved does not get the file of the next one");
        h.undo();
        h.undo();
        assert_eq!(at(&h).as_deref(), Some("second.zmx"));
    }

    /// A lens that is in no file stays within Undo, however many steps the next one has. A file that another lens was written over
    /// is not its file any more: Save would write over that one in turn.
    #[test]
    fn a_lens_that_was_not_saved_stays_behind_the_next_one() {
        let mut h = History::new(Lens::new_design());
        h.saved_at("a.zmx".into());
        h.change(None, |l| l.set_cell(0, Column::Radius, "80"));
        h.replace(Lens::doublet());
        for i in 0..STEPS + 50 {
            h.change(None, |l| l.set_cell(0, Column::Radius, &format!("{}", 100 + i)));
        }
        h.saved_at("a.zmx".into());
        while h.can_undo() && h.now().surfaces.len() == 3 {
            h.undo();
        }
        assert_eq!((h.now().surfaces.len(), h.now().surfaces[0].radius.as_str()), (2, "80"));
        assert_eq!(h.now().path, None);
    }

    /// The draft has each lens that is in no file, and no other one.
    #[test]
    fn a_draft_has_all_lenses_that_are_in_no_file() {
        let mut h = History::new(Lens::new_design());
        assert_eq!(h.to_draft(), None);
        h.change(None, |l| l.set_cell(0, Column::Radius, "-"));
        let first = h.now().clone();
        h.replace(Lens::doublet());
        assert_eq!(History::from_draft(&h.to_draft().unwrap()).unwrap(), [first.clone()]);
        h.replace(Lens::new_design());
        h.change(None, |l| l.set_cell(0, Column::Radius, "90"));
        assert_eq!(History::from_draft(&h.to_draft().unwrap()).unwrap(), [first.clone(), h.now().clone()]);
        h.saved_at("b.zmx".into());
        assert!(h.undo_to_left());
        assert_eq!(h.now(), &first);
        h.saved_at("c.zmx".into());
        assert!(h.to_draft().is_none() && !h.undo_to_left());
        assert!(History::from_draft("[1]").is_err());
    }
}
