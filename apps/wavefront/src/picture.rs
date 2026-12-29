//! The pictures that `wave edge` reads: PNG, TIFF and JPEG, 8 or 16 bit, turned the way that their orientation tag says.
//!
//! What would give a wrong MTF without a sign is refused: a picture with transparent parts, a JPEG that ends too early, the small preview inside a raw
//! file of a camera, and a picture straight from a sensor with a colour filter.
//!
//! A JPEG rounds the detail of each block of 8 x 8 pixels to steps, which stand in the file. `Pressed` turns them into a doubt of the MTF. By the
//! definition of the transform (ITU-T T.81, A.3.3) a step of the brightness by C has at u half waves in a block a coefficient of at most
//! C MTF(f) / (root 2 sin(pi f)), with f = u / 16 cycles for a pixel: 1/4 x 1/root 2 x 8 rows, times the sum of a cosine from any place to the end of the
//! block, which is at most 1 / (2 sin(pi f)). It is rounded by half a step q at the most, so the MTF is off by at most q root 2 sin(pi f) / (2 C).
//!
//! In a copy of the method in Python, with the JPEG files of a library that is not ours, 330 edges with noise and quality 60 to 96 held their true MTF50
//! within the doubt in 94 to 100 % of cases. The doubt was 0.02 cy/px wide at quality 96 and 0.09 at 60.

use std::f64::consts::PI;
use std::io::Cursor;

use tiff::decoder::DecodingResult;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::JpegDecoder;

/// The most pixels of a picture: a small file can claim a huge one.
const MOST: u64 = 100_000_000;

/// What can be typed after `channel`.
pub const CHANNELS: [&str; 4] = ["red", "green", "blue", "luminance"];
pub const LUMINANCE: usize = 3;
/// The luminance of linear light with the primaries of sRGB: Y = 0.2126 R + 0.7152 G + 0.0722 B (IEC 61966-2-1 and ITU-R BT.709).
pub const WEIGHTS: [f64; 3] = [0.2126, 0.7152, 0.0722];

pub enum Numbers {
    Eight(Vec<u8>),
    Sixteen(Vec<u16>),
}

pub struct Picture {
    pub w: usize,
    pub h: usize,
    /// 1 or 3.
    pub channels: usize,
    v: Numbers,
    /// The SHA-256 of the file.
    pub sum: String,
    /// How strongly a JPEG was compressed.
    pub packed: Option<Packed>,
    /// What a reader has to know about the file.
    pub notes: Vec<String>,
}

impl Picture {
    /// The number in the file, 0 to 1. For the luminance the weighted mean of the three, which serves to look at and never for the MTF.
    pub fn at(&self, x: usize, y: usize, c: usize) -> f64 {
        if c == LUMINANCE {
            return WEIGHTS.iter().enumerate().map(|(c, w)| w * self.at(x, y, c)).sum();
        }
        let i = (y * self.w + x) * self.channels + c;
        match &self.v {
            Numbers::Eight(v) => f64::from(v[i]) / 255.,
            Numbers::Sixteen(v) => f64::from(v[i]) / 65535.,
        }
    }

    /// A sum over the size and the numbers of the picture, by the public method FNV-1a. A picture of 8 bit has the same one after it was saved in 16.
    pub fn pixels(&self) -> u64 {
        let mut sum = 0xCBF2_9CE4_8422_2325_u64;
        let mut add = |v: u64| sum = (sum ^ v).wrapping_mul(0x0100_0000_01B3);
        add(self.w as u64);
        add(self.channels as u64);
        match &self.v {
            Numbers::Eight(v) => v.iter().for_each(|x| add(u64::from(*x) * 257)),
            Numbers::Sixteen(v) => v.iter().for_each(|x| add(u64::from(*x))),
        }
        sum
    }

    pub fn sixteen(&self) -> bool {
        matches!(self.v, Numbers::Sixteen(_))
    }

    /// The picture made smaller by a whole number, each pixel the mean of those it is made of: width, height and the numbers from 0 to 1.
    pub fn small(&self, step: usize, c: usize) -> (usize, usize, Vec<f64>) {
        let (sw, sh) = (self.w.div_ceil(step), self.h.div_ceil(step));
        let mut out = Vec::with_capacity(sw * sh);
        for y in 0..sh {
            for x in 0..sw {
                let (mut sum, mut n) = (0_f64, 0_f64);
                for v in y * step..((y + 1) * step).min(self.h) {
                    for u in x * step..((x + 1) * step).min(self.w) {
                        sum += self.at(u, v, c);
                        n += 1.;
                    }
                }
                out.push(sum / n);
            }
        }
        (sw, sh, out)
    }

    /// The channel that is read, from what was typed.
    pub fn channel(&self, typed: Option<usize>) -> Result<usize, String> {
        match (self.channels, typed) {
            (1, None) => Ok(0),
            (1, Some(_)) => Err("the picture is grey and has no channels".into()),
            (_, Some(c)) => Ok(c),
            (_, None) => Err("the picture is in colour: say channel luminance, red, green or blue".into()),
        }
    }

    /// Whether neighbouring pixels differ in a fixed pattern of two by two all over the picture, as behind the colour filter of a sensor: in the
    /// middle of all blocks of 8 x 8 pixels one of the three patterns of period two is over 4 % of the light. An edge or noise does not do that.
    fn mosaic(&self) -> bool {
        let (across, down) = (self.w / 8, self.h / 8);
        // About 4000 blocks are enough.
        let skip = ((across * down) as f64 / 4000.).sqrt().ceil().max(1.) as usize;
        let mut blocks: Vec<(f64, [f64; 3])> = vec![];
        for j in (0..down).step_by(skip) {
            for i in (0..across).step_by(skip) {
                let mut s = [0_f64; 4];
                for y in 0..8 {
                    for x in 0..8 {
                        s[2 * (y % 2) + x % 2] += self.at(8 * i + x, 8 * j + y, 0);
                    }
                }
                blocks.push((s.iter().sum(), [s[0] + s[3] - s[1] - s[2], s[0] + s[2] - s[1] - s[3], s[0] + s[1] - s[2] - s[3]]));
            }
        }
        let top = blocks.iter().map(|b| b.0).fold(0., f64::max);
        let lit: Vec<&(f64, [f64; 3])> = blocks.iter().filter(|b| b.0 > 0.05 * top).collect();
        lit.len() >= 20
            && (0..3).any(|k| {
                let mut part: Vec<f64> = lit.iter().map(|b| b.1[k] / b.0).collect();
                part.sort_by(|a, b| a.total_cmp(b));
                part[part.len() / 2].abs() > 0.04
            })
    }
}

fn fits(path: &str, w: u64, h: u64) -> Result<(), String> {
    if w.saturating_mul(h) > MOST {
        return Err(format!("{path}: a picture of {w} x {h} pixels is too large; cut out the part with the edge"));
    }
    Ok(())
}

/// The numbers without their last channel, when that one is full everywhere. Else how many pixels are not.
fn opaque<T: Copy + PartialEq>(v: &[T], channels: usize, full: T) -> Result<Vec<T>, usize> {
    let clear = v.chunks_exact(channels).filter(|p| p[channels - 1] != full).count();
    if clear > 0 {
        return Err(clear);
    }
    Ok(v.chunks_exact(channels).flat_map(|p| p[..channels - 1].iter().copied()).collect())
}

/// The picture as it is meant to be seen. The orientation says where the first row and the first column of the file belong (TIFF 6.0, tag 274, and the
/// same in Exif): 6 is the first row on the right and the first column at the top, a quarter turn clockwise.
fn turned<T: Copy>(v: &[T], w: usize, h: usize, channels: usize, orientation: u32) -> Vec<T> {
    let (nw, nh) = if orientation >= 5 { (h, w) } else { (w, h) };
    let mut out = Vec::with_capacity(v.len());
    for y in 0..nh {
        for x in 0..nw {
            let (from_x, from_y) = match orientation {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (y, h - 1 - x),
                7 => (w - 1 - y, h - 1 - x),
                8 => (w - 1 - y, x),
                _ => (x, y),
            };
            let i = (from_y * w + from_x) * channels;
            out.extend_from_slice(&v[i..i + channels]);
        }
    }
    out
}

/// The tags in the first directory of a TIFF or of an Exif block, each with its first number when that is a whole one of 16 or 32 bits. Empty when the
/// directory cannot be read, and for a BigTIFF.
fn tags(b: &[u8]) -> Vec<(u16, u32)> {
    let big = b.starts_with(b"MM");
    let two = |at: usize| b.get(at..at + 2).map(|x| if big { u16::from_be_bytes([x[0], x[1]]) } else { u16::from_le_bytes([x[0], x[1]]) });
    let four = |at: usize| b.get(at..at + 4).map(|x| if big { u32::from_be_bytes([x[0], x[1], x[2], x[3]]) } else { u32::from_le_bytes([x[0], x[1], x[2], x[3]]) });
    let read = || -> Option<Vec<(u16, u32)>> {
        if two(2)? != 42 {
            return None;
        }
        let from = four(4)? as usize;
        (0..usize::from(two(from)?))
            .map(|i| {
                let e = from + 2 + 12 * i;
                // Kind 3 is a number of 16 bits, and it lies at the beginning of its four bytes.
                let v = if two(e + 2)? == 3 { u32::from(two(e + 8)?) } else { four(e + 8)? };
                Some((two(e)?, v))
            })
            .collect()
    };
    read().unwrap_or_default()
}

/// 1 to 8. A tag that is missing or says something else turns nothing.
fn orientation(tags: &[(u16, u32)]) -> u32 {
    tags.iter().find(|t| t.0 == 274).map(|t| t.1).filter(|o| (1..=8).contains(o)).unwrap_or(1)
}

const FILTER: &str = "Read as one grey picture its MTF would be wrong. Make a colour picture of it first, linear and in 16 bit, and say channel luminance. Or save one colour of the filter as a grey picture of half the width and height: one cycle for a pixel of that picture is half a cycle for a pixel of the sensor";

/// What a TIFF says about itself that makes it no plain picture.
fn raw(path: &str, tags: &[(u16, u32)]) -> Result<(), String> {
    let has = |t: u16| tags.iter().any(|x| x.0 == t);
    let is = |t: u16, v: u32| tags.iter().any(|x| x.0 == t && x.1 == v);
    // 32803 and 33422: TIFF/EP (ISO 12234-2) and DNG, a picture behind a colour filter and the pattern of the filter. 277: numbers for each pixel.
    if is(262, 32803) || has(33422) && !is(277, 3) {
        return Err(format!("{path} is a picture straight from a sensor with a colour filter. {FILTER}"));
    }
    // 50706: the version of DNG. 254: the first bit marks a smaller copy of another picture in the file.
    if has(50706) || tags.iter().any(|t| t.0 == 254 && t.1 & 1 == 1) {
        return Err(format!("{path} looks like a raw file of a camera, whose first picture is a small preview. Save it from the raw converter as a linear TIFF of 16 bit"));
    }
    // 6 and 7: JPEG data inside the TIFF.
    if is(259, 6) || is(259, 7) {
        return Err(format!("{path}: the TIFF holds a compressed JPEG. Save it as a TIFF without compression, or take the JPEG itself"));
    }
    Ok(())
}

type Decoded = (usize, usize, usize, Numbers);

/// The channels of the picture and whether the last one says how transparent it is.
fn without_alpha(path: &str, w: usize, h: usize, channels: usize, v: Numbers) -> Result<Decoded, String> {
    let bare = match &v {
        Numbers::Eight(v) => opaque(v, channels, u8::MAX).map(Numbers::Eight),
        Numbers::Sixteen(v) => opaque(v, channels, u16::MAX).map(Numbers::Sixteen),
    };
    bare.map(|v| (w, h, channels - 1, v)).map_err(|n| format!("{path}: {n} pixel{} transparent, so the picture is not whole. Save it without transparency", if n == 1 { " is" } else { "s are" }))
}

/// The picture of a PNG and its orientation.
fn png(path: &str, b: &[u8]) -> Result<(Decoded, u32), String> {
    let mut d = png::Decoder::new(Cursor::new(b));
    d.set_transformations(png::Transformations::EXPAND);
    let mut r = d.read_info().map_err(|e| format!("{path}: {e}"))?;
    fits(path, r.info().width.into(), r.info().height.into())?;
    let size = r.output_buffer_size().ok_or_else(|| format!("{path}: the picture is too large"))?;
    let mut buf = vec![0_u8; size];
    let o = r.next_frame(&mut buf).map_err(|e| format!("{path}: {e}"))?;
    // The Exif block may stand behind the pixels. What is wrong back there takes nothing from the picture.
    let _ = r.finish();
    let turn = r.info().exif_metadata.as_ref().map_or(1, |x| orientation(&tags(x)));
    let v = match o.bit_depth {
        png::BitDepth::Eight => Numbers::Eight(buf),
        png::BitDepth::Sixteen => Numbers::Sixteen(buf.chunks_exact(2).map(|x| u16::from_be_bytes([x[0], x[1]])).collect()),
        _ => return Err(format!("{path}: the picture has fewer than 8 bits")),
    };
    let (w, h) = (o.width as usize, o.height as usize);
    let all = match o.color_type {
        png::ColorType::Grayscale => (w, h, 1, v),
        png::ColorType::Rgb => (w, h, 3, v),
        png::ColorType::GrayscaleAlpha => without_alpha(path, w, h, 2, v)?,
        png::ColorType::Rgba => without_alpha(path, w, h, 4, v)?,
        _ => return Err(format!("{path}: the colours of the picture are not read; save it as RGB")),
    };
    Ok((all, turn))
}

fn tif(path: &str, b: &[u8]) -> Result<(Decoded, u32), String> {
    let t = tags(b);
    raw(path, &t)?;
    let mut most = tiff::decoder::Limits::default();
    // 16 bit and four channels of the largest picture.
    most.decoding_buffer_size = MOST as usize * 8;
    most.intermediate_buffer_size = MOST as usize * 8;
    let mut d = tiff::decoder::Decoder::new(Cursor::new(b)).map_err(|e| format!("{path}: {e}"))?.with_limits(most);
    let (w, h) = d.dimensions().map_err(|e| format!("{path}: {e}"))?;
    fits(path, w.into(), h.into())?;
    let kind = d.colortype().map_err(|e| format!("{path}: {e}"))?;
    let turn = match d.find_tag_unsigned::<u32>(tiff::tags::Tag::Orientation) {
        Ok(Some(o)) if (1..=8).contains(&o) => o,
        _ => 1,
    };
    let channels = match kind {
        tiff::ColorType::Gray(8 | 16) => 1,
        tiff::ColorType::RGB(8 | 16) => 3,
        tiff::ColorType::RGBA(8 | 16) => 4,
        _ => return Err(format!("{path}: a TIFF is read when it is grey or RGB with 8 or 16 bit")),
    };
    let v = match d.read_image().map_err(|e| format!("{path}: {e}"))? {
        DecodingResult::U8(v) => Numbers::Eight(v),
        DecodingResult::U16(v) => Numbers::Sixteen(v),
        _ => return Err(format!("{path}: the numbers of the TIFF are not whole numbers without sign")),
    };
    let (w, h) = (w as usize, h as usize);
    whole(path, w, h, channels, &v)?;
    // A second picture that nobody reads could be the bad one. A smaller copy (the first bit of tag 254) and a mask (the third) are none, and neither is
    // a thumbnail without a mark, at most a quarter as wide and as high.
    while d.more_images() {
        d.next_image().map_err(|e| format!("{path}: the TIFF holds more than one picture, and one of them cannot be read ({e}). Save the one to be measured in a file of its own"))?;
        let kind = d.find_tag_unsigned::<u32>(tiff::tags::Tag::NewSubfileType).ok().flatten().unwrap_or(0);
        let (more_w, more_h) = d.dimensions().map_err(|e| format!("{path}: {e}"))?;
        let thumbnail = more_w as usize <= w / 4 && more_h as usize <= h / 4;
        if kind & 5 == 0 && !thumbnail {
            return Err(format!("{path}: the TIFF holds more than one picture. Save the one to be measured in a file of its own"));
        }
    }
    let all = if channels == 4 { without_alpha(path, w, h, 4, v)? } else { (w, h, channels, v) };
    Ok((all, turn))
}

fn whole(path: &str, w: usize, h: usize, channels: usize, v: &Numbers) -> Result<(), String> {
    let len = match v {
        Numbers::Eight(v) => v.len(),
        Numbers::Sixteen(v) => v.len(),
    };
    if len != w * h * channels {
        return Err(format!("{path}: the picture has {len} numbers and not {w} x {h} x {channels}"));
    }
    Ok(())
}

/// The steps to which a JPEG rounds the detail, for 0 to 7 half waves in a block of 8 pixels, in levels of 255: across and down.
type Steps = [[f64; 8]; 2];

/// How strongly a JPEG was compressed.
#[derive(Clone, PartialEq, Debug)]
pub struct Packed {
    light: Steps,
    /// Those of the two colour parts, Cb and Cr, and how many pixels one of theirs is wide and high. None for a grey one.
    colour: Option<([Steps; 2], [f64; 2])>,
}

/// The same for one edge.
#[derive(Clone)]
pub struct Pressed {
    packed: Packed,
    /// How far its two sides are apart in the numbers of the file, 0 to 255.
    contrast: f64,
    level: bool,
    channel: usize,
}

/// How much of Cb and Cr is in red, green and blue (JFIF 1.02).
const MIX: [[f64; 2]; 3] = [[0., 1.402], [0.344_136, 0.714_136], [1.772, 0.]];

impl Packed {
    pub fn on(&self, contrast: f64, level: bool, channel: usize) -> Pressed {
        Pressed { packed: self.clone(), contrast, level, channel }
    }

    /// The finest and the coarsest step for the brightness.
    fn range(&self) -> (f64, f64) {
        let all = || self.light.iter().flatten().copied();
        (all().fold(f64::INFINITY, f64::min), all().fold(0., f64::max))
    }

    /// For a picture that was turned by a quarter.
    fn quarter(mut self) -> Packed {
        self.light.swap(0, 1);
        if let Some((steps, size)) = &mut self.colour {
            steps.iter_mut().for_each(|s| s.swap(0, 1));
            size.swap(0, 1);
        }
        self
    }
}

impl Pressed {
    /// How far the MTF at f cycles for a pixel can be off by the rounding.
    pub fn doubt(&self, f: f64) -> f64 {
        let way = usize::from(self.level);
        let one = |steps: &Steps, size: f64| {
            let g = (f * size).min(0.5);
            let u = (16. * g).min(7.);
            let i = (u as usize).min(6);
            let q = steps[way][i] + (steps[way][i + 1] - steps[way][i]) * (u - i as f64);
            q * (PI * g).sin() / (2_f64.sqrt() * self.contrast.max(1.))
        };
        let light = one(&self.packed.light, 1.);
        // The luminance is the brightness that a JPEG keeps on its own. One colour is mixed from it and from the colour parts, which are kept coarser.
        match (&self.packed.colour, MIX.get(self.channel)) {
            (Some((steps, size)), Some(mix)) => light + (0..2).map(|k| mix[k] * one(&steps[k], size[way])).sum::<f64>(),
            _ => light,
        }
    }
}

/// Reads the parts of a JPEG up to its end mark, and gives the steps of each component with its number of samples across and down. A file that was cut
/// short has no end mark. The decoder alone would not always say so.
fn parts(path: &str, b: &[u8]) -> Result<Vec<(usize, usize, Steps)>, String> {
    let cut = || format!("{path}: the JPEG has no end mark, so the file was cut short. Copy it again");
    let damaged = || format!("{path}: the JPEG is damaged");
    let mut tables: [Option<[f64; 64]>; 4] = [None; 4];
    let mut found: Vec<(usize, usize, usize)> = vec![];
    let mut at = 2;
    loop {
        // Between two marks lie the packed numbers of the picture, in which 255 is followed by 0 or by a mark to start anew.
        at += b.get(at..).and_then(|x| x.iter().position(|v| *v == 0xFF)).ok_or_else(cut)?;
        at += b[at..].iter().position(|v| *v != 0xFF).ok_or_else(cut)?;
        let mark = b[at];
        at += 1;
        match mark {
            0xD9 => break,
            0 | 1 | 0xD0..=0xD8 => continue,
            _ => {}
        }
        let len = b.get(at..at + 2).map(|x| usize::from(u16::from_be_bytes([x[0], x[1]]))).ok_or_else(cut)?;
        if len < 2 {
            return Err(damaged());
        }
        let body = b.get(at + 2..at + len).ok_or_else(cut)?;
        at += len;
        match mark {
            // Tables of steps: 8 or 16 bit, and 64 numbers in the zigzag order.
            0xDB => {
                let mut rest = body;
                while let Some((kind, more)) = rest.split_first() {
                    let wide = 1 + usize::from(kind >> 4 != 0);
                    let numbers = more.get(..64 * wide).ok_or_else(damaged)?;
                    let mut t = [0_f64; 64];
                    for (v, x) in t.iter_mut().zip(numbers.chunks_exact(wide)) {
                        *v = x.iter().fold(0., |a, b| 256. * a + f64::from(*b));
                    }
                    *tables.get_mut(usize::from(kind & 15)).ok_or_else(damaged)? = Some(t);
                    rest = &more[64 * wide..];
                }
            }
            // The head of the picture. C4, C8 and CC are other things.
            0xC0..=0xCF if ![0xC4, 0xC8, 0xCC].contains(&mark) => {
                let n = usize::from(*body.get(5).ok_or_else(damaged)?);
                let each = body.get(6..6 + 3 * n).ok_or_else(damaged)?;
                found = each.chunks_exact(3).map(|c| (usize::from(c[1] >> 4), usize::from(c[1] & 15), usize::from(c[2]))).collect();
            }
            _ => {}
        }
    }
    found
        .into_iter()
        .map(|(across, down, table)| {
            let t = tables.get(table).copied().flatten().filter(|_| across > 0 && down > 0).ok_or_else(damaged)?;
            // Where the numbers of the first row and of the first column stand in the zigzag order (ITU-T T.81, figure A.6).
            Ok((across, down, [[0, 1, 5, 6, 14, 15, 27, 28].map(|i| t[i]), [0, 2, 3, 9, 10, 20, 21, 35].map(|i| t[i])]))
        })
        .collect()
}

fn jpeg(path: &str, b: &[u8]) -> Result<(Decoded, u32, Packed), String> {
    let parts = parts(path, b)?;
    let bad = |e: zune_jpeg::errors::DecodeErrors| format!("{path}: the JPEG could not be read: {e}");
    let mut d = JpegDecoder::new(Cursor::new(b));
    // Strict: a damaged part is an error and no grey area.
    let options = d.options().set_strict_mode(true).set_max_width(65_535).set_max_height(65_535);
    d.set_options(options);
    d.decode_headers().map_err(bad)?;
    let (w, h) = d.dimensions().ok_or_else(|| format!("{path}: the JPEG has no size"))?;
    fits(path, w as u64, h as u64)?;
    let (channels, out) = match d.input_colorspace() {
        Some(ColorSpace::Luma) => (1, ColorSpace::Luma),
        Some(ColorSpace::YCbCr | ColorSpace::RGB) => (3, ColorSpace::RGB),
        _ => return Err(format!("{path}: a JPEG is read when it is grey or in the usual colours of a camera, not as CMYK; save it as RGB")),
    };
    let split = d.input_colorspace() == Some(ColorSpace::YCbCr);
    d.set_options(options.jpeg_set_out_colorspace(out));
    let v = d.decode().map_err(bad)?;
    let turn = d.exif().map_or(1, |x| orientation(&tags(x)));
    let packed = match parts.as_slice() {
        [y, cb, cr] if split => Packed { light: y.2, colour: Some(([cb.2, cr.2], [y.0 as f64 / cb.0 as f64, y.1 as f64 / cb.1 as f64])) },
        [] => return Err(format!("{path}: the JPEG is damaged")),
        // Grey, or three colours that are each kept on their own: the coarsest of them counts.
        all => {
            let mut light = all[0].2;
            for p in &all[1..] {
                for k in 0..16 {
                    light[k / 8][k % 8] = light[k / 8][k % 8].max(p.2[k / 8][k % 8]);
                }
            }
            Packed { light, colour: None }
        }
    };
    Ok(((w, h, channels, Numbers::Eight(v)), turn, packed))
}

/// The endings of the pictures that are read here. Some programs save a JPEG as .jfif or .jpe.
const READ: [&str; 9] = ["png", "tif", "tiff", "jpg", "jpeg", "jpe", "jfif", "jfi", "jif"];

/// The endings of files that hold a picture and are not read here.
const UNREAD: &[&str] = &[
    // The raw files of cameras.
    "dng", "cr2", "cr3", "crw", "nef", "nrw", "arw", "sr2", "srf", "arq", "raf", "orf", "ori", "rw2", "rwl", "raw", "pef", "ptx", "srw", "x3f", "3fr", "fff", "iiq", "mos", "mef", "mrw", "erf", "kdc", "dcr", "dcs", "k25", "gpr",
    // Other kinds.
    "bmp", "dib", "gif", "webp", "heic", "heif", "hif", "avif", "jp2", "j2k", "jpf", "jpx", "jxl", "jxr", "mpo", "jps", "pns", "psd", "psb", "tga", "exr", "hdr", "dpx", "pgm", "ppm", "pbm", "pnm", "pfm", "fit", "fits", "fts",
];

fn ending(name: &str) -> String {
    name.rsplit_once('.').map_or(String::new(), |(_, e)| e.to_lowercase())
}

/// Whether a file name ends like a picture that is read here.
pub fn named(name: &str) -> bool {
    READ.contains(&ending(name).as_str())
}

/// Whether a file name ends like a picture that is not read here.
pub fn closed(name: &str) -> bool {
    UNREAD.contains(&ending(name).as_str())
}

/// Whether a file begins like a picture, whatever its name says. A file that cannot be opened does not.
pub fn begins(path: &std::path::Path) -> bool {
    use std::io::Read;
    let mut b = vec![];
    // Only a file: a pipe would wait for ever.
    path.is_file() && std::fs::File::open(path).and_then(|f| f.take(16).read_to_end(&mut b)).is_ok() && picture_bytes(&b)
}

/// The first bytes of the usual kinds of picture: PNG, JPEG, TIFF and the raw files made like one, GIF, Photoshop, JPEG XL, JPEG 2000, and at their fifth
/// or ninth byte HEIF, AVIF, CR3 and WebP.
fn picture_bytes(b: &[u8]) -> bool {
    const FIRST: &[&[u8]] = &[b"\x89PNG", b"\xFF\xD8\xFF", b"II*\0", b"MM\0*", b"II+\0", b"MM\0+", b"IIRO", b"IIRS", b"IIU\0", b"FUJIFILM", b"FOVb", b"\0MRM", b"GIF8", b"8BPS", b"\0\0\0\x0CJXL ", b"\0\0\0\x0CjP  "];
    FIRST.iter().any(|f| b.starts_with(f)) || matches!((b.get(4..8), b.get(8..12)), (Some(b"ftyp"), Some(b"heic" | b"heix" | b"mif1" | b"msf1" | b"avif" | b"avis" | b"crx ")) | (_, Some(b"WEBP")))
}

pub fn picture(path: &str) -> Result<Picture, String> {
    crate::opened::note(std::path::Path::new(path));
    let b = quarter_report::read_file(path, crate::LARGEST_FILE).map_err(|e| format!("{path}: {e}"))?;
    let sum = quarter_report::sha256(&b);
    let ((mut w, mut h, channels, mut v), turn, mut packed) = if b.starts_with(b"\x89PNG") {
        let (all, turn) = png(path, &b)?;
        (all, turn, None)
    } else if b.starts_with(b"II") || b.starts_with(b"MM") {
        let (all, turn) = tif(path, &b)?;
        (all, turn, None)
    } else if b.starts_with(b"\xFF\xD8") {
        let (all, turn, packed) = jpeg(path, &b)?;
        (all, turn, Some(packed))
    } else {
        return Err(format!("{path} is no PNG, no TIFF and no JPEG"));
    };
    whole(path, w, h, channels, &v)?;
    let mut notes = vec![];
    if turn > 1 {
        v = match v {
            Numbers::Eight(v) => Numbers::Eight(turned(&v, w, h, channels, turn)),
            Numbers::Sixteen(v) => Numbers::Sixteen(turned(&v, w, h, channels, turn)),
        };
        if turn >= 5 {
            (w, h) = (h, w);
            packed = packed.map(Packed::quarter);
        }
        notes.push(format!("The file says how the picture is meant to be seen (orientation {turn}), and it was turned that way first. Pixels are counted in the turned picture of {w} x {h}."));
    }
    if let Some(p) = &packed {
        let (fine, coarse) = p.range();
        notes.push(format!(
            "Warning: the picture is a JPEG. Its detail is rounded in steps of {fine} to {coarse} of 255 levels, which can lower or raise the MTF, most of all at high frequencies and on an edge of low contrast. The doubt has room for that. \
             A camera mostly sharpens a JPEG too, and then the MTF is higher than that of the lens. To judge the lens alone, take a raw picture and save it as a linear TIFF."
        ));
    }
    let p = Picture { w, h, channels, v, sum, packed, notes };
    if channels == 1 && p.mosaic() {
        return Err(format!("{path}: neighbouring pixels differ in a fixed pattern of two by two, as straight from a sensor with a colour filter. {FILTER}"));
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The first bytes as the formats write them down, and files that lie beside pictures: words, a sheet, a film and a page.
    #[test]
    fn a_picture_is_known_by_its_first_bytes_and_a_text_is_not() {
        for b in [&b"\xFF\xD8\xFF\xE0\0\x10JFIF\0\x01"[..], b"\x89PNG\r\n\x1A\n", b"II*\0\x08\0\0\0", b"MM\0*\0\0\0\x08", b"\0\0\0\x18ftypheic\0\0\0\0", b"RIFF\x10\0\0\0WEBPVP8 ", b"FUJIFILMCCD-RAW "] {
            assert!(picture_bytes(b), "{b:?}");
        }
        for b in [&b"made on Monday\n"[..], b"MMXXVI", b"PK\x03\x04", b"\0\0\0\x18ftypisom\0\0\0\0", b"%PDF-1.7", b"<!doctype html>", b""] {
            assert!(!picture_bytes(b), "{b:?}");
        }
        assert!(named("SN7.JFIF") && named("SN7.jpe") && closed("SN7.PEF") && !named("SN7.pef") && !closed("SN7") && !named("jpg"));
    }

    // By hand from the printed table K.1 of ITU-T T.81, whose first row is 16 11 10 16 24 40 51 61: at 0.25 cy/px (four half waves in a block) an edge of
    // 100 levels can be off by 24 x sin(45 deg) / (root 2 x 100) = 0.12, and at 0.125 by 10 x sin(22.5 deg) / 141.42 = 0.02706.
    #[test]
    fn the_steps_of_a_jpeg_give_the_doubt_worked_out_by_hand() {
        let first = [16., 11., 10., 16., 24., 40., 51., 61.];
        let p = Packed { light: [first, [16., 12., 14., 14., 18., 24., 49., 72.]], colour: None };
        let upright = p.on(100., false, 0);
        assert!((upright.doubt(0.25) - 0.12).abs() < 1e-9 && (upright.doubt(0.125) - 0.02706).abs() < 1e-5);
        // Level: 18 stands at the same place of the first column. Half the contrast is twice the doubt.
        assert!((p.on(100., true, 0).doubt(0.25) - 0.09).abs() < 1e-9 && (p.on(50., false, 0).doubt(0.25) - 0.24).abs() < 1e-9);
    }

    // Two rows of three, 1 2 3 and 4 5 6. A quarter turn clockwise puts the first row on the right: 4 1, 5 2, 6 3.
    #[test]
    fn each_orientation_puts_the_first_row_where_its_name_says() {
        let v = [1, 2, 3, 4, 5, 6];
        for (o, want) in [(1, [1, 2, 3, 4, 5, 6]), (2, [3, 2, 1, 6, 5, 4]), (3, [6, 5, 4, 3, 2, 1]), (4, [4, 5, 6, 1, 2, 3]), (5, [1, 4, 2, 5, 3, 6]), (6, [4, 1, 5, 2, 6, 3]), (7, [6, 3, 5, 2, 4, 1]), (8, [3, 6, 2, 5, 1, 4])] {
            assert_eq!(turned(&v, 3, 2, 1, o), want, "{o}");
        }
    }
}
