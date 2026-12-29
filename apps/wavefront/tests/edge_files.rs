//! What `wave edge` takes as a picture: JPEG, colour, turned pictures, a full transparency and pictures straight from a sensor, through the real program.
//!
//! The JPEG files in `tests/data` were written by another program (Pillow 12.3 with libjpeg), from an edge that was drawn there: a step blurred by a
//! Gaussian with an MTF50 of 0.25 cy/px by formula, 5 deg from upright, in the area 60 20 100 100 of a picture of 200 x 140, in the numbers of sRGB with
//! noise of 0.8 of 255 levels. `edge-420.jpg` has quality 92 and colour at half the size. `edge-turned.jpg` is progressive, stored on its side with the
//! orientation 6. `edge-low.jpg` has quality 60 and a contrast of 30 levels, and `edge-low.png` is the same picture without compression.

mod common;
#[path = "common/drawn.rs"]
mod drawn;
use common::{wavefront, Dir, Run};
use drawn::Drawn;

const AREA: &str = "area 60 20 100 100, srgb";

fn data(name: &str) -> String {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name).to_string_lossy().into_owned()
}

fn go(file: &str, line: &str) -> Run {
    wavefront(&["edge", file, line])
}

/// The number of the line "MTF50 of the edge: 0.2501 cy/px, ...".
fn mtf50(r: &Run) -> f64 {
    r.line("MTF50 of the edge: ").split(": ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap()
}

#[test]
fn a_jpeg_of_another_program_gives_the_mtf50_of_the_formula() {
    for (file, turned) in [("edge-420.jpg", false), ("edge-turned.jpg", true)] {
        let file = data(file);
        let r = go(&file, &format!("{AREA}, channel luminance"));
        assert_eq!(r.code, 0, "{file}: {}{}", r.out, r.err);
        assert!((mtf50(&r) - 0.25).abs() < 0.007, "{file}: {}", r.out);
        // By the first row of its table, 3 2 2 3 4 6 8 10, and its first column the steps begin at 2 levels.
        assert!(r.out.contains("the picture is a JPEG") && r.out.contains("in steps of 2 to ") && r.out.contains("sharpens a JPEG"), "{}", r.out);
        assert_eq!(r.out.contains("orientation 6"), turned, "{}", r.out);
        // It still answers, both ways.
        assert_eq!(go(&file, &format!("{AREA}, channel luminance, mtf50 >= 0.22 cy/px")).code, 0);
        assert_eq!(go(&file, &format!("{AREA}, channel luminance, mtf50 >= 0.29 cy/px")).code, 3);
    }
    // A JPEG of a camera is not linear.
    assert!(go(&data("edge-420.jpg"), "area 60 20 100 100, linear, channel green").out.contains("type srgb"));
}

// What must not pass: strong compression lifted the MTF at 0.25 cy/px from 0.50 (by formula) to about 0.56.
#[test]
fn a_strongly_compressed_picture_does_not_pass_by_its_compression() {
    let line = format!("{AREA}, mtf 0.25 cy/px >= 0.53");
    let r = go(&data("edge-low.jpg"), &line);
    assert!(r.code == 5 && r.out.contains("Too close to call"), "{}{}", r.out, r.err);
    let r = go(&data("edge-low.png"), &line);
    assert!(r.code != 0 && !r.out.contains("PASS") && !r.out.contains("JPEG"), "{}{}", r.out, r.err);
    // The same picture without compression has its answer.
    assert_eq!(go(&data("edge-low.png"), &format!("{AREA}, mtf50 >= 0.2 cy/px")).code, 0);
}

#[test]
fn a_jpeg_that_was_cut_short_gives_nothing() {
    let d = Dir::new("files-cut");
    let whole = std::fs::read(data("edge-420.jpg")).unwrap();
    for keep in [whole.len() / 2, whole.len() - 2, 300, 3] {
        let cut = d.0.join("cut.jpg");
        std::fs::write(&cut, &whole[..keep]).unwrap();
        let r = go(cut.to_str().unwrap(), &format!("{AREA}, channel luminance, mtf50 >= 0.1 cy/px"));
        assert!(r.code == 2 && r.err.contains("cut short"), "{keep}: {}{}", r.out, r.err);
    }
    // One that lies: half of the data, and an end mark behind it.
    let mut lies = whole[..whole.len() * 3 / 5].to_vec();
    lies.extend([0xFF, 0xD9]);
    let file = d.0.join("lies.jpg");
    std::fs::write(&file, &lies).unwrap();
    let r = go(file.to_str().unwrap(), &format!("{AREA}, channel luminance, mtf50 >= 0.2 cy/px"));
    assert!(r.code != 0 && !r.out.contains("PASS"), "{}{}", r.out, r.err);
}

/// A PNG of 16 bit from its channels, each 100 x 100.
fn colour(d: &Dir, name: &str, channels: &[&[f64]], kind: png::ColorType) -> String {
    let path = d.0.join(name);
    let bytes: Vec<u8> = (0..10_000_usize).flat_map(|i| channels.iter().flat_map(move |c| ((c[i].clamp(0., 1.) * 65535.).round() as u16).to_be_bytes())).collect();
    let mut e = png::Encoder::new(std::fs::File::create(&path).unwrap(), 100, 100);
    e.set_color(kind);
    e.set_depth(png::BitDepth::Sixteen);
    let mut w = e.write_header().unwrap();
    w.write_image_data(&bytes).unwrap();
    drop(w);
    path.to_string_lossy().into_owned()
}

fn plane(mtf50: f64) -> Vec<f64> {
    let mut p = Drawn::grey(100, 100);
    p.edge([0, 0, 100, 100], mtf50);
    p.v
}

// Red has an MTF50 of 0.2, green of 0.3 and blue of 0.25. The luminance has 0.2126 x 0.5^((f / 0.2)^2) + 0.7152 x 0.5^((f / 0.3)^2) + 0.0722 x 0.5^((f / 0.25)^2),
// which is 0.5 at 0.2701 (solved by halving, outside of this program).
#[test]
fn the_luminance_is_the_weighted_sum_of_the_light() {
    let d = Dir::new("files-luminance");
    let (red, green, blue) = (plane(0.2), plane(0.3), plane(0.25));
    let file = colour(&d, "rgb.png", &[&red, &green, &blue], png::ColorType::Rgb);
    for (channel, want) in [("luminance", 0.2701), ("red", 0.2), ("green", 0.3), ("blue", 0.25)] {
        let r = go(&file, &format!("whole picture, linear, channel {channel}"));
        assert!(r.code == 0 && (mtf50(&r) - want).abs() < 0.002, "{channel}: {}{}", r.out, r.err);
    }
    let r = go(&file, "whole picture, linear");
    assert!(r.code == 2 && r.err.contains("channel luminance"), "{}", r.err);
    // Blue is full on its bright side: the luminance is cut off with it, and green is not.
    let full: Vec<f64> = blue.iter().map(|v| (v * 1.4).min(1.)).collect();
    let file = colour(&d, "full.png", &[&red, &green, &full], png::ColorType::Rgb);
    let r = go(&file, "whole picture, linear, channel luminance, mtf50 >= 0.2 cy/px");
    assert!(r.code == 5 && r.out.contains("highest value"), "{}{}", r.out, r.err);
    assert_eq!(go(&file, "whole picture, linear, channel green, mtf50 >= 0.2 cy/px").code, 0);
}

#[test]
fn a_transparency_that_hides_nothing_is_no_obstacle() {
    let d = Dir::new("files-alpha");
    let (grey, mut alpha) = (plane(0.25), vec![1.; 10_000]);
    let file = colour(&d, "grey.png", &[&grey, &alpha], png::ColorType::GrayscaleAlpha);
    let r = go(&file, "whole picture, linear");
    assert!(r.code == 0 && (mtf50(&r) - 0.25).abs() < 0.002, "{}{}", r.out, r.err);
    let file = colour(&d, "rgb.png", &[&grey, &grey, &grey, &alpha], png::ColorType::Rgba);
    assert_eq!(go(&file, "whole picture, linear, channel luminance").code, 0);
    alpha[4321] = 0.99;
    let file = colour(&d, "hole.png", &[&grey, &alpha], png::ColorType::GrayscaleAlpha);
    let r = go(&file, "whole picture, linear");
    assert!(r.code == 2 && r.err.contains("1 pixel is transparent"), "{}{}", r.out, r.err);
}

/// A grey TIFF of 8 bit with more tags, each of 16 bits.
fn tif(d: &Dir, name: &str, w: usize, h: usize, v: &[u8], more: &[(u16, u16)]) -> String {
    let mut tags: Vec<(u16, u32)> = vec![(256, w as u32), (257, h as u32), (258, 8), (259, 1), (262, 1), (277, 1), (278, h as u32), (279, (w * h) as u32)];
    tags.retain(|t| !more.iter().any(|m| m.0 == t.0));
    tags.extend(more.iter().map(|(t, v)| (*t, u32::from(*v))));
    // The picture begins behind the directory, which has one entry more, for its place.
    tags.push((273, 8 + 2 + 12 * (tags.len() as u32 + 1) + 4));
    tags.sort_unstable();
    let mut b = b"II*\0\x08\0\0\0".to_vec();
    b.extend((tags.len() as u16).to_le_bytes());
    for (tag, value) in tags {
        b.extend(tag.to_le_bytes());
        // Kind 3 has 16 bits and kind 4 has 32.
        let kind: u16 = if tag == 279 || tag == 273 { 4 } else { 3 };
        b.extend(kind.to_le_bytes());
        b.extend(1_u32.to_le_bytes());
        b.extend(value.to_le_bytes());
    }
    b.extend([0; 4]);
    b.extend(v);
    let path = d.0.join(name);
    std::fs::write(&path, b).unwrap();
    path.to_string_lossy().into_owned()
}

fn eight(v: &[f64]) -> Vec<u8> {
    v.iter().map(|x| (x.clamp(0., 1.) * 255.).round() as u8).collect()
}

// The edge lies at 20 10 100 100 in a picture of 150 x 120. Stored on its side with the orientation 8, its first row belongs on the left and its first column
// at the bottom: the pixel x, y of the picture is in row x and column 119 - y.
#[test]
fn a_turned_tiff_is_counted_as_it_is_seen() {
    let d = Dir::new("files-turned");
    let mut p = Drawn::grey(150, 120);
    p.edge([20, 10, 100, 100], 0.25);
    let v = eight(&p.v);
    let stored: Vec<u8> = (0..150).flat_map(|row| (0..120).map(move |column| (119 - column) * 150 + row)).map(|i: usize| v[i]).collect();
    let plain = go(&tif(&d, "plain.tif", 150, 120, &v, &[]), "area 20 10 100 100, linear");
    let turned = go(&tif(&d, "turned.tif", 120, 150, &stored, &[(274, 8)]), "area 20 10 100 100, linear");
    assert!(plain.code == 0 && turned.code == 0, "{}{}{}{}", plain.out, plain.err, turned.out, turned.err);
    assert!((mtf50(&plain) - 0.25).abs() < 0.002, "{}", plain.out);
    assert_eq!(plain.line("MTF50 of"), turned.line("MTF50 of"));
    assert!(turned.out.contains("orientation 8") && turned.out.contains("150 x 120") && !plain.out.contains("orientation"), "{}", turned.out);
}

// Two pictures in one file: only the first would be read. By the layout of TIFF 6.0 the place of the next directory stands behind the last entry of this one.
#[test]
fn a_tiff_with_two_pictures_is_refused_and_a_preview_is_no_obstacle() {
    let d = Dir::new("files-two");
    let line = "whole picture, linear, mtf50 >= 0.2 cy/px";
    let file = tif(&d, "two.tif", 100, 100, &eight(&plane(0.25)), &[(254, 0)]);
    assert_eq!(go(&file, line).code, 0);
    let mut b = std::fs::read(&file).unwrap();
    // The directory begins at byte 8. Its first entry is tag 254, whose number lies at bytes 8 to 10 of the entry.
    let entries = usize::from(u16::from_le_bytes([b[8], b[9]]));
    let next = 8 + 2 + 12 * entries;
    let second = b.len();
    let directory = b[8..next + 4].to_vec();
    b.extend(directory);
    b[next..next + 4].copy_from_slice(&(second as u32).to_le_bytes());
    std::fs::write(&file, &b).unwrap();
    let r = go(&file, line);
    assert!(r.code == 2 && r.err.contains("more than one picture"), "{}{}", r.out, r.err);
    // The same, marked as a smaller copy of the first.
    b[second + 2 + 8] = 1;
    std::fs::write(&file, &b).unwrap();
    let r = go(&file, line);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}

// The second page is one pixel lower than the first, or a quarter of it (25 of 100), or its directory is cut off.
#[test]
fn a_further_page_of_another_size_is_refused_and_a_thumbnail_is_no_obstacle() {
    let d = Dir::new("files-further");
    let file = tif(&d, "further.tif", 100, 100, &eight(&plane(0.25)), &[(254, 0)]);
    let one = std::fs::read(&file).unwrap();
    let next = 8 + 2 + 12 * usize::from(u16::from_le_bytes([one[8], one[9]]));
    let second = one.len();
    let with = |w: u8, h: u8, gone: usize| {
        let mut b = one.clone();
        b.extend_from_slice(&one[8..next + 4]);
        b[next..next + 4].copy_from_slice(&(second as u32).to_le_bytes());
        // Its entries are tag 254, the width and the height, and the number lies at byte 8 of an entry.
        b[second + 2 + 12 + 8] = w;
        b[second + 2 + 24 + 8] = h;
        b.truncate(b.len() - gone);
        std::fs::write(&file, &b).unwrap();
        go(&file, "whole picture, linear, mtf50 >= 0.2 cy/px")
    };
    for (w, h, gone) in [(100, 99, 0), (99, 100, 0), (50, 50, 0), (26, 25, 0), (25, 26, 0), (100, 100, 20), (25, 25, 20)] {
        let r = with(w, h, gone);
        assert!(r.code == 2 && r.err.contains("more than one picture"), "{w} x {h}, {gone} gone: {}{}", r.out, r.err);
        assert_eq!(r.err.contains("cannot be read"), gone > 0, "{}", r.err);
    }
    let r = with(25, 25, 0);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}

// The orientation of a PNG stands in an Exif block, before the pixels or behind them. Stored on its side with the orientation 8, as the TIFF above.
#[test]
fn a_png_is_turned_wherever_its_exif_block_stands() {
    let d = Dir::new("files-exif");
    let mut p = Drawn::grey(150, 120);
    p.edge([20, 10, 100, 100], 0.25);
    let v = eight(&p.v);
    let stored: Vec<u8> = (0..150).flat_map(|row| (0..120).map(move |column| (119 - column) * 150 + row)).map(|i: usize| v[i]).collect();
    let exif = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x08\0\0\0\0\0\0\0";
    for behind in [false, true] {
        let path = d.0.join("turned.png");
        let mut e = png::Encoder::new(std::fs::File::create(&path).unwrap(), 120, 150);
        e.set_color(png::ColorType::Grayscale);
        e.set_depth(png::BitDepth::Eight);
        let mut w = e.write_header().unwrap();
        if !behind {
            w.write_chunk(png::chunk::eXIf, exif).unwrap();
        }
        w.write_image_data(&stored).unwrap();
        if behind {
            w.write_chunk(png::chunk::eXIf, exif).unwrap();
        }
        drop(w);
        let r = go(path.to_str().unwrap(), "area 20 10 100 100, linear");
        assert!(r.code == 0 && (mtf50(&r) - 0.25).abs() < 0.002 && r.out.contains("orientation 8"), "{behind}: {}{}", r.out, r.err);
    }
}

// A sensor with a colour filter in front of a white and grey chart: red sees half of the light of green, and blue 0.6 of it.
#[test]
fn a_picture_straight_from_a_colour_sensor_is_refused_with_the_way_out() {
    let d = Dir::new("files-bayer");
    let grey = plane(0.25);
    let raw: Vec<f64> = grey.iter().enumerate().map(|(i, v)| v * match (i / 100 % 2, i % 100 % 2) { (0, 0) => 0.5, (1, 1) => 0.6, _ => 1. }).collect();
    let line = "whole picture, linear, mtf50 >= 0.1 cy/px";
    let r = go(&tif(&d, "bayer.tif", 100, 100, &eight(&raw), &[]), line);
    assert!(r.code == 2 && r.err.contains("colour filter") && r.err.contains("half the width and height"), "{}{}", r.out, r.err);
    assert_eq!(go(&tif(&d, "grey.tif", 100, 100, &eight(&grey), &[]), line).code, 0);
    // One that says so itself, a small preview, and JPEG data in a TIFF.
    for (tag, why) in [((262, 32803), "colour filter"), ((254, 1), "small preview"), ((259, 7), "compressed JPEG")] {
        let r = go(&tif(&d, "said.tif", 100, 100, &eight(&grey), &[tag]), line);
        assert!(r.code == 2 && r.err.contains(why), "{why}: {}{}", r.out, r.err);
    }
}
