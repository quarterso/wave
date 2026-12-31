//! What `wave zmx` answers for a lens with coordinate breaks or tilted surfaces. Every number comes from exact rays through the tilted
//! lens, except where a line says otherwise. What only has a meaning for a lens that is round about one axis is not worked out, and a
//! note says so.

use super::super::tilt;
use super::*;

/// The words of a coordinate break in the list of surfaces.
pub(super) fn words(r: &Raw, unit: f64) -> String {
    let p = &r.parm;
    let order = if p[5] == 0. { "decentre first" } else { "tilt first" };
    format!("coordinate break, decentre x {} y {} mm, tilt x {} y {} z {} deg, {order}, thickness {} mm", fmt(p[0] * unit), fmt(p[1] * unit), fmt(p[2]), fmt(p[3]), fmt(p[4]), fmt(r.disz * unit))
}

/// The change of axes of a coordinate break: PARM 1 and 2 are the decentres in x and y, 3 to 5 the tilts about x, y and z in degrees,
/// 6 the order. None when nothing moves.
pub(super) fn turn(r: &Raw, unit: f64) -> Option<tilt::Turn> {
    let p = &r.parm;
    (r.kind == "COORDBRK" && p[..5].iter().any(|v| *v != 0.)).then(|| tilt::Turn::new(p[0] * unit, p[1] * unit, [p[2], p[3], p[4]], p[5] != 0.))
}

/// The move that makes a flat surface the plane z = x PARM 1 + y PARM 2.
pub(super) fn slant(r: &Raw) -> Option<Pose> {
    (r.kind == "TILTSURF" && (r.parm[0] != 0. || r.parm[1] != 0.)).then(|| {
        let ax = r.parm[1].atan();
        Pose { ax, ay: -(r.parm[0] * ax.cos()).atan(), ..Pose::default() }
    })
}

fn point(p: V3) -> String {
    format!("x {}, y {}, z {}", d3(p[0]), d3(p[1]), d3(p[2]))
}

/// Two lengths, across x and across y, as one when they are the same.
fn pair(v: [Option<f64>; 2], skew: bool) -> String {
    let one = |v: Option<f64>| v.map_or("none".to_string(), |v| format!("{} mm", d3(v)));
    match v {
        [None, None] => "none".into(),
        [Some(a), Some(b)] if (a - b).abs() <= 1e-6 * a.abs().max(b.abs()) => format!("{} mm", d3((a + b) / 2.)),
        [a, b] if skew => format!("{} and {}, in two directions that are neither x nor y", one(a), one(b)),
        [a, b] => format!("{} across x, {} across y", one(a), one(b)),
    }
}

/// Where the surfaces stand and the first order data, from rays close to the axis ray.
pub(super) fn first_order(sys: &Sys, ns: &[f64], wave: f64, object: Option<f64>) -> Vec<Item> {
    let (zs, drawn) = sys.places();
    let places = tilt::frames(sys);
    let mut items = vec![];
    for (i, s) in sys.surfs.iter().enumerate().filter(|x| x.1.turn.is_none()) {
        items.push(Item::tagged("Place", &format!("surface {}", s.name), V::Pass, format!("{} mm, its axis along {}", point(places[i].point([0., 0., zs[i]])), point(places[i].way([0., 0., 1.])))));
    }
    let end = places[places.len() - 1];
    items.push(Item::tagged("Place", "image", V::Pass, format!("{} mm, its axis along {}", point(end.point([0., 0., drawn])), point(end.way([0., 0., 1.])))));
    let open = tilt::open(sys);
    let axis = match tilt::axis(&open, ns) {
        Ok(a) if a.d[2].abs() > 1e-9 => a,
        Ok(_) => return with(items, Item::nc("first order", "the axis ray runs along the image plane".into())),
        Err(e) => return with(items, Item::nc("first order", format!("the axis ray is among the rays that {}", e.word()))),
    };
    let mut first = |what: &str, text: String| items.push(Item::tagged("First order", what, V::Pass, text));
    let to = (drawn - axis.p[2]) / axis.d[2];
    let q = [axis.p[0] + to * axis.d[0], axis.p[1] + to * axis.d[1]];
    let leaves = end.way(axis.d);
    let turned = leaves[0].hypot(leaves[1]).atan2(leaves[2]).to_degrees();
    first("axis ray", format!("meets the image at x {} mm, y {} mm; it leaves along {}, {} deg from where it came in", d3(q[0]), d3(q[1]), point(leaves), d3(turned)));
    first("image distance", format!("{} mm along the axis ray from the last surface, {} mm from surface 1", d3(to), d3(axis.long + to)));
    first("object", length_words(object.unwrap_or(f64::INFINITY)));
    match tilt::pencil(&open, ns, &axis, None) {
        Ok(light) => {
            let f = light.focal();
            first("focal length", if f == [None, None] { "none: the lens has no power".into() } else { format!("{} at {} nm", pair(f, light.skew()), fmt(wave)) });
            let near = match object {
                None => Ok(light),
                Some(d) => tilt::pencil(&open, ns, &axis, Some(-d)),
            };
            match near {
                Ok(near) => first("back focus", format!("{} along the axis ray from the last surface", pair(near.foci(), near.skew()))),
                Err(e) => items.push(Item::nc("back focus", format!("rays beside the axis ray {}", e.word()))),
            }
        }
        Err(e) => items.push(Item::nc("focal length", format!("rays beside the axis ray {}", e.word()))),
    }
    items
}

fn with(mut items: Vec<Item>, one: Item) -> Vec<Item> {
    items.push(one);
    items
}

/// All that the answer needs.
pub(super) struct Job<'a> {
    pub f: &'a File,
    pub text: &'a str,
    pub head: &'a str,
    pub sys: Sys,
    pub setup: Setup,
    pub weights: Vec<f64>,
    pub want: &'a Asked,
    pub items: Vec<Item>,
    pub notes: Vec<String>,
    pub json: bool,
    pub to: Option<String>,
    pub save_zmx: Option<String>,
    /// Whether a lens or index table was asked for.
    pub tables: bool,
}

/// The reference sphere of one field, about the point where its chief ray meets the image, through the exit pupil.
#[allow(clippy::too_many_arguments)]
fn ball(sys: &Sys, s: &Setup, ns: &[f64], zp: f64, field: f64, z: f64, exit: Option<V3>) -> Result<Sphere, String> {
    let (centre, d) = tilt::chief(sys, s, ns, zp, field, z).map_err(|e| format!("the chief ray is among the rays that {}", e.word()))?;
    let far = Sphere { centre, radius: 1e5, before: true };
    let Some(p) = exit else { return Ok(far) };
    let away = [centre[0] - p[0], centre[1] - p[1], centre[2] - p[2]];
    let radius = away.iter().map(|v| v * v).sum::<f64>().sqrt();
    if !(radius > 1e-6) {
        return Err("the exit pupil lies on the image, so there is no reference sphere".into());
    }
    // An exit pupil very far away is taken 100 m away, which changes nothing that is shown.
    Ok(if radius < 1e5 { Sphere { centre, radius, before: away[0] * d[0] + away[1] * d[1] + away[2] * d[2] > 0. } } else { far })
}

pub(super) fn work(job: Job) -> Result<Outcome, String> {
    let Job { f, text, head, sys, setup: mut s, weights, want, mut items, mut notes, json, to, save_zmx, tables } = job;
    let refused = |e: String, mut items: Vec<Item>, notes: &[String]| {
        items.push(Item::nc("not supported", e));
        Ok(finish(&format!("{head} No ray was traced."), notes, &items, json))
    };
    if !want.design.is_empty() {
        return refused("the optimization of a lens with tilts or decentres; it aims at numbers of a lens that is round about one axis".into(), items, &notes);
    }
    let ready = beam(f, &sys, &s).and_then(|b| {
        s.beam = b;
        (s.fields, s.vig) = fields(f, &sys, &s)?;
        Ok((pupil(&sys, &s)?, plane(&sys, &s)?))
    });
    let (zp, z0) = match ready {
        Ok(x) => x,
        Err(e) => return refused(e, items, &notes),
    };
    let ns = sys.indices(s.waves[0])?;
    let open = tilt::open(&sys);
    let axis = match tilt::axis(&open, &ns) {
        Ok(a) => a,
        Err(e) => return refused(format!("a lens whose axis ray is among the rays that {}", e.word()), items, &notes),
    };

    // The pupils.
    items.push(Item::tagged("First order", "entrance pupil", V::Pass, format!("diameter {} mm, {} mm from surface 1, with the tilts left out", d3(s.beam), d3(zp))));
    let exits = match tilt::pencil(&open, &ns, &axis, Some(zp)) {
        Ok(p) => {
            let v = p.foci();
            let place = if v == [None, None] { "at infinity".to_string() } else { format!("{} along the axis ray from the last surface", pair(v, p.skew())) };
            items.push(Item::tagged("First order", "exit pupil", V::Pass, place));
            v
        }
        Err(e) => {
            items.push(Item::nc("exit pupil", format!("rays beside the axis ray {}. The reference spheres are taken with a pupil far away", e.word())));
            [None; 2]
        }
    };
    if let Ok(light) = tilt::pencil(&open, &ns, &axis, None) {
        let n = light.focal().map(|v| v.map(|v| d3(v.abs() / s.beam)));
        match n {
            [Some(a), Some(b)] if a == b => items.push(Item::tagged("First order", "f-number", V::Pass, format!("{a} (focal length over entrance pupil)"))),
            [Some(a), Some(b)] if !light.skew() => items.push(Item::tagged("First order", "f-number", V::Pass, format!("{a} across x, {b} across y (focal length over entrance pupil)"))),
            [Some(a), Some(b)] => items.push(Item::tagged("First order", "f-number", V::Pass, format!("{a} and {b} (focal lengths over entrance pupil)"))),
            _ => {}
        }
    }
    let known: Vec<f64> = exits.iter().flatten().copied().filter(|v| v.abs() < 1e5).collect();
    let exit = (!known.is_empty()).then(|| {
        let l = known.iter().sum::<f64>() / known.len() as f64;
        [axis.p[0] + l * axis.d[0], axis.p[1] + l * axis.d[1], axis.p[2] + l * axis.d[2]]
    });
    if f.fnum.is_some() || f.field_type == 2 {
        let v = sys.focal(&ns).map_or("none".to_string(), |v| format!("{} mm", d3(v)));
        notes.push(format!("The f-number or image height of the file is turned into a beam or an angle with the focal length without tilts, {v}."));
    }

    // Whether the light goes through the middle of the stop. Field 0 is needed for the relative illumination too.
    let aimed = want.aim || f.aim;
    let mut all = s.fields.clone();
    if !all.contains(&0.) {
        all.push(0.);
    }
    let plain = s.clone();
    for field in &all {
        let shown = s.fields.contains(field);
        let name = field_name(&s, *field);
        if aimed {
            match tilt::aim(&open, &plain, &ns, zp, *field) {
                Some(to) => {
                    let shift = to.map(|v| v / (s.beam / 2.));
                    match s.vig.iter_mut().find(|v| v.0 == *field) {
                        Some((_, v)) => {
                            v[0] += shift[0];
                            v[1] += shift[1];
                        }
                        None => s.vig.push((*field, [shift[0], shift[1], 0., 0.])),
                    }
                    if shown {
                        items.push(Item::tagged("Stop", &name, V::Pass, format!("aimed: the beam was moved by x {} mm, y {} mm in the entrance pupil, so that its middle passes the middle of the stop", d3(to[0]), d3(to[1]))));
                    }
                }
                None if shown => items.push(Item::nc(&format!("stop {name}"), "no ray through the middle of the stop was found; the numbers of this field are for light that is not aimed".into())),
                None => {}
            }
        } else if shown {
            match tilt::stop_miss(&open, &plain, &ns, zp, *field) {
                Ok((miss, radius)) if miss <= 0.02 * radius => items.push(Item::tagged("Stop", &name, V::Pass, format!("the chief ray passes {} mm from the middle of the stop", d3(miss)))),
                Ok((miss, radius)) => items.push(Item::nc(&format!("stop {name}"), format!("the chief ray passes {} mm from the middle of the stop, where the beam has a radius of {} mm. The numbers of this field are for that light. With the cell aim stop the beam is moved to the middle", d3(miss), d3(radius)))),
                Err(e) => items.push(Item::nc(&format!("stop {name}"), format!("the chief ray is among the rays that {}", e.word()))),
            }
        }
    }
    if aimed {
        notes.push("Aimed at the stop: the middle of the beam only. Its size stays that of the entrance pupil.".into());
    }

    // Spots.
    let mut traced = vec![];
    for v in &s.fields {
        match (cloud(&sys, &s, &weights, *v, z0, COARSE), cloud(&sys, &s, &weights, *v, z0, FINE)) {
            (Ok(a), Ok(b)) => traced.push((a, b)),
            (Err(e), _) | (_, Err(e)) => return refused(format!("a spot: {e}"), items, &notes),
        }
    }
    let (coarse, clouds): (Vec<Cloud>, Vec<Cloud>) = traced.into_iter().unzip();
    let dz = if s.focus == Focus::Best {
        let hits: Vec<Hits> = clouds.iter().map(|c| Hits { at: c.hits.at.clone(), blocked: 0, lost: None }).collect();
        best(&hits)
    } else {
        0.
    };
    let z = z0 + dz;
    for (i, c) in clouds.iter().enumerate() {
        let name = field_name(&s, s.fields[i]);
        let ((mx, my), rms, far) = c.spot(dz);
        let out = if c.hits.blocked > 0 { format!("; {} rays stopped by an aperture", c.hits.blocked) } else { String::new() };
        items.push(Item::tagged("Spot", &name, V::Pass, format!("rms radius {} um, farthest ray {} um, centroid at x {} mm, y {} mm{out}", um(rms), um(far), d3(mx), d3(my))));
        match tilt::chief(&sys, &s, &ns, zp, s.fields[i], z) {
            Ok((h, _)) => items.push(Item::tagged("Chief ray", &name, V::Pass, format!("meets the image at x {} mm, y {} mm", d3(h[0]), d3(h[1])))),
            Err(e) => items.push(Item::nc(&format!("chief ray {name}"), format!("it is among the rays that {}", e.word()))),
        }
        let (r50, r80) = (encircled(c, dz, 0.5), encircled(c, dz, 0.8));
        items.push(Item::tagged("Encircled", &name, V::Pass, format!("50 % of the rays within {} um of the centroid, 80 % within {} um", um(r50), um(r80))));
        if let Some(lim) = want.ee80 {
            items.push(judged(&format!("ee80 {name}"), encircled(&coarse[i], dz, 0.8), r80, lim));
        }
        if let Some(lim) = want.lim {
            items.push(judged(&format!("spot rms {name}"), coarse[i].spot(dz).1, rms, lim));
        }
        match tilt::lines(&sys, &s, &ns, zp, s.fields[i], z) {
            Some(([a, b], true)) => items.push(Item::tagged("Field curves", &name, V::Pass, format!("tangential focus {} mm, sagittal {} mm from the image plane, along its axis", d3(b), d3(a)))),
            Some(([a, b], false)) => items.push(Item::tagged("Field curves", &name, V::Pass, format!("the two foci of a thin bundle are {} mm and {} mm from the image plane, along its axis; they do not lie along x and y", d3(a), d3(b)))),
            None => items.push(Item::nc(&format!("field curves {name}"), "a thin bundle has no two foci here".into())),
        }
        if want.distortion.is_some() {
            items.push(Item::nc(&format!("distortion {name}"), "a lens with tilts has no paraxial image to hold the chief ray against".into()));
        }
    }

    // Wavefronts.
    let sampled = |field: f64, ball: &Sphere, grid: usize| s.waves.iter().map(|w| zwave::front(&sys, &s, *w, zp, field, ball, grid)).collect::<Result<Vec<Front>, String>>();
    let mut waves_of: Vec<Option<(Sphere, Vec<Front>)>> = vec![];
    let mut upright = true;
    for field in &s.fields {
        let name = field_name(&s, *field);
        let made = ball(&sys, &s, &ns, zp, *field, z, exit).and_then(|ball| {
            let mut fronts = sampled(*field, &ball, zwave::GRID)?;
            if too_steep(&fronts) {
                fronts = sampled(*field, &ball, zwave::FINE_GRID)?;
                if !too_steep(&fronts) {
                    notes.push(format!("{name}: the wavefront is steep, so it was sampled on {} rays across the pupil instead of {}.", zwave::FINE_GRID, zwave::GRID));
                }
            }
            Ok((ball, fronts))
        });
        match made {
            Err(e) => {
                items.push(Item::nc(&format!("wavefront {name}"), e));
                waves_of.push(None);
            }
            Ok((ball, fronts)) => {
                let same = fronts.iter().all(|f| f.turned() <= 0.02);
                upright &= same;
                judge_front(&mut items, &name, &fronts, &weights, want, same);
                waves_of.push(Some((ball, fronts)));
            }
        }
    }
    let middle = ball(&sys, &s, &ns, zp, 0., z, exit).and_then(|b| zwave::front(&sys, &s, s.waves[0], zp, 0., &b, zwave::GRID)).map(|f| f.solid());
    for (field, made) in s.fields.iter().zip(&waves_of) {
        let name = field_name(&s, *field);
        match (&middle, made) {
            (Ok(axis), Some((_, fronts))) if *axis > 0. => {
                let share = fronts[0].solid() / axis;
                items.push(Item::tagged("Illumination", &name, V::Pass, format!("{} % of that at field 0, without losses in the glass and at its surfaces", d3(100. * share))));
                if let Some(lim) = want.light {
                    items.push(Item::new(&format!("relative illumination {name}"), if Op::Ge.holds(share, lim) { V::Pass } else { V::Fail }, format!("{} % against >= {} %", d3(100. * share), fmt(100. * lim))));
                }
            }
            _ => items.push(Item::nc(&format!("relative illumination {name}"), "no wavefront here or at field 0".into())),
        }
    }

    notes.push("A lens with tilts or decentres: places are in the axes of the object with the origin where surface 1 of the file stands, and image points in the axes of the image. Focal lengths and foci are those of rays close to the axis ray.".into());
    notes.push("Not worked out for such a lens: Seidel sums and third order waves, distortion, longitudinal aberration, colour focus shift, the Airy radius, tolerances and optimization.".into());
    if !upright {
        notes.push("At a field where the image is turned against the pupil, tangential and sagittal have no fixed direction and no MTF is worked out; the picture has no MTF curves then. The ray fans show only the error along y for a fan along y, and along x for a fan along x.".into());
    }
    notes.push("Wavefront and Strehl ratio are at the first wavelength, with piston and tilt taken out. MTF is the diffraction MTF of all wavelengths together, scalar theory, even light over the pupil, along y (tangential) and x (sagittal) of the image plane.".into());
    let zs = sys.places().0;
    let l = zs.len() - 1;
    notes.push(format!("Image plane {} mm behind surface {} along its axis.", d3(z - zs[l]), sys.surfs[l].name));

    if want.widths.any() {
        items.push(Item::nc("tolerances", "a tolerance run of a lens with tilts or decentres is not supported".into()));
    }
    if tables {
        items.push(Item::nc("tables", "the lens table has no tilts or decentres, so no table is written".into()));
    }
    if let Some(p) = &save_zmx {
        if items.iter().any(|i| i.v == V::Fail) {
            notes.push(format!("{p} was not written, because a limit does not hold."));
        } else {
            let mut end = sys.clone();
            end.surfs[l].t = z - zs[l];
            write_new(p, &zdesign::rewrite(text, &sys, &end, f.unit))?;
            notes.push(format!("Lens file written to {p}."));
        }
    }
    if let Some(p) = to {
        let semis: Vec<f64> = sys.surfs.iter().enumerate().map(|(i, x)| if x.semi < 1e8 { x.semi } else { f.surfs[i + 1].diam * f.unit }).collect();
        let layout = tilt::drawing(&sys, &s, &semis, z)?;
        let shape = (text_at(20., 12., "Longitudinal aberration, field curves against the field and distortion are not drawn for a lens with tilts."), 30.);
        write_new(&p, &picture(&sys, &s, layout, &clouds, &waves_of, &weights, &shape, z0, dz, upright)?)?;
    }
    Ok(finish(head, &notes, &items, json))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOP: &str = "MODE SEQ\nUNIT MM\nENPD 10\nFTYP 0 0 1 1\nXFLN 0\nYFLN 0\nWAVM 1 0.55 1\nPWAV 1\nSURF 0\n  TYPE STANDARD\n  DISZ INFINITY\n";

    fn opened(surfaces: &str) -> (File, Sys) {
        let f = read(&format!("{TOP}{surfaces}")).unwrap();
        assert!(f.lens_bad.is_empty() && f.ray_bad.is_empty(), "{:?} {:?}", f.lens_bad, f.ray_bad);
        let sys = system(&f, Index::from([("G".to_string(), vec![(550., 1.5)])]));
        (f, sys)
    }

    fn light(stop: usize) -> Setup {
        Setup { waves: vec![550.], beam: 10., object: None, fields: vec![0.], stop, focus: Focus::Drawn, vignetting: true, vig: vec![] }
    }

    /// A plate of d = 10 mm, n = 1.5 at i = 30 deg: sin i' = 1/3, and the light is moved by d sin i (1 - cos i / (n cos i'))
    /// = 5 (1 - 0.8660254 / 1.4142136) = 1.938138 mm. The plate leans so that its back stands at y = -5 mm; the light goes to y = -1.938138.
    #[test]
    fn a_tilted_plate_moves_the_light_sideways_and_does_not_turn_it() {
        let (_, sys) = opened("SURF 1\n  TYPE COORDBRK\n  PARM 3 30\n  DISZ 0\nSURF 2\n  STOP\n  TYPE STANDARD\n  GLAS G 0 0\n  DISZ 10\nSURF 3\n  DISZ 0\nSURF 4\n  TYPE COORDBRK\n  PARM 3 -30\n  DISZ 20\nSURF 5\n  DISZ 0\n");
        assert!(sys.tilted);
        let ns = sys.indices(550.).unwrap();
        let (h, d) = tilt::chief(&sys, &light(1), &ns, 0., 0., sys.places().1).unwrap();
        let places = tilt::frames(&sys);
        let at = places[3].point(h);
        assert!((at[1] + 1.938138).abs() < 1e-6 && at[0].abs() < 1e-12, "{at:?}");
        assert!((d[2] - 1.).abs() < 1e-12 && d[1].abs() < 1e-12);
        // The optical path from surface 1 to a plane across the light: n d / cos i' in the plate.
        let a = tilt::axis(&tilt::open(&sys), &ns).unwrap();
        assert!((a.long - 10. / (8_f64 / 9.).sqrt()).abs() < 1e-9);
    }

    /// A mirror given by its two tangents. The expected direction is the reflection at the normal (-tan x, -tan y, 1).
    #[test]
    fn a_tilted_surface_is_the_plane_of_its_two_tangents() {
        let (_, sys) = opened("SURF 1\n  STOP\n  TYPE TILTSURF\n  PARM 1 0.2\n  PARM 2 -0.3\n  GLAS MIRROR 0 0\n  DISZ -10\nSURF 2\n  DISZ 0\n");
        let (_, h, w) = step(&sys.surfs[0], 0., [2., 3., -50.], [0., 0., 1.], 1., None).unwrap();
        // z = 0.2 x 2 - 0.3 x 3 = -0.5. The normal is (-0.2, 0.3, 1) / sqrt 1.13, and the light leaves along z - 2 (z n) n.
        assert!((h[2] + 0.5).abs() < 1e-12, "{h:?}");
        assert!((w[0] - 0.4 / 1.13).abs() < 1e-12 && (w[1] + 0.6 / 1.13).abs() < 1e-12 && (w[2] - (1. - 2. / 1.13)).abs() < 1e-12, "{w:?}");
    }

    /// A paraboloid decentred by 20 mm still brings all light that is parallel to its axis to its focus.
    #[test]
    fn a_decentred_paraboloid_has_a_perfect_spot_and_wavefront() {
        let (_, sys) = opened("SURF 1\n  TYPE COORDBRK\n  PARM 2 20\n  DISZ 0\nSURF 2\n  STOP\n  TYPE STANDARD\n  CURV -0.005\n  CONI -1\n  GLAS MIRROR 0 0\n  DISZ -100\nSURF 3\n  DISZ 0\n");
        let (s, ns) = (light(1), [1.; 2]);
        let z = plane(&sys, &s).unwrap();
        let ((x, y), rms, _) = cloud(&sys, &s, &[1.], 0., z, FINE).unwrap().spot(0.);
        assert!(rms < 1e-9 && x.abs() < 1e-9 && y.abs() < 1e-9, "{rms} {x} {y}");
        let sphere = ball(&sys, &s, &ns, 0., 0., z, None).unwrap();
        let front = zwave::front(&sys, &s, 550., 0., 0., &sphere, zwave::GRID).unwrap();
        assert!(front.quality().0 < 1e-3, "{:?}", front.quality());
        assert!(front.turned() < 0.02);
        // The stop goes with the mirror, so the light on the axis passes 20 mm beside its middle, and aimed light does not.
        assert!((tilt::stop_miss(&sys, &s, &ns, 0., 0.).unwrap().0 - 20.).abs() < 1e-9);
        assert!((tilt::aim(&sys, &s, &ns, 0., 0.).unwrap()[1] - 20.).abs() < 1e-6);
    }

    #[test]
    fn a_plane_across_a_tilted_mirror_that_does_nothing_stops_no_ray() {
        // The plane stands 1 mm before the middle of a mirror at 45 deg, so half the beam of 10 mm meets the mirror before it.
        let (_, sys) = opened("SURF 1\n  STOP\n  DISZ 50\nSURF 2\n  DISZ 1\nSURF 3\n  TYPE COORDBRK\n  PARM 3 45\n  DISZ 0\nSURF 4\n  GLAS MIRROR 0 0\n  DISZ 0\nSURF 5\n  TYPE COORDBRK\n  PARM 3 45\n  DISZ -30\nSURF 6\n  DISZ 0\n");
        let c = cloud(&sys, &light(0), &[1.], 0., sys.places().1, COARSE).unwrap();
        assert_eq!(c.hits.blocked, 0);
        // Parallel light stays parallel: the farthest ray is 5 mm out.
        assert!((c.spot(0.).2 - 5.).abs() < 1e-9);
    }

    #[test]
    fn a_break_in_which_nothing_moves_leaves_a_centred_lens() {
        let (_, sys) = opened("SURF 1\n  STOP\n  CURV 0.02\n  GLAS G 0 0\n  DISZ 4\nSURF 2\n  TYPE COORDBRK\n  PARM 6 1\n  DISZ 1\nSURF 3\n  DISZ 90\nSURF 4\n  DISZ 0\n");
        assert!(!sys.tilted && sys.surfs.iter().all(|s| s.turn.is_none()));
        // Glass goes on through the break: 5 mm in all.
        assert_eq!(sys.indices(550.).unwrap(), [1.5, 1.5, 1.]);
    }

    #[test]
    fn what_a_break_cannot_be_is_named() {
        let bad = |surfaces: &str| read(&format!("{TOP}{surfaces}")).unwrap();
        let f = bad("SURF 1\n  TYPE COORDBRK\n  PARM 3 135\nSURF 2\n  STOP\nSURF 3\n");
        assert!(f.lens_bad.iter().any(|w| w.contains("more than 90 deg")), "{:?}", f.lens_bad);
        let f = bad("SURF 1\n  STOP\nSURF 2\n  TYPE COORDBRK\n  PARM 3 5\n");
        assert!(f.lens_bad.iter().any(|w| w.contains("the object or the image")), "{:?}", f.lens_bad);
        let f = bad("SURF 1\n  STOP\nSURF 2\nSURF 3\n  TYPE TILTSURF\n  PARM 2 0.1\n");
        assert!(f.ray_bad.iter().any(|w| w.contains("image surface")), "{:?}", f.ray_bad);
    }
}
