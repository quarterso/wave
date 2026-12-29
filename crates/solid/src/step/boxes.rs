//! A STEP file of boxes in an assembly, written out in full: products, uses with their places, and each box as a closed
//! B-rep of six planes. For examples whose mass can be worked out by hand, and for tests.

/// One kind of box: its name, its sides along x, y and z from its own corner, in millimetres, and a density that the file
/// gives for it, in g/cm³, with the name of its material.
pub struct Piece<'a> {
    pub name: &'a str,
    pub size: [f64; 3],
    pub density: Option<(f64, &'a str)>,
}

/// One use in an assembly: which box or which assembly before it (the boxes first, then the assemblies), where its own
/// origin goes (mm), and which way its z and x axes point.
pub struct Put {
    pub piece: usize,
    pub at: [f64; 3],
    pub z: [f64; 3],
    pub x: [f64; 3],
}

struct W {
    out: String,
    n: u32,
}

impl W {
    fn add(&mut self, e: String) -> u32 {
        self.n += 1;
        self.out += &format!("#{}={e};\n", self.n);
        self.n
    }
}

/// A number as STEP writes it: 200. and 0.5 and 1E-5.
fn num(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e15 { format!("{}.", v as i64) } else { format!("{v:?}").replace('e', "E") }
}

fn triple(v: [f64; 3]) -> String {
    format!("({},{},{})", num(v[0]), num(v[1]), num(v[2]))
}

/// An assembly: its name and its uses. One may use boxes and the assemblies before it.
pub struct Group<'a> {
    pub name: &'a str,
    pub puts: Vec<Put>,
}

/// The STEP text (AP214) of these boxes and assemblies. The last assembly is the top one.
pub fn boxes(pieces: &[Piece], groups: &[Group]) -> String {
    let mut w = W { out: String::new(), n: 0 };
    let app = w.add("APPLICATION_CONTEXT('automotive design')".into());
    w.add(format!("APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#{app})"));
    let pc = w.add(format!("PRODUCT_CONTEXT('',#{app},'mechanical')"));
    let pdc = w.add(format!("PRODUCT_DEFINITION_CONTEXT('part definition',#{app},'design')"));
    let mm = w.add("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))".into());
    let rad = w.add("(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.))".into());
    let sr = w.add("(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())".into());
    let ctx = w.add(format!("(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNIT_ASSIGNED_CONTEXT((#{mm},#{rad},#{sr}))REPRESENTATION_CONTEXT('3D','3D'))"));
    let gram = w.add("(MASS_UNIT()NAMED_UNIT(*)SI_UNIT($,.GRAM.))".into());
    let cm = w.add("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.CENTI.,.METRE.))".into());
    let g = w.add(format!("DERIVED_UNIT_ELEMENT(#{gram},1.)"));
    let c3 = w.add(format!("DERIVED_UNIT_ELEMENT(#{cm},-3.)"));
    let g_cm3 = w.add(format!("DERIVED_UNIT((#{g},#{c3}))"));
    let plain = w.add("REPRESENTATION_CONTEXT('','')".into());
    let product = |w: &mut W, n: &str| {
        let p = w.add(format!("PRODUCT('{n}','{n}','',(#{pc}))"));
        let f = w.add(format!("PRODUCT_DEFINITION_FORMATION('','',#{p})"));
        let d = w.add(format!("PRODUCT_DEFINITION('design','',#{f},#{pdc})"));
        let s = w.add(format!("PRODUCT_DEFINITION_SHAPE('','',#{d})"));
        (d, s)
    };
    let origin = |w: &mut W, label: &str, at: [f64; 3], z: [f64; 3], x: [f64; 3]| {
        let p = w.add(format!("CARTESIAN_POINT('{label}',{})", triple(at)));
        let a = w.add(format!("DIRECTION('z of {label}',{})", triple(z)));
        let b = w.add(format!("DIRECTION('x of {label}',{})", triple(x)));
        w.add(format!("AXIS2_PLACEMENT_3D('{label}',#{p},#{a},#{b})"))
    };
    let mut parts = vec![];
    for (k, b) in pieces.iter().enumerate() {
        let (pd, pds) = product(&mut w, b.name);
        let own = origin(&mut w, &format!("origin of {}", b.name), [0.; 3], [0., 0., 1.], [1., 0., 0.]);
        let s = b.size;
        let corner = |i: usize| [if i & 1 > 0 { s[0] } else { 0. }, if i & 2 > 0 { s[1] } else { 0. }, if i & 4 > 0 { s[2] } else { 0. }];
        let vertex: Vec<u32> = (0..8).map(|i| {
            let p = w.add(format!("CARTESIAN_POINT('',{})", triple(corner(i))));
            w.add(format!("VERTEX_POINT('',#{p})"))
        }).collect();
        // Each side seen from outside, its corners going round to the left.
        let sides: [([usize; 4], [f64; 3]); 6] = [([0, 2, 3, 1], [0., 0., -1.]), ([4, 5, 7, 6], [0., 0., 1.]), ([0, 1, 5, 4], [0., -1., 0.]), ([2, 6, 7, 3], [0., 1., 0.]), ([0, 4, 6, 2], [-1., 0., 0.]), ([1, 3, 7, 5], [1., 0., 0.])];
        let mut edges: std::collections::HashMap<(usize, usize), u32> = Default::default();
        let mut faces = vec![];
        for (corners, out) in sides {
            let mut oriented = vec![];
            for i in 0..4 {
                let (a, b) = (corners[i], corners[(i + 1) % 4]);
                let key = (a.min(b), a.max(b));
                let e = match edges.get(&key) {
                    Some(e) => *e,
                    None => {
                        let (p, q) = (corner(key.0), corner(key.1));
                        let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
                        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                        let pt = w.add(format!("CARTESIAN_POINT('',{})", triple(p)));
                        let dir = w.add(format!("DIRECTION('',{})", triple(d.map(|x| x / l))));
                        let v = w.add(format!("VECTOR('',#{dir},{})", num(l)));
                        let line = w.add(format!("LINE('',#{pt},#{v})"));
                        let e = w.add(format!("EDGE_CURVE('',#{},#{},#{line},.T.)", vertex[key.0], vertex[key.1]));
                        edges.insert(key, e);
                        e
                    }
                };
                oriented.push(w.add(format!("ORIENTED_EDGE('',*,*,#{e},{})", if a < b { ".T." } else { ".F." })));
            }
            let lp = w.add(format!("EDGE_LOOP('',({}))", oriented.iter().map(|o| format!("#{o}")).collect::<Vec<_>>().join(",")));
            let bound = w.add(format!("FACE_OUTER_BOUND('',#{lp},.T.)"));
            let across = if out[0].abs() > 0.5 { [0., 1., 0.] } else { [1., 0., 0.] };
            let at = origin(&mut w, "", corner(corners[0]), out, across);
            let plane = w.add(format!("PLANE('',#{at})"));
            faces.push(w.add(format!("ADVANCED_FACE('',(#{bound}),#{plane},.T.)")));
        }
        let shell = w.add(format!("CLOSED_SHELL('',({}))", faces.iter().map(|f| format!("#{f}")).collect::<Vec<_>>().join(",")));
        let solid = w.add(format!("MANIFOLD_SOLID_BREP('{}',#{shell})", b.name));
        let rep = w.add(format!("ADVANCED_BREP_SHAPE_REPRESENTATION('{}',(#{own},#{solid}),#{ctx})", b.name));
        w.add(format!("SHAPE_DEFINITION_REPRESENTATION(#{pds},#{rep})"));
        if let Some((d, material)) = b.density {
            w.add(format!("MATERIAL_DESIGNATION('{material}',(#{pds}))"));
            let prop = w.add(format!("PROPERTY_DEFINITION('material property','density of part {k}',#{pds})"));
            let item = w.add(format!("MEASURE_REPRESENTATION_ITEM('density',POSITIVE_RATIO_MEASURE({}),#{g_cm3})", num(d)));
            let r = w.add(format!("REPRESENTATION('density',(#{item}),#{plain})"));
            w.add(format!("PROPERTY_DEFINITION_REPRESENTATION(#{prop},#{r})"));
        }
        parts.push((pd, rep, own));
    }
    let names: Vec<&str> = pieces.iter().map(|p| p.name).chain(groups.iter().map(|g| g.name)).collect();
    for g in groups {
        let (top, top_pds) = product(&mut w, g.name);
        let own = origin(&mut w, &format!("origin of {}", g.name), [0.; 3], [0., 0., 1.], [1., 0., 0.]);
        let mut items = vec![own];
        for (k, u) in g.puts.iter().enumerate() {
            items.push(origin(&mut w, &format!("use {} in {}", k + 1, g.name), u.at, u.z, u.x));
        }
        let top_rep = w.add(format!("SHAPE_REPRESENTATION('{}',({}),#{ctx})", g.name, items.iter().map(|i| format!("#{i}")).collect::<Vec<_>>().join(",")));
        w.add(format!("SHAPE_DEFINITION_REPRESENTATION(#{top_pds},#{top_rep})"));
        for (k, u) in g.puts.iter().enumerate() {
            let (pd, rep, child) = parts[u.piece];
            let nauo = w.add(format!("NEXT_ASSEMBLY_USAGE_OCCURRENCE('use {}','{}','',#{top},#{pd},$)", k + 1, names[u.piece]));
            let pds = w.add(format!("PRODUCT_DEFINITION_SHAPE('','',#{nauo})"));
            let idt = w.add(format!("ITEM_DEFINED_TRANSFORMATION('','',#{child},#{})", items[k + 1]));
            let rel = w.add(format!("(REPRESENTATION_RELATIONSHIP('','',#{rep},#{top_rep})REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION(#{idt})SHAPE_REPRESENTATION_RELATIONSHIP())"));
            w.add(format!("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION(#{rel},#{pds})"));
        }
        parts.push((top, top_rep, own));
    }
    let name = groups.last().map_or("boxes", |g| g.name);
    format!("ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('boxes for a hand sum'),'2;1');\nFILE_NAME('{name}','2026-12-22T00:00:00',('Quarter'),('Quarter'),'Quarter','Quarter','');\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN {{ 1 0 10303 214 1 1 1 1 }}'));\nENDSEC;\nDATA;\n{}ENDSEC;\nEND-ISO-10303-21;\n", w.out)
}
