//! Rows 17 and 117: the MTF from a picture of a slanted edge, through the real program. The pictures are drawn here, so the MTF is known by
//! formula: an edge that rises in a straight ramp over 2 pixels, seen by square pixels, has sinc(2 f) sinc(f cos a) sinc(f sin a), with
//! sinc(x) = sin(pi x) / (pi x). At 5 deg that is 0.9202 at 0.1, 0.5732 at 0.25 and 0.4331 at 0.3 cycles for a pixel.

mod common;
use common::{wavefront, Dir};

const N: usize = 60;

/// The light in each pixel (0.1 to 0.8), the mean of 8 x 8 points in it. `level`: the edge lies on its side.
fn light(level: bool) -> Vec<f64> {
    let (sin, cos) = 5_f64.to_radians().sin_cos();
    let middle = N as f64 / 2.;
    let at = |i: usize, j: usize| {
        let mut sum = 0.;
        for u in 0..8 {
            for v in 0..8 {
                let (x, y) = (i as f64 + (u as f64 + 0.5) / 8. - 0.5, j as f64 + (v as f64 + 0.5) / 8. - 0.5);
                let d = (x - middle - 0.13) * cos - (y - middle) * sin;
                sum += (0.5 + d / 2.).clamp(0., 1.);
            }
        }
        0.1 + 0.7 * sum / 64.
    };
    (0..N * N).map(|k| if level { at(k / N, k % N) } else { at(k % N, k / N) }).collect()
}

fn png(d: &Dir, name: &str, bytes: &[u8], color: png::ColorType) -> String {
    let p = d.0.join(name);
    let mut e = png::Encoder::new(std::fs::File::create(&p).unwrap(), N as u32, N as u32);
    e.set_color(color);
    e.set_depth(png::BitDepth::Eight);
    let mut w = e.write_header().unwrap();
    w.write_image_data(bytes).unwrap();
    drop(w);
    p.to_string_lossy().into_owned()
}

fn eight(v: &[f64]) -> Vec<u8> {
    v.iter().map(|x| (x * 255.).round() as u8).collect()
}

/// The number of the line of one frequency.
fn mtf(out: &str, f: &str) -> f64 {
    let l = out.lines().find(|l| l.starts_with(&format!("MTF {f} cy/px"))).unwrap_or_else(|| panic!("no {f} in {out}"));
    l.split(": ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap()
}

#[test]
fn row_17_the_mtf_from_a_slanted_edge_in_a_png_or_a_tiff() {
    let d = Dir::new("j17");
    let upright = png(&d, "a.png", &eight(&light(false)), png::ColorType::Grayscale);
    let level = png(&d, "b.png", &eight(&light(true)), png::ColorType::Grayscale);
    // The same edge in 16 bit, as a TIFF.
    let tif = d.0.join("c.tif");
    let deep: Vec<u16> = light(false).iter().map(|x| (x * 65535.).round() as u16).collect();
    tiff::encoder::TiffEncoder::new(std::fs::File::create(&tif).unwrap()).unwrap().write_image::<tiff::encoder::colortype::Gray16>(N as u32, N as u32, &deep).unwrap();
    // And in the green of a colour picture whose red is flat.
    let rgb: Vec<u8> = eight(&light(false)).iter().flat_map(|g| [90, *g, 90]).collect();
    let colour = png(&d, "d.png", &rgb, png::ColorType::Rgb);
    for (file, more) in [(upright.as_str(), ""), (level.as_str(), ""), (tif.to_str().unwrap(), ""), (colour.as_str(), ", channel green")] {
        let r = wavefront(&["edge", file, &format!("whole picture, linear{more}")]);
        assert_eq!(r.code, 0, "{file}: {}{}", r.out, r.err);
        for (f, want) in [("0.1", 0.9202), ("0.25", 0.5732), ("0.3", 0.4331)] {
            assert!((mtf(&r.out, f) - want).abs() < 0.01, "{file} at {f}: {}", r.out);
        }
    }
    assert!(wavefront(&["edge", &level, "whole picture, linear"]).out.contains("deg from level"));
    // Nothing is assumed about the light or the channel, and a flat channel has no edge.
    assert_eq!(wavefront(&["edge", &upright, "whole picture"]).code, 2);
    assert_eq!(wavefront(&["edge", &colour, "whole picture, linear"]).code, 2);
    assert_eq!(wavefront(&["edge", &colour, "whole picture, linear, channel red"]).code, 5);
    let text = d.file("no.png", "no picture");
    assert_eq!(wavefront(&["edge", &text, "whole picture, linear"]).code, 2);
}

// With pixels of 5 um, 50 lp/mm are 0.25 cycles for a pixel: MTF 0.573 (0.578 as read, in 8 bit).
#[test]
fn row_117_a_slanted_edge_against_a_limit_in_lp_per_mm() {
    let d = Dir::new("j117");
    let v = light(false);
    let file = png(&d, "a.png", &eight(&v), png::ColorType::Grayscale);
    let go = |line: &str| wavefront(&["edge", &file, line]);
    let r = go("area 2 2 56 56, linear, pixel 5 um, mtf 50 lp/mm >= 0.5, mtf 0.1 cy/px >= 0.85");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("PASS mtf 50 lp/mm") && r.out.contains("PASS mtf 0.1 cy/px"), "{}", r.out);
    assert_eq!(go("whole picture, linear, pixel 5 um, mtf 50 lp/mm >= 0.65").code, 3);
    let r = go("whole picture, linear, pixel 5 um, mtf 50 lp/mm >= 0.57");
    assert!(r.code == 5 && r.out.contains("Too close to call"), "{}{}", r.out, r.err);
    // lp/mm without a pitch, a frequency over Nyquist (100 lp/mm), an area that reaches outside.
    for wrong in ["whole picture, linear, mtf 50 lp/mm >= 0.5", "whole picture, linear, pixel 5 um, mtf 120 lp/mm >= 0.1", "area 30 0 40 60, linear"] {
        assert_eq!(go(wrong).code, 2, "{wrong}");
    }
    // Noise adds to the MTF. This edge has none at 0.5 cy/px (sinc(2 x 0.5) = 0), and no limit there may pass because of the noise.
    let mut seed = 1_u32;
    let noisy: Vec<f64> = v.iter().map(|x| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        x + 0.07 * (f64::from(seed >> 8) / 16_777_216. - 0.5)
    }).collect();
    let noisy = png(&d, "noisy.png", &eight(&noisy), png::ColorType::Grayscale);
    let r = wavefront(&["edge", &noisy, "whole picture, linear, mtf 0.5 cy/px >= 0.01"]);
    assert!(r.code != 0 && !r.out.contains("PASS"), "{}{}", r.out, r.err);
    // Overexposed, the edge is cut off and would look too sharp: no PASS.
    let burnt: Vec<f64> = v.iter().map(|x| (x * 1.6).min(1.)).collect();
    let burnt = png(&d, "burnt.png", &eight(&burnt), png::ColorType::Grayscale);
    let r = wavefront(&["edge", &burnt, "whole picture, linear, mtf 0.25 cy/px >= 0.3"]);
    assert!(r.code == 5 && r.out.contains("highest value"), "{}{}", r.out, r.err);
}

/// A TIFF of 16 bit numbers.
fn sixteen(d: &Dir, name: &str, v: &[u16]) -> String {
    let p = d.0.join(name);
    tiff::encoder::TiffEncoder::new(std::fs::File::create(&p).unwrap()).unwrap().write_image::<tiff::encoder::colortype::Gray16>(N as u32, N as u32, v).unwrap();
    p.to_string_lossy().into_owned()
}

// A 12 bit sensor is full at 4095, far below the top of its 16 bit file.
#[test]
fn a_full_12_bit_sensor_in_a_16_bit_file_is_cut_off() {
    let d = Dir::new("j17-12bit");
    let deep = |gain: f64| light(false).iter().map(|x| (x * gain * 4095.).round().min(4095.) as u16).collect::<Vec<u16>>();
    let line = "whole picture, linear, mtf 0.25 cy/px >= 0.3";
    let (good, full) = (sixteen(&d, "good.tif", &deep(1.)), sixteen(&d, "full.tif", &deep(1.6)));
    let r = wavefront(&["edge", &good, line]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let r = wavefront(&["edge", &full, line]);
    assert!(r.code == 5 && r.out.contains("highest value"), "{}{}", r.out, r.err);
}

// A file of a few bytes that claims 60000 x 60000 pixels is refused before any memory is taken for them, and so is a cut one.
#[test]
fn a_hostile_picture_is_refused() {
    let d = Dir::new("j17-hostile");
    let mut t = b"II*\0\x08\0\0\0\x09\0".to_vec();
    for (tag, kind, value) in [(256_u16, 4_u16, 60_000_u32), (257, 4, 60_000), (258, 3, 8), (259, 3, 1), (262, 3, 1), (273, 4, 122), (277, 3, 1), (278, 4, 60_000), (279, 4, 1)] {
        t.extend(tag.to_le_bytes());
        t.extend(kind.to_le_bytes());
        t.extend(1_u32.to_le_bytes());
        t.extend(value.to_le_bytes());
    }
    t.extend([0, 0, 0, 0, 7]);
    let huge = d.0.join("huge.tif");
    std::fs::write(&huge, &t).unwrap();
    let r = wavefront(&["edge", huge.to_str().unwrap(), "whole picture, linear"]);
    assert!(r.code == 2 && r.err.contains("too large"), "{}{}", r.out, r.err);
    let mut b = vec![];
    {
        let mut e = png::Encoder::new(&mut b, 60_000, 60_000);
        e.set_color(png::ColorType::Grayscale);
        e.set_depth(png::BitDepth::Eight);
        let mut w = e.write_header().unwrap();
        // One short piece of data: the size in the heading is what counts here.
        w.write_chunk(png::chunk::IDAT, &[0x78, 0x9c, 3, 0, 0, 0, 0, 1]).unwrap();
    }
    let huge = d.0.join("huge.png");
    std::fs::write(&huge, &b).unwrap();
    let r = wavefront(&["edge", huge.to_str().unwrap(), "whole picture, linear"]);
    assert!(r.code == 2 && r.err.contains("too large"), "{}{}", r.out, r.err);
    let whole = std::fs::read(png(&d, "a.png", &eight(&light(false)), png::ColorType::Grayscale)).unwrap();
    let cut = d.0.join("cut.png");
    std::fs::write(&cut, &whole[..whole.len() / 2]).unwrap();
    assert_eq!(wavefront(&["edge", cut.to_str().unwrap(), "whole picture, linear"]).code, 2);
}
