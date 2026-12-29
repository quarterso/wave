//! The text of a STEP file: numbered entities, each with a name and its values.

use crate::fast::Map;

use crate::vec::{D, dcross, ddot, dsub};

#[derive(Debug, Clone, PartialEq)]
pub enum P<'a> {
    /// `$` or `*`
    None,
    Num(f64),
    Text(&'a str),
    /// `.T.`, without its dots
    Word(&'a str),
    Ref(u32),
    List(Vec<P<'a>>),
    Typed(&'a str, Vec<P<'a>>),
}

impl<'a> P<'a> {
    pub fn id(&self) -> Option<u32> {
        if let P::Ref(i) = self { Some(*i) } else { None }
    }
    pub fn num(&self) -> Option<f64> {
        match self {
            P::Num(n) => Some(*n),
            P::Typed(_, v) => v.first()?.num(),
            _ => None,
        }
    }
    pub fn yes(&self) -> bool {
        !matches!(self, P::Word("F"))
    }
    pub fn list(&self) -> Option<&[P<'a>]> {
        if let P::List(l) = self { Some(l) } else { None }
    }
    pub fn text(&self) -> Option<&'a str> {
        if let P::Text(t) = self { Some(t) } else { None }
    }
    pub fn nums(&self) -> Vec<f64> {
        self.list().unwrap_or_default().iter().filter_map(P::num).collect()
    }
    /// Every entity that this value names, at any depth.
    pub fn refs(&self, out: &mut Vec<u32>) {
        match self {
            P::Ref(i) => out.push(*i),
            P::List(l) | P::Typed(_, l) => l.iter().for_each(|x| x.refs(out)),
            _ => {}
        }
    }
}

/// One name with its values, or several for an entity that is more than one thing.
pub type Entity<'a> = Vec<(&'a str, Vec<P<'a>>)>;

pub struct File<'a> {
    pub all: Map<u32, Entity<'a>>,
    /// The entities of each name, in the order of the file.
    pub named: std::collections::HashMap<&'a str, Vec<u32>>,
}

struct Reader<'a> {
    s: &'a str,
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn skip(&mut self) {
        while let Some(c) = self.b.get(self.at) {
            if c.is_ascii_whitespace() {
                self.at += 1;
            } else if self.b[self.at..].starts_with(b"/*") {
                self.at = self.s[self.at..].find("*/").map_or(self.b.len(), |n| self.at + n + 2);
            } else {
                break;
            }
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip();
        self.b.get(self.at).copied()
    }

    fn eat(&mut self, c: u8) -> bool {
        let yes = self.peek() == Some(c);
        self.at += yes as usize;
        yes
    }

    fn while_(&mut self, ok: impl Fn(u8) -> bool) -> &'a str {
        let from = self.at;
        while self.b.get(self.at).is_some_and(|c| ok(*c)) {
            self.at += 1;
        }
        self.s.get(from..self.at).unwrap_or("")
    }

    fn values(&mut self, deep: usize) -> Option<Vec<P<'a>>> {
        let mut out = vec![];
        if deep > 32 || !self.eat(b'(') {
            return None;
        }
        loop {
            match self.peek()? {
                b')' => {
                    self.at += 1;
                    return Some(out);
                }
                b',' => self.at += 1,
                _ => out.push(self.value(deep)?),
            }
        }
    }

    fn value(&mut self, deep: usize) -> Option<P<'a>> {
        match self.peek()? {
            b'$' | b'*' => {
                self.at += 1;
                Some(P::None)
            }
            b'#' => {
                self.at += 1;
                Some(P::Ref(self.while_(|c| c.is_ascii_digit()).parse().ok()?))
            }
            b'(' => Some(P::List(self.values(deep + 1)?)),
            b'\'' => {
                self.at += 1;
                let from = self.at;
                loop {
                    self.at += self.b[self.at..].iter().position(|c| *c == b'\'')?;
                    if self.b.get(self.at + 1) == Some(&b'\'') {
                        self.at += 2;
                        continue;
                    }
                    self.at += 1;
                    return Some(P::Text(self.s.get(from..self.at - 1).unwrap_or("")));
                }
            }
            b'"' => {
                self.at += 1;
                let t = self.while_(|c| c != b'"');
                self.at += 1;
                Some(P::Text(t))
            }
            b'.' if !self.b.get(self.at + 1).is_some_and(u8::is_ascii_digit) => {
                self.at += 1;
                let w = self.while_(|c| c != b'.' && c != b')');
                self.at += 1;
                Some(P::Word(w))
            }
            c if c.is_ascii_digit() || matches!(c, b'+' | b'-' | b'.') => Some(P::Num(self.while_(|c| c.is_ascii_digit() || matches!(c, b'+' | b'-' | b'.' | b'E' | b'e')).trim_end_matches('.').parse().ok()?)),
            c if c.is_ascii_alphabetic() || c == b'!' => {
                let name = self.while_(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'!'));
                Some(P::Typed(name, self.values(deep + 1)?))
            }
            _ => None,
        }
    }
}

impl<'a> File<'a> {
    pub fn parse(s: &'a str) -> Result<File<'a>, String> {
        if !s.trim_start().starts_with("ISO-10303-21") {
            return Err("It is not a STEP file.".into());
        }
        let mut r = Reader { s, b: s.as_bytes(), at: s.find("DATA").ok_or("It has no data.")? };
        let (mut all, mut named): (Map<u32, Entity>, std::collections::HashMap<&str, Vec<u32>>) = (crate::fast::map(s.len() / 60), Default::default());
        // Every entity begins with "#n =". Anything else between them is passed over.
        while let Some(n) = r.b.get(r.at..).and_then(|b| b.iter().position(|c| *c == b'#')) {
            r.at += n + 1;
            let Ok(id) = r.while_(|c| c.is_ascii_digit()).parse::<u32>() else { continue };
            if !r.eat(b'=') {
                continue;
            }
            let mut e: Entity = vec![];
            if r.eat(b'(') {
                while r.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
                    let Some(P::Typed(n, v)) = r.value(0) else { break };
                    e.push((n, v));
                }
            } else if let Some(P::Typed(n, v)) = r.value(0) {
                e.push((n, v));
            }
            for (n, _) in &e {
                named.entry(n).or_default().push(id);
            }
            all.insert(id, e);
        }
        if all.is_empty() {
            return Err("It has no data.".into());
        }
        Ok(File { all, named })
    }

    /// The name and the values of an entity that is one thing.
    pub fn one(&self, id: u32) -> Option<(&'a str, &[P<'a>])> {
        let e = self.all.get(&id)?;
        e.first().map(|(n, p)| (*n, p.as_slice()))
    }

    /// The values that an entity has under this name.
    pub fn part(&self, id: u32, name: &str) -> Option<&[P<'a>]> {
        self.all.get(&id)?.iter().find(|e| e.0 == name).map(|e| e.1.as_slice())
    }

    pub fn each(&self, name: &str) -> impl Iterator<Item = (u32, &[P<'a>])> {
        self.named.get(name).into_iter().flatten().filter_map(move |i| Some((*i, self.part(*i, name)?)))
    }

    pub fn point(&self, id: u32) -> Option<D> {
        let v = self.part(id, "CARTESIAN_POINT")?.get(1)?.nums();
        (!v.is_empty() && v.iter().all(|x| x.is_finite())).then(|| [v[0], v.get(1).copied().unwrap_or(0.), v.get(2).copied().unwrap_or(0.)])
    }

    pub fn direction(&self, id: u32) -> Option<D> {
        let v = self.part(id, "DIRECTION")?.get(1)?.nums();
        (v.len() >= 2).then(|| norm([v[0], v[1], v.get(2).copied().unwrap_or(0.)]))
    }

    pub fn vertex(&self, id: u32) -> Option<D> {
        self.point(self.part(id, "VERTEX_POINT")?.get(1)?.id()?)
    }

    pub fn frame(&self, id: u32) -> Option<Frame> {
        let (name, p) = self.one(id)?;
        let at = self.point(p.get(1)?.id()?)?;
        let way = |i: usize| p.get(i).and_then(P::id).and_then(|i| self.direction(i));
        let (z, x) = if name == "AXIS2_PLACEMENT_2D" { ([0., 0., 1.], way(2)) } else { (way(2).unwrap_or([0., 0., 1.]), way(3)) };
        Some(Frame::new(at, z, x))
    }
}

pub fn norm(a: D) -> D {
    let l = ddot(a, a).sqrt();
    if l > 0. { a.map(|x| x / l) } else { a }
}

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub at: D,
    pub x: D,
    pub y: D,
    pub z: D,
}

impl Frame {
    pub const STILL: Frame = Frame { at: [0.; 3], x: [1., 0., 0.], y: [0., 1., 0.], z: [0., 0., 1.] };

    pub fn new(at: D, z: D, x: Option<D>) -> Frame {
        let z = norm(z);
        let x = x.filter(|x| ddot(dcross(z, *x), dcross(z, *x)) > 1e-16).unwrap_or(if z[0].abs() < 0.9 { [1., 0., 0.] } else { [0., 1., 0.] });
        let k = ddot(x, z);
        let x = norm(dsub(x, z.map(|c| c * k)));
        Frame { at, x, y: dcross(z, x), z }
    }

    /// A point of this frame, in the space around it.
    pub fn put(&self, p: D) -> D {
        [0, 1, 2].map(|k| self.at[k] + self.x[k] * p[0] + self.y[k] * p[1] + self.z[k] * p[2])
    }

    /// A point of the space, in this frame.
    pub fn of(&self, p: D) -> D {
        let q = dsub(p, self.at);
        [ddot(q, self.x), ddot(q, self.y), ddot(q, self.z)]
    }

    /// First `inner`, then this one.
    pub fn after(&self, inner: &Frame) -> Frame {
        let turn = |v: D| dsub(self.put(v), self.at);
        Frame { at: self.put(inner.at), x: turn(inner.x), y: turn(inner.y), z: turn(inner.z) }
    }

    pub fn back(&self) -> Frame {
        Frame { at: self.of([0.; 3]), x: [self.x[0], self.y[0], self.z[0]], y: [self.x[1], self.y[1], self.z[1]], z: [self.x[2], self.y[2], self.z[2]] }
    }
}
