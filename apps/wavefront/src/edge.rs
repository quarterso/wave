//! `wave edge PICTURE.png, area 40 40 60 60, linear, pixel 3.45 um, mtf 72 lp/mm >= 0.3` (rows 17 and 117): the MTF from the picture of a
//! slanted edge, a PNG, a TIFF or a JPEG (`picture.rs`).
//!
//! The method is the one of ISO 12233 in its public descriptions (the standard was not opened). In each row the edge is the centroid of the
//! derivative; a line through the rows gives its angle; all pixels are sorted by their distance from that line into bins a quarter of a pixel
//! wide, which gives an edge four times finer than the pixels; its derivative, taken between the mean places of the pixels in the bins, is
//! transformed under a Hamming window. The losses by the derivative over two bins (sin x / x at x = 2 pi f) and by the width of a bin are
//! divided out, and the frequency is turned to run across the edge. The result is of lens, sensor and picture together, with the pixel in it.
//!
//! The doubt is made of the method and the noise, added as the root of the sum of squares, and of uneven light. The method: on made-up edges without noise, over 2 to 15 deg, 40 to 200
//! pixels and MTF50 from 0.12 to 0.6 cy/px, it was off by less than 0.01, but for two angles: near 14.0 deg by up to 0.024 at 0.7 cy/px, and near 11.3 deg
//! by up to 0.011. 0.01 is taken, near those angles 0.045 times the frequency, and more when the edge is soft for its area. The noise: twice the
//! standard deviation that the scatter beside the edge gives. Light that changes from left to right moves the MTF one way, so what it can do is
//! added on top.
//!
//! In a copy of this method in Python, 120 edges with fresh noise for each of 24 settings (MTF50 of 0.15 to 0.4 cy/px, noise of 0.3 to 3 % of full
//! scale) held the true MTF50 within the doubt in 98 to 100 % of cases with white noise and in 93 to 100 % with noise that was smoothed over
//! three pixels, as a camera does. The MTF at 0.1 to 0.5 cy/px was held in 94 to 100 % and 90 to 100 %. The doubt of MTF50 was 2 to 5 times the standard
//! deviation of the readings, and up to 17 times with smoothed noise on a sharp edge.
//!
//! When the two halves of the area differ by more than their doubts allow, that difference is the doubt.
//!
//! A lens can bend the edge. Placed along a straight line its MTF is then too low, so the bow is told, the edge is read a second time along a
//! curve of second order, and when that gives more than 0.01 more, the most that the MTF can be reaches up to there.
//!
//! A pixel at the lowest or highest value that lies away from the rise of the edge is left out of the bins. One that lies in the rise, or so
//! many beside it that the light itself is cut off, stops the answer. The exception is a lone pixel that does not fit the ones at its distance from the
//! edge, such as a dead or a hot one: see `lone`. In a copy of this method in Python that rule was tried on 12 900 made-up edges near the ends of the range,
//! with noise, sharpening, uneven light and warm patches. It left out no pixel that was cut off by the light of the edge itself.
//! A spot of light of a third of a pixel or less can be left out too: the picture looks the same. What came through the lens is as wide as the blur
//! of the lens at the least, and then it is in the neighbors too: of 5394 cut-off spots with a blur of 0.4 pixels or more 7 were left out, all with
//! noise of 2 or 3 % of full scale. So the answer says what was seen and where, and not what it is.
//!
//! Leaving a pixel out must not turn a close call into a PASS or a FAIL. So the edge is read again with that pixel put back, at the lowest, the middle and
//! the highest value that fit there (`Back`). How far these readings are from the one without it, added up, comes on top of the doubt: see `moved`. With
//! two pixels every mix of the two is read.
//!
//! A bright side can also be cut off below the highest value of the file. It then has one value while the dark side shows noise, and that stops the answer
//! too. Without noise to tell by, the shape of the rise tells. The pile of pixels at one value is looked for, a tenth of the area with hardly any beyond it. An
//! edge that is clipped there stops at once, while light runs out into a flat white. So the last part of the rise, from 95 to 99 % of the step, is held against the
//! part from 50 to 95 %: see `ends` and `stops`. In a copy of this method in Python, edges with a Gaussian blur and nothing clipped had 0.85 to 1.2 of what the
//! formula gives, with 210 levels of contrast, 0 to 0.3 levels of noise and an MTF50 of 0.1 to 0.5 cy/px. With the light cut off at 0.84 of the step it was 0.25 to
//! 0.35. With 150 levels or more, light that is cut off at 0.95 was still found in most cases, at 0.97 in two of three, and at 0.98 in one of five. MTF50 is then
//! too high by 26, 10, 6 and 4 %. Under 40 levels of contrast the steps of the file hide the shape. An end that swings over its flat side was sharpened and is
//! not looked at. In 8 bit there is a warning whenever a bright side shows no noise.
//!
//! An edge that is as sharp as a pixel, as in a drawn test picture without a lens, stops at once too, and nothing is cut off. It cannot be told from a soft edge that lost much
//! at both sides: see `ONE_PIXEL`. Then the answer says so, and does not say that the picture was clipped. With a blur on top of the pixel the ends run out, and the edge is
//! judged: of 762 edges with a blur of 0.2 or 0.25 pixels none was held back, and of 1153 with 0.1 to 0.15 pixels 53, all but 2 of them near 11.3 and 14.0 deg.
//!
//! Several pictures of one unit are read one by one, and the MTF of an edge is then the mean of theirs. Its doubt is the mean of their doubts, because the
//! method can be off the same way in all of them, and how far the pictures differ: t s / root n by Student's t for 95 %, added as squares.

use std::f64::consts::PI;

use super::cmd::*;
use super::rays::mm;
use super::edgepage;
use super::lot;
use super::picture::{named, picture, Picture, Pressed, CHANNELS, LUMINANCE, WEIGHTS};
use super::regions::{self, Field, Region, Seen, Where};
use super::sharp::{self, Ask, Held, Scale};
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave edge: the MTF from a picture of a slanted edge

usage:
  wave edge PICTURE.png, area 40 40 60 60, linear [, channel green] [, pixel 3.45 um] [, picture height 2592 px]
            [, mtf50 >= 0.25 cy/px] [, mtf50p >= 1300 LW/PH] [, mtf 72 lp/mm >= 0.3] [, unit 0042] [--json] [--to report.html]
  wave edge PICTURE.png, regions REGIONS.csv, linear [, corner mean mtf50 >= 0.2 cy/px] [, weighted mean mtf50 >= 0.25 cy/px] ...
  wave edge PICTURE.png, find 15 squares, linear [, corner mean mtf50 >= 0.2 cy/px] ... [--to report.html] [--to found.csv]
  wave edge 1.png 2.png 3.png, regions REGIONS.csv, linear, corner mean mtf50 >= 0.2 cy/px ... [--to report.html]
  wave edge FOLDER, units 24, find 15 squares, linear, corner mean mtf50 >= 0.2 cy/px ... [--to report.html] [--to report.xlsx]

PICTURE is a PNG, a TIFF or a JPEG, grey or colour, 8 or 16 bit. The edge leans 2 to 15 deg from upright or from level.
  area X Y WIDTH HEIGHT   the part of the picture with the edge through its middle, in pixels from the upper left corner; or: whole picture
  linear | srgb | gamma 2.2   how the numbers follow the light. It must be typed: a wrong one changes the MTF
  channel luminance       needed for a colour picture: 0.2126 red + 0.7152 green + 0.0722 blue, added up as light (ITU-R BT.709). Or one of
                          red, green and blue. A camera with a Bayer filter fills in two thirds of each channel, which changes the MTF
  pixel 3.45 um           pixel pitch on the sensor; needed for cy/mm and lp/mm, which are the same
  picture height 2592 px  height of the whole picture as the camera takes it, also when the file is a part of it; needed for LW/PH and LP/PH
  mtf50 >= 0.25 cy/px     a limit on the frequency at which the MTF has fallen to 50 % of its value at zero. Also mtf30 and mtf20, and mtf50p, mtf30p
                          and mtf20p, which are against the peak of the curve. Units: cy/px, cy/mm, lp/mm, LW/PH (twice cy/px times the height), LP/PH
  mtf 72 lp/mm >= 0.3     a limit on the MTF at one frequency, up to 0.5 cy/px
  fit straight | curve    the pixels are placed along a straight line, which counts when nothing is typed, or along a curve of second order for an edge
                          that the lens bends. The bow is printed in pixels. When it lowers the MTF there is a warning, and no limit fails by it alone
  unit 0042               the number of the unit that was tested, as it stands on the page
  --to report.html        a page to hand over: each limit with its result, the picture with its regions, the table, the MTF curves, the settings and the
                          SHA-256 of the files. With many regions also MTF50 against the distance from the middle, and over the picture.
                          --to report.xlsx is the same as a workbook. A file that is there is never written over
A limit is >=, <= or a range such as mtf50 0.2 .. 0.3 cy/px. Without a limit the curve, MTF50, MTF50P, MTF30 and MTF20 are printed.
Many edges in one picture, which is read once:
  regions REGIONS.csv     instead of area. Columns: name,x,y,width,height, and group (centre, part way or corner) when you want to say it yourself
  find 15 squares         instead of a file: Wave finds the dark squares of a chart, each apart from the others, that lean 2 to 15 deg on a brighter
                          ground, and reads the middle of their four sides. They are named by row, column and side: r1c2 left. Another number than
                          the one typed is Not checked, because a square was missed or is too many. The means, the ratio and a limit on one side by
                          its name are then Not checked too, and the empty place of the grid is named. find squares, without a number, shows what
                          is found, and holds no such limit as passed. --to found.csv writes the regions as a file that can be typed after regions
  borders 30 75 %         the ends of the centre and of part way, on the way from the middle of the picture to a corner. This is what counts when
                          nothing is typed
  weights 1 0.75 0.25     of the means of centre, part way and corner in the weighted mean. This is what counts when nothing is typed
  mtf50 >= 0.2 cy/px      without a name before it, a limit holds for each region
  region C1 mtf50 >= 0.2 cy/px, centre mean ..., part way mean ..., corner mean ..., corner minimum ..., weighted mean ...   a limit on one of these
  min over max mtf50 >= 0.5   the lowest region over the highest one
A region without an MTF is Not checked, and so is its group and all that is made of it.
Several pictures of one unit, such as five with the focus set again each time:
  1.png 2.png 3.png       one after the other, from the same place and of the same size. The MTF of each edge is the mean of all pictures, and the doubt
                          has room for how much they differ: 95 % by Student's t. Two pictures say little about that, so take three or more, up to 100.
                          A limit that the mean passes and one picture alone fails is Not checked. An edge without an MTF in one picture has none. The
                          same picture twice is refused
Many units, such as the cameras of a production lot:
  FOLDER                  instead of a picture: one picture from each unit, whose name is that of its file. All are held against the same limits, with
                          the same areas, regions or squares. One line for each unit: FAIL first, then Not checked, then PASS, and in each the one
                          with the least margin first. The page and the workbook have the same rows, what failed, and the spread over the lot
  units 24                how many units the lot has. Another number is Not checked. Two pictures of one name, such as 7.png and 7.tif, are one unit
Not checked too: a picture that cannot be read, the same picture under two names, a picture of another size than most, a raw file or another kind of
picture that is not read and has no PNG, TIFF or JPEG of its name, and, when no number of units is typed, a folder in the folder with more pictures,
one that cannot be opened, or one with folders more than 3 deep.
The MTF is that of lens, sensor and any sharpening together. When it rises over 1 the picture was sharpened, and that is told. Less sharpening than
that Wave cannot see. A JPEG rounds fine detail: the steps of the rounding are read from the file, and the doubt is wider for them. One colour of a JPEG
is kept coarser than its luminance and has more doubt.
A picture is turned first when its orientation tag says so, and pixels are counted in the turned picture. Not read: a TIFF with more than one picture, a
picture with transparent parts, a JPEG that was cut short, and a grey picture straight from a sensor with a colour filter, whose neighbouring pixels
differ in a pattern of two by two. In a TIFF a mask or a smaller copy that is marked as one, and a thumbnail of at most a quarter of the width and height,
are not counted as pictures.
A pixel at the lowest or highest value away from the edge, such as a dead one, is left out and told with its place. When such pixels lie in the rise
of the edge, the edge is cut off and looks sharper than it is: Not checked. One or two lone pixels there, such as dead or hot ones, are left out with a
warning, when the area has no others and each one is far from all pixels at its distance from the edge while its neighbors are not. The edge is then read
again with the lowest, the middle and the highest value that fit there, and how far the results are apart comes on top of the doubt. So a limit that is
close stays Not checked. In 16 bit the top of a 10, 12 or 14 bit sensor counts too, and any
bright side without noise beside a dark side with noise. With too little noise for that, the shape of the rise tells: when a tenth of the area has one value and
the rise stops at once there, on the bright or the dark side, the edge is Not checked. A rise that runs out into a flat white is judged. A picture that lost
less than about a twentieth of the step, that has a contrast under 40 levels, or that was sharpened can be clipped and look like a good one: in 8 bit
there is a warning whenever the bright side shows no noise. An edge as sharp as a pixel, as in a drawn picture without any blur, stops at once too: when the
rise is up to 1.5 pixels long, the answer is Not checked and says that the two cannot be told apart.
Also Not checked: too few rows for the angle, an edge too soft for its area, or a limit closer than the doubt. The doubt is 0.01 for the method (more near
11.3 and 14.0 deg) and twice the standard deviation by the noise, added as squares, and on top of that what uneven light beside the edge can do. When
the two halves of the area differ by more, that difference counts. It is for this one picture: the next one, with the focus set again, can differ by more.
Give several pictures to have that in the doubt.
A picture has at most 100 million pixels, and the area 4 million.

exit codes: 0 all held (or no limits), 2 a file or line that cannot be read, 3 a limit failed, 5 not checked
";

/// The most pictures of one unit.
const MOST_PICTURES: usize = 100;

/// Student's t for 95 % on both sides, with 1, 2, 3 and more degrees of freedom. Worked out from the density of the distribution and rounded to three places.
const STUDENT: [f64; 20] = [12.706, 4.303, 3.182, 2.776, 2.571, 2.447, 2.365, 2.306, 2.262, 2.228, 2.201, 2.179, 2.160, 2.145, 2.131, 2.120, 2.110, 2.101, 2.093, 2.086];

/// The most pixels of the area.
const MOST_AREA: usize = 4_000_000;

/// Rows of light; the edge runs from top to bottom.
type Rows = Vec<Vec<f64>>;

fn centroid(d: &[f64], window: Option<f64>) -> Option<f64> {
    let half = d.len() as f64 / 2.;
    let (mut s, mut t) = (0_f64, 0_f64);
    for (i, v) in d.iter().enumerate() {
        let k = match window {
            None => 1.,
            Some(c) if (i as f64 - c).abs() > half => 0.,
            Some(c) => 0.54 + 0.46 * (PI * (i as f64 - c) / half).cos(),
        };
        s += k * v;
        t += k * v * i as f64;
    }
    let c = t / s;
    (s.abs() > 1e-9 && c >= 0. && c <= d.len() as f64).then_some(c)
}

/// Least squares line c = a + b y through the rows.
fn line(c: &[f64]) -> (f64, f64) {
    let n = c.len() as f64;
    let (my, mc) = ((n - 1.) / 2., c.iter().sum::<f64>() / n);
    let (mut yy, mut yc) = (0_f64, 0_f64);
    for (y, v) in c.iter().enumerate() {
        yy += (y as f64 - my).powi(2);
        yc += (y as f64 - my) * (v - mc);
    }
    let b = yc / yy;
    (mc - b * my, b)
}

/// How much a row lies off the straight line for each unit of `curl(y)`: the second order part of the edge. It is found apart from the line, because
/// `curl` has no slope and no mean over the rows.
fn curve(c: &[f64]) -> f64 {
    let n = c.len();
    let (mut up, mut down) = (0_f64, 0_f64);
    for (y, v) in c.iter().enumerate() {
        let k = curl(y, n);
        up += k * v;
        down += k * k;
    }
    if down > 0. { up / down } else { 0. }
}

/// The square of the distance from the middle row, less its mean over all rows.
fn curl(y: usize, rows: usize) -> f64 {
    let n = rows as f64;
    (y as f64 - (n - 1.) / 2.).powi(2) - (n * n - 1.) / 12.
}

/// Why an edge with cut-off pixels has no MTF.
const CUT: &str = "at the lowest or highest value, so it may be clipped (cut off) and look sharper than it is; expose for the middle of the range";

/// A row with its cut-off pixels filled from their nearest neighbours. It serves to find the line of the edge, never for the MTF.
fn mend(r: &[f64], cut: &[bool]) -> Vec<f64> {
    let mut out = r.to_vec();
    if !cut.contains(&true) {
        return out;
    }
    // The nearest good value on the right of each pixel.
    let mut right: Vec<Option<f64>> = vec![None; r.len()];
    let mut last = None;
    for i in (0..r.len()).rev() {
        if !cut[i] {
            last = Some(r[i]);
        }
        right[i] = last;
    }
    let mut left = None;
    for i in 0..r.len() {
        if !cut[i] {
            left = Some(r[i]);
        } else if let (Some(a), Some(b)) = (left, right[i]) {
            out[i] = (a + b) / 2.;
        } else if let Some(a) = left.or(right[i]) {
            out[i] = a;
        }
    }
    out
}

/// The variance of one bin beside the edge, where the light is flat: by the scatter around a straight line on each side, bin by bin and also
/// eight bins at a time, because noise that a camera has smoothed is stronger in the long waves.
fn unrest(sides: &[Vec<f64>]) -> f64 {
    let (mut one, mut free, mut eight, mut blocks) = (0_f64, 0_usize, 0_f64, 0_usize);
    for part in sides {
        let (a, b) = line(part);
        let rest: Vec<f64> = part.iter().enumerate().map(|(i, v)| v - (a + b * i as f64)).collect();
        one += rest.iter().map(|x| x * x).sum::<f64>();
        free += part.len().saturating_sub(2);
        for c in rest.chunks_exact(8) {
            eight += 8. * (c.iter().sum::<f64>() / 8.).powi(2);
        }
        blocks += (part.len() / 8).saturating_sub(2);
    }
    let one = one / free.max(1) as f64;
    // Fewer blocks say too little.
    if blocks < 6 { one } else { one.max(eight / blocks as f64) }
}

#[derive(Clone)]
struct Edge {
    /// The derivative of the fine edge under its window, four bins a pixel.
    fine: Vec<f64>,
    /// Slope: columns a row.
    b: f64,
    /// Standard deviation of the MTF by the noise of the pixels, before the factor of the frequency.
    noise: f64,
    /// How much too high the MTF can be because the window cuts the ends of a soft edge.
    window: f64,
    /// By what part of itself the MTF can be off because the light changes from left to right beside the edge.
    shade: f64,
    /// How far the middle of the edge lies off the line between its ends, in pixels.
    bow: f64,
    /// What the compression of a JPEG can do.
    pressed: Option<Pressed>,
    /// Where `fine` begins, in bins from the middle column. The line of the edge moves with each value that is put back, and a place counted from it would move too.
    first: f64,
    /// The column of the edge in the first row, and how far a row lies off the straight line for each unit of `curl`.
    at: (f64, f64),
    /// From where to where the rise lies with the room beside it, and how far the pixels on both sides are used, in pixels from the edge.
    near: (f64, f64),
    reach: f64,
    /// The lone pixels in or beside the rise that were left out, by row and column.
    dead: Vec<(usize, usize)>,
    /// What could have been there instead.
    back: Vec<Back>,
}

/// A cut-off pixel, and the lowest and the highest value that fit there by the pixels at the same distance from the edge.
#[derive(Clone)]
struct Back {
    /// Row and column.
    at: (usize, usize),
    lo: f64,
    hi: f64,
    /// In or beside the rise of the edge.
    inside: bool,
}

/// The higher of two numbers. When one of them is no number, the answer is none either.
fn higher(a: f64, b: f64) -> f64 {
    if a.is_nan() || a >= b { a } else { b }
}

/// The products of two lists, added up.
fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// The lone pixels among the cut-off ones, when at least one is `inside`, in or beside the rise of the edge. None when one of those may be the edge itself,
/// cut off. `middle` is where the edge lies in a row, and `step` how far its two sides are apart. One that is not inside and has too few pixels at its distance
/// from the edge is not in the answer.
///
/// Where the light is cut off, the pixels at the same distance from the edge are near the end of the range too. So a pixel is lone only when it is far from
/// them: by more than a twentieth of the step and six times their scatter round a straight line, over half a pixel to both sides. Its neighbors have to fit in,
/// or it is a speck, a glare or a pixel that the camera has smeared. More than two cut-off pixels in the area are never lone ones.
///
/// What fits in its place is read from a parabola through the same pixels, with light that changes evenly along the edge, because the rise of a sharp edge is not
/// straight over a pixel. The room to both sides is the furthest that one of them lies off that curve, and four times their scatter at the least. A neighbor has
/// to be in that room too, with a fiftieth of the step to spare.
fn lone(im: &[Vec<f64>], cut: &[Vec<bool>], middle: &dyn Fn(usize) -> f64, inside: &dyn Fn(usize, usize) -> bool, step: f64) -> Option<Vec<Back>> {
    let (h, w) = (im.len(), im[0].len());
    let all: Vec<(usize, usize)> = cut.iter().enumerate().flat_map(|(y, r)| (0..w).filter(move |x| r[*x]).map(move |x| (y, x))).take(3).collect();
    if all.len() > 2 {
        return None;
    }
    // What the others at its distance from the edge say of a pixel. None when there are too few to say it.
    struct Like {
        /// How far it is from the straight line through them, and their scatter round that line.
        apart: f64,
        scatter: f64,
        /// The value that fits there, and the room to both sides.
        fit: f64,
        room: f64,
    }
    let off = |y: usize, x: usize| -> Option<Like> {
        let at = x as f64 - middle(y);
        // How far each one is across the edge and what it reads, and how far it is along the edge.
        let mut like: Vec<(f64, f64, f64)> = vec![];
        for (v, r) in im.iter().enumerate() {
            let here = middle(v) + at;
            let (from, to) = ((here - 0.5).ceil().max(0.), (here + 0.5).floor().min(w as f64 - 1.));
            if from <= to {
                let apart = |u: usize| !all.iter().any(|(a, b)| v.abs_diff(*a) <= 1 && u.abs_diff(*b) <= 1);
                like.extend((from as usize..=to as usize).filter(|u| apart(*u)).map(|u| (u as f64 - here, r[u], (v as f64 - y as f64) / h as f64)));
            }
        }
        if like.len() < 8 {
            return None;
        }
        let n = like.len() as f64;
        let (mp, mv) = (like.iter().map(|l| l.0).sum::<f64>() / n, like.iter().map(|l| l.1).sum::<f64>() / n);
        let (pp, pv) = like.iter().fold((0_f64, 0_f64), |s, l| (s.0 + (l.0 - mp).powi(2), s.1 + (l.0 - mp) * (l.1 - mv)));
        let slope = if pp > 0. { pv / pp } else { 0. };
        let there = mv - slope * mp;
        let rest: Vec<f64> = like.iter().map(|l| l.1 - there - slope * l.0).collect();
        let scatter = (rest.iter().map(|r| r * r).sum::<f64>() / (n - 2.)).sqrt();
        // The curve has four parts: a constant, a slope, a square, and the light along the edge. What the parts before it can say is taken off each one, so that
        // they are found one by one. One that has nothing left then is not used. Beside each part is its value at the pixel itself.
        let parts: Vec<(Vec<f64>, f64)> = vec![
            (vec![1.; like.len()], 1.),
            (like.iter().map(|l| l.0).collect(), 0.),
            (like.iter().map(|l| l.0 * l.0).collect(), 0.),
            (like.iter().map(|l| l.2).collect(), 0.),
        ];
        let mut left: Vec<f64> = like.iter().map(|l| l.1).collect();
        let mut fit = 0_f64;
        let mut used: Vec<(Vec<f64>, f64)> = vec![];
        for (mut part, mut here) in parts {
            let size = dot(&part, &part);
            for (old, there) in &used {
                let k = dot(&part, old) / dot(old, old);
                part.iter_mut().zip(old).for_each(|(p, o)| *p -= k * *o);
                here -= k * *there;
            }
            let own = dot(&part, &part);
            if own <= 1e-9 * size {
                continue;
            }
            let k = dot(&left, &part) / own;
            left.iter_mut().zip(&part).for_each(|(l, p)| *l -= k * *p);
            fit += k * here;
            used.push((part, here));
        }
        let usual = 4. * (dot(&left, &left) / (n - 4.)).sqrt();
        Some(Like { apart: (im[y][x] - there).abs(), scatter, fit, room: left.iter().fold(usual, |m, r| higher(m, r.abs())) })
    };
    let far = |y: usize, x: usize| off(y, x).is_some_and(|l| l.apart > 0.05 * step + 6. * l.scatter);
    let fits = |y: usize, x: usize| !cut[y][x] && off(y, x).is_some_and(|l| l.apart <= 0.02 * step + 4. * l.scatter && (im[y][x] - l.fit).abs() <= l.room + 0.02 * step);
    let odd: Vec<(usize, usize)> = all.iter().copied().filter(|(y, x)| inside(*y, *x)).collect();
    let alone = |y: usize, x: usize| (y.saturating_sub(1)..=(y + 1).min(h - 1)).all(|v| (x.saturating_sub(1)..=(x + 1).min(w - 1)).all(|u| (v, u) == (y, x) || fits(v, u)));
    if odd.is_empty() || !odd.iter().all(|(y, x)| far(*y, *x) && alone(*y, *x)) {
        return None;
    }
    Some(all.iter().filter_map(|&(y, x)| off(y, x).map(|l| Back { at: (y, x), lo: l.fit - l.room, hi: l.fit + l.room, inside: odd.contains(&(y, x)) })).collect())
}

/// `cut` marks the pixels at the lowest or highest value. `bent`: the pixels are placed along a curve of second order and not along a line.
/// `dead`: the lone pixels in the rise that are known, which are left out. None: they are looked for here.
fn edge(im: &[Vec<f64>], cut: &[Vec<bool>], dead: Option<&[(usize, usize)]>, bent: bool) -> Result<Edge, String> {
    let w = im[0].len();
    let d: Rows = im.iter().zip(cut).map(|(r, c)| mend(r, c)).map(|r| (1..w - 1).map(|i| (r[i + 1] - r[i - 1]) / 2.).collect()).collect();
    let lost = || "no edge from top to bottom was found in the area".to_string();
    let all = |at: Option<(f64, f64)>| -> Option<Vec<f64>> { d.iter().enumerate().map(|(y, r)| centroid(r, at.map(|(a, b)| a + b * y as f64))).collect() };
    let mut middles = all(None).ok_or_else(lost)?;
    let mut fit = line(&middles);
    for _ in 0..2 {
        middles = all(Some(fit)).ok_or_else(lost)?;
        fit = line(&middles);
    }
    let q = curve(&middles);
    let bow = (q * (im.len() as f64).powi(2) / 4.).abs();
    // The derivative begins one pixel in.
    let (a, b) = (fit.0 + 1., fit.1);
    // Only whole pixels of shift are used, so that every bin gets its share.
    let shift = (im.len() as f64 * b.abs()).floor();
    if shift < 1. {
        return Err("the edge moves less than a pixel from top to bottom; use more rows or a more slanted edge".into());
    }
    let rows = ((shift / b.abs()).round() as usize).min(im.len());
    let n = 4 * w;
    // Where the edge lies in a row.
    let middle = |y: usize| a + b * y as f64 + if bent { q * curl(y, im.len()) } else { 0. };
    let (mut sum, mut place, mut count) = (vec![0_f64; n], vec![0_f64; n], vec![0_usize; n]);
    let (mut lost_sum, mut lost_count) = (vec![0_f64; n], vec![0_usize; n]);
    for (y, r) in im.iter().take(rows).enumerate() {
        let here = middle(y);
        for (x, v) in r.iter().enumerate() {
            if cut[y][x] && dead.is_some_and(|d| d.contains(&(y, x))) {
                continue;
            }
            let at = (x as f64 - here) * 4. + (n / 2) as f64;
            let k = at.floor();
            if k >= 0. && k < n as f64 {
                let i = k as usize;
                if cut[y][x] {
                    lost_sum[i] += v;
                    lost_count[i] += 1;
                } else {
                    sum[i] += v;
                    place[i] += at - k;
                    count[i] += 1;
                }
            }
        }
    }
    // How many bins there are on both sides of the edge before the first one that stops.
    let reach = |stop: &dyn Fn(usize) -> bool| {
        let lo = (0..n / 2).rev().find(|k| stop(*k)).map_or(0, |k| k + 1);
        let hi = (n / 2..n).find(|k| stop(*k)).unwrap_or(n);
        (n / 2 - lo).min(hi - n / 2)
    };
    let few = || "fewer than 10 pixels lie on one side of the edge; move or widen the area".to_string();
    let side = reach(&|k| count[k] + lost_count[k] == 0);
    if side < 40 {
        return Err(few());
    }
    // The rise of the edge, from 10 to 90 %, with every pixel as it was read. As far again beyond it, and 3 pixels at the least, no pixel may be cut off.
    let first = n / 2 - side;
    let every: Vec<f64> = (first..n / 2 + side).map(|k| (sum[k] + lost_sum[k]) / (count[k] + lost_count[k]) as f64).collect();
    let quarter = side / 4;
    let (dark, bright) = (every[..quarter].iter().sum::<f64>() / quarter as f64, every[2 * side - quarter..].iter().sum::<f64>() / quarter as f64);
    let part = |i: usize| (every[i] - dark) / (bright - dark);
    let from = (0..side).rev().find(|i| part(*i) <= 0.1).unwrap_or(0);
    let to = (side..2 * side).find(|i| part(*i) >= 0.9).unwrap_or(2 * side - 1);
    let rise = to - from;
    let beyond = rise.max(12);
    let near = (first + from).saturating_sub(beyond)..(first + to + beyond + 1).min(n);
    let inside = lost_count[near.clone()].iter().sum::<usize>();
    if dead.is_none() && (1..=2).contains(&cut.iter().flatten().filter(|c| **c).count()) {
        // The rows by a cut-off pixel get their place from all the others, over and over until it stays: light beside it that is wrong too must not move the line
        // by which it is judged.
        let rows_by: Vec<usize> = (0..im.len()).filter(|&y| cut[y.saturating_sub(3)..(y + 4).min(im.len())].iter().any(|r| r.contains(&true))).collect();
        let mut clean = middles.clone();
        for _ in 0..30 {
            let ((ca, cb), cq) = (line(&clean), curve(&clean));
            for &y in &rows_by {
                clean[y] = ca + cb * y as f64 + cq * curl(y, im.len());
            }
        }
        let ((ca, cb), cq) = (line(&clean), curve(&clean));
        // A pixel further, and in every row, because the halves of the area have a rise and rows of their own.
        let wide = near.start.saturating_sub(4) as f64..(near.end + 4) as f64;
        let within = |y: usize, x: usize| wide.contains(&((x as f64 - middle(y)) * 4. + (n / 2) as f64));
        let along = |y: usize| ca + 1. + cb * y as f64 + cq * curl(y, im.len());
        if let Some(back) = lone(im, cut, &along, &within, (bright - dark).abs()) {
            let odd: Vec<(usize, usize)> = back.iter().filter(|b| b.inside).map(|b| b.at).collect();
            return edge(im, cut, Some(&odd), bent).map(|e| Edge { back, ..e });
        }
    }
    if inside > 0 {
        // The advice for one pixel says why it was not told apart from the edge. With more than two in the area, none was looked at.
        let hint = match inside {
            1 if cut.iter().flatten().filter(|c| **c).count() > 2 => ". If it is a dead pixel: Wave leaves one out only when the whole area has no more than two pixels at the lowest or highest value. Mark a smaller area. Squares that Wave finds can be written with --to found.csv and changed there",
            1 => ". If it is a dead pixel, Wave cannot tell it from the edge: the pixels round it are changed too, there is too much noise, or its side of the edge is close to full black or full white. Mark an area without it. Squares that Wave finds can be written with --to found.csv and changed there",
            _ => "",
        };
        return Err(format!("{inside} pixel{} in or beside the rise of the edge {} {CUT}{hint}", if inside == 1 { "" } else { "s" }, if inside == 1 { "is" } else { "are" }));
    }
    // Where a fifth of a bin is cut off, that is no stray pixel: the light itself is. Nothing from there on is used.
    let stop = |k: usize| count[k] == 0 || (lost_count[k] >= 2 && lost_count[k] * 5 >= count[k] + lost_count[k]);
    let all_of_it = side;
    let side = reach(&stop);
    if side < 40 {
        return Err(if side < all_of_it { format!("nearer than 10 pixels to the edge, pixels are {CUT}") } else { few() });
    }
    let e: Vec<f64> = (n / 2 - side..n / 2 + side).map(|k| sum[k] / count[k] as f64).collect();
    // The mean place of the pixels in each bin: at some angles they do not lie evenly in it.
    let p: Vec<f64> = (n / 2 - side..n / 2 + side).map(|k| k as f64 + place[k] / count[k] as f64).collect();
    let l: Vec<f64> = (1..e.len() - 1).map(|i| (e[i + 1] - e[i - 1]) / (p[i + 1] - p[i - 1])).collect();
    let mid = centroid(&l, None).ok_or_else(lost)?;
    let half = mid.min((l.len() - 1) as f64 - mid);
    if half < 20. {
        return Err("the light is too uneven beside the edge".into());
    }
    // The part of the window that the rise takes. A quarter of its square was the error on made-up soft edges.
    let soft = rise as f64 / half;
    if soft > 0.4 {
        return Err(format!("the edge is too soft for this area: it rises over {} pixels, and {} are left on a side; widen the area", d2(rise as f64 / 4.), d2(half / 4.)));
    }
    let window = |i: usize| if (i as f64 - mid).abs() > half { 0. } else { 0.54 + 0.46 * (PI * (i as f64 - mid) / half).cos() };
    let fine: Vec<f64> = l.iter().enumerate().map(|(i, v)| v * window(i)).collect();
    // The noise of one pixel: the scatter inside the bins of the outer halves, where the light is flat. The mean of each row there is taken off
    // first, because light that falls off from top to bottom is no noise.
    let outer = side / 2;
    let flats = [(n / 2 - side, n / 2 - outer), (n / 2 + outer, n / 2 + side)];
    let (mut off, mut squares, mut held, mut means) = (vec![0_f64; n], vec![0_f64; n], vec![0_usize; n], 0_usize);
    for (y, r) in im.iter().take(rows).enumerate() {
        let here = middle(y);
        for (first, end) in flats {
            let mut flat: Vec<(usize, f64)> = vec![];
            for (x, v) in r.iter().enumerate() {
                let k = ((x as f64 - here) * 4. + (n / 2) as f64).floor();
                if !cut[y][x] && k >= first as f64 && k < end as f64 {
                    flat.push((k as usize, *v));
                }
            }
            if flat.is_empty() {
                continue;
            }
            let mean = flat.iter().map(|p| p.1).sum::<f64>() / flat.len() as f64;
            for (k, v) in flat {
                off[k] += v - mean;
                squares[k] += (v - mean).powi(2);
                held[k] += 1;
            }
            means += 1;
        }
    }
    let scatter: f64 = (0..n).filter(|k| held[*k] > 0).map(|k| squares[k] - off[k] * off[k] / held[k] as f64).sum();
    let free = held.iter().map(|h| h.saturating_sub(1)).sum::<usize>().saturating_sub(means).max(1);
    let one = scatter.max(0.) / free as f64;
    let sides: Vec<Vec<f64>> = flats.iter().map(|(first, end)| (*first..*end).map(|k| off[k] / held[k].max(1) as f64).collect()).collect();
    let pixels = count[n / 2 - side..n / 2 + side].iter().sum::<usize>();
    let mean = pixels as f64 / (2 * side) as f64;
    let weight: f64 = (0..l.len()).map(|i| window(i).powi(2)).sum();
    let all = fine.iter().sum::<f64>();
    // Only the half of the noise that lies along the wave changes the size of the MTF.
    let noise = ((one / mean).max(unrest(&sides)) * weight / 2.).sqrt() / all.abs();
    // Light that changes from left to right adds to the step of the edge and so to the MTF at zero, against which all others are read.
    let open: f64 = (0..l.len()).map(window).sum();
    let lean = ((line(&e[..outer]).1 + line(&e[e.len() - outer..]).1) / 2. * open / all).abs();
    let shade = lean / (1. - lean).max(0.5);
    Ok(Edge { fine, b, noise, window: 0.25 * soft * soft, shade, bow, pressed: None, first: 1. - side as f64 + 4. * (a + b * (im.len() as f64 - 1.) / 2. - w as f64 / 2.), at: (a, q), near: ((near.start as f64 - (n / 2) as f64) / 4., (near.end as f64 - (n / 2) as f64) / 4.), reach: side as f64 / 4., dead: dead.unwrap_or_default().to_vec(), back: vec![] })
}

impl Edge {
    /// What the noise does to the MTF at f: it grows with the frequency, because the edge is differentiated.
    fn error(&self, f: f64) -> f64 {
        let g = f / (1. + self.b * self.b).sqrt() / 4.;
        self.noise * 2. * PI * g * (PI * g) / (PI * g).sin()
    }

    /// How far the method itself can be off.
    fn method(&self, f: f64) -> f64 {
        let usual = 0.01_f64.min(0.1 * f);
        // At a slope of 1 in 4 (14.0 deg) or 1 in 5 (11.3 deg) the pixels of all rows fall on the same few places, and the error grows with f.
        let few = [0.25_f64, 0.2].iter().any(|s| (self.b.abs() - *s).abs() < 0.006);
        if few { usual.max(0.045 * f) } else { usual }
    }

    /// What the method, twice the noise and the rounding of a JPEG can do together, and on top of it what uneven light does, which always pulls one way.
    fn doubt(&self, f: f64) -> f64 {
        let pressed = self.pressed.as_ref().map_or(0., |p| p.doubt(f));
        (2. * self.error(f)).hypot(self.method(f)).hypot(self.window).hypot(pressed) + self.shade * self.mtf(f)
    }

    /// The MTF at f cycles for a pixel, across the edge.
    fn mtf(&self, f: f64) -> f64 {
        let (c, s) = self.wave(f);
        c.hypot(s)
    }

    /// The same in two parts, a cosine and a sine that begin at the middle column. The MTF is their length.
    fn wave(&self, f: f64) -> (f64, f64) {
        let g = f / (1. + self.b * self.b).sqrt() / 4.;
        let (mut c, mut s, mut all) = (0_f64, 0_f64, 0_f64);
        for (i, v) in self.fine.iter().enumerate() {
            let x = 2. * PI * g * (i as f64 + self.first);
            c += v * x.cos();
            s += v * x.sin();
            all += v;
        }
        let sinc = |x: f64| if x.abs() < 1e-12 { 1. } else { x.sin() / x };
        let whole = all * sinc(2. * PI * g) * sinc(PI * g);
        (c / whole, s / whole)
    }
}

/// The edge with values put back for the pixels that were left out.
#[derive(Clone)]
struct Put {
    r: Reading,
    /// How much of its change counts in the bound.
    share: f64,
    /// All of them have their middle value here.
    middle: bool,
}

/// What one picture says at one frequency.
#[derive(Clone, Copy)]
struct Step {
    v: f64,
    /// How far it may be off.
    doubt: f64,
    /// The least and the most that it can be, without `moved`.
    lo: f64,
    hi: f64,
    /// What the pixels that were left out could have changed, on top of that.
    moved: f64,
}

/// The MTF of one area, with what it takes to judge its doubt.
#[derive(Clone)]
pub struct Reading {
    whole: Edge,
    up: Edge,
    low: Edge,
    /// The same edge placed along its bend, when the straight line makes the MTF too low.
    along: Option<Edge>,
    /// The edge lies on its side.
    pub level: bool,
    /// Degrees from upright or from level.
    pub angle: f64,
    pub rows: usize,
    /// Pixels at the lowest or highest value that were left out, and the places of the first of them in the picture.
    pub stray: (usize, Vec<(usize, usize)>),
    /// The places in the picture of the lone pixels in or beside the rise of the edge, which were left out too.
    pub dead: Vec<(usize, usize)>,
    /// The same edge with these put back.
    put: Vec<Put>,
    /// All pixels of the area.
    pub pixels: usize,
    /// The value of the bright side of an 8 bit picture, of 255, when much of the area has it and the noise cannot tell whether it is clipped there.
    still: Option<f64>,
    /// The MTF from 0 to 1 cy/px in `sharp::STEPS` steps, with the least and the most that it can be.
    pub curve: Vec<(f64, f64, f64)>,
    /// What the curve of one picture is made of.
    steps: Vec<Step>,
    /// The picture that it was read from, when there are several.
    from: String,
    /// The readings of the same edge in each picture, when there are several. What is above is then that of the first one, but for the angle and the curve.
    pictures: Vec<Reading>,
}

impl Reading {
    /// The reading of each picture.
    fn each(&self) -> &[Reading] {
        if self.pictures.is_empty() { std::slice::from_ref(self) } else { &self.pictures }
    }

    /// The MTF at f: in several pictures the mean.
    pub fn mtf(&self, f: f64) -> f64 {
        let all = self.each();
        all.iter().map(|r| r.whole.mtf(f)).sum::<f64>() / all.len() as f64
    }

    /// How far the MTF at f may be off.
    pub fn doubt(&self, f: f64) -> f64 {
        if self.pictures.is_empty() {
            let s = self.step(f);
            return s.doubt + s.moved;
        }
        let (v, lo, hi) = self.ends(f);
        (v - lo).max(hi - v)
    }

    /// The MTF at f, the least and the most that it can be.
    fn ends(&self, f: f64) -> (f64, f64, f64) {
        pooled(&self.each().iter().map(|r| r.step(f)).collect::<Vec<_>>())
    }

    /// The least that the MTF at f can be.
    pub fn least(&self, f: f64) -> f64 {
        self.ends(f).1
    }

    /// The most that the MTF at f can be.
    pub fn most(&self, f: f64) -> f64 {
        self.ends(f).2
    }

    /// How far the pixels that were left out can move the MTF at f. Any value between the two that were put back moves it by less than one of them: what a pixel
    /// adds to the cosine and the sine grows evenly with its value. The changes are added up and not only the largest is used, because the line of the edge moves a little
    /// with each value, and then pixels change their bins. With two pixels each one is in half of the four mixes, so a half of the sum is never less than the largest.
    fn moved(&self, f: f64, middle: bool, of: fn(&Reading) -> &Edge) -> f64 {
        if self.put.is_empty() {
            return 0.;
        }
        let (c, s) = of(self).wave(f);
        self.put
            .iter()
            .filter(|p| middle || !p.middle)
            .map(|p| {
                let (pc, ps) = of(&p.r).wave(f);
                p.share * (pc - c).hypot(ps - s)
            })
            .sum()
    }

    /// What this one picture says at f. Where pixels were left out, the widest doubt counts, of the readings without and with them.
    fn step(&self, f: f64) -> Step {
        let all: Vec<&Reading> = std::iter::once(self).chain(self.put.iter().map(|p| &p.r)).collect();
        let most = |of: &dyn Fn(&Reading) -> f64| all.iter().map(|r| of(r)).fold(0_f64, higher);
        let v = self.whole.mtf(f);
        let moved = self.moved(f, true, |r| &r.whole);
        let own = most(&|r| r.whole.doubt(f));
        // By noise alone the halves differ, by twice as much as the whole is off. Three standard deviations are allowed.
        let apart = most(&|r| (r.up.mtf(f) - r.low.mtf(f)).abs()) + self.moved(f, false, |r| &r.up) + self.moved(f, false, |r| &r.low);
        let allowed = all.iter().map(|r| 1.5 * r.up.doubt(f).hypot(r.low.doubt(f))).fold(f64::INFINITY, f64::min);
        let doubt = if apart > allowed { own.max(apart) } else { own };
        // A value under three standard deviations can be noise alone, because noise never makes the MTF negative.
        let lo = if v - moved < 3. * most(&|r| r.whole.error(f)) { 0. } else { v - doubt };
        // With a bow that lowers it, the most is more than the doubt above the value.
        let hi = v.max(most(&|r| r.along.as_ref().map_or(0., |e| e.mtf(f)))) + doubt;
        Step { v, doubt, lo, hi, moved }
    }

    /// What a reader has to know about this edge, and whether it is a warning. In several pictures the first one that has it is named.
    pub fn told(&self) -> Vec<(bool, String)> {
        let kinds: [(bool, fn(&Reading) -> String); 6] = [(true, Reading::bend), (true, Reading::uneven), (true, Reading::sharpened), (true, Reading::topped), (true, Reading::holes), (false, Reading::strays)];
        let mut told = vec![];
        for (warning, of) in kinds {
            let all: Vec<(&str, String)> = self.each().iter().map(|r| (r.from.as_str(), of(r))).filter(|x| !x.1.is_empty()).collect();
            let Some((from, text)) = all.first() else { continue };
            told.push((
                warning,
                match (self.pictures.is_empty(), all.len()) {
                    (true, _) => text.clone(),
                    (false, 1) => format!("in {from} {text}"),
                    (false, n) => format!("in {from} {text}. {} more of the pictures have this too", n - 1),
                },
            ));
        }
        told
    }

    /// What a reader has to know about the bow. Empty when it does not lower the MTF.
    fn bend(&self) -> String {
        let Some(e) = &self.along else { return String::new() };
        let f = self.mtf50().unwrap_or(0.5);
        format!(
            "the edge is bowed by {} pixels, and that makes the MTF too low: at {f:.4} cy/px it is {} along the straight line and {} along the bend. A limit fails only when both miss it. Say fit curve to read the edge along its bend",
            d2(self.whole.bow),
            d3(self.mtf(f)),
            d3(e.mtf(f))
        )
    }

    /// What a reader has to know about uneven light. Empty when it moves the MTF by less than 2 %.
    fn uneven(&self) -> String {
        if self.whole.shade < 0.02 {
            return String::new();
        }
        format!("the light beside the edge is uneven. That alone can move the MTF by {:.0} %, and the doubt is wider for it. Light the chart evenly, or mark a narrower area", 100. * self.whole.shade)
    }

    /// What a reader has to know when the curve rises over 1 by more than its doubt. A lens and a pixel only ever take contrast away.
    fn sharpened(&self) -> String {
        let Some((i, (v, _, _))) = self.curve[..=sharp::STEPS / 2].iter().enumerate().filter(|c| c.1 .1 > 1.02).max_by(|a, b| a.1 .0.total_cmp(&b.1 .0)) else { return String::new() };
        format!("the MTF rises to {} at {} cy/px. No lens gives more than 1, so the picture was sharpened, and MTF50 is higher than that of the lens. MTF50P is against the peak and moves less", d2(*v), fmt(i as f64 / sharp::STEPS as f64))
    }

    /// What a reader has to know about a bright side without noise in 8 bit. Empty when there is none.
    fn topped(&self) -> String {
        let Some(v) = self.still else { return String::new() };
        format!("the bright side is {v} of 255 over much of the area and shows no noise. A picture that is clipped at {v} can look the same when little of it is cut off or its contrast is low, and its MTF would be too high. Check that the camera was not at its limit, or save 16 bit")
    }

    /// How far the middle of the edge lies off the line between its ends, in pixels.
    pub fn bow(&self) -> f64 {
        let all = self.each();
        all.iter().map(|r| r.whole.bow).sum::<f64>() / all.len() as f64
    }

    fn mtf50(&self) -> Option<f64> {
        (1..=sharp::STEPS).map(|i| i as f64 / sharp::STEPS as f64).find(|f| self.mtf(*f) < 0.5)
    }

    /// What a reader has to know about lone pixels in the rise: what was seen, and not what it is. Empty when there is none.
    fn holes(&self) -> String {
        let places: Vec<String> = self.dead.iter().map(|(x, y)| format!("x {x} y {y}")).collect();
        let seen = match places.len() {
            0 => return String::new(),
            1 => format!("1 pixel in or beside the rise of the edge was left out: {}. It is at the lowest or highest value and does not fit the pixels at its distance from the edge, and its neighbors do", places[0]),
            n => format!("{n} pixels in or beside the rise of the edge were left out: {}. Each is at the lowest or highest value and does not fit the pixels at its distance from the edge, and its neighbors do", places.join(", ")),
        };
        let moved = self.steps[..=sharp::STEPS / 2].iter().map(|s| s.moved).fold(0_f64, higher);
        format!("{seen}. The picture does not show the cause: a dead or hot pixel, dust and a spot of light smaller than a pixel look the same. Wave also read the edge with the lowest, the middle and the highest value that fit there. From these readings, the MTF up to 0.5 cy/px can be off by {moved:.4} more, and the doubt of this picture is wider by that or more")
    }

    /// "2 pixels at the lowest or highest value were left out, at x 45 y 12, x 50 y 13; ...". Empty when there is none.
    fn strays(&self) -> String {
        let (n, at) = &self.stray;
        if *n == 0 {
            return String::new();
        }
        let places: Vec<String> = at.iter().map(|(x, y)| format!("x {x} y {y}")).collect();
        let more = if *n > at.len() { format!(" and {} more", n - at.len()) } else { String::new() };
        let share = 100. * *n as f64 / self.pixels as f64;
        let warn = if share > 0.5 { format!(". That is {share:.1} % of the area: check the exposure") } else { String::new() };
        format!("{n} pixel{} at the lowest or highest value, away from the edge, left out: {}{more}{warn}", if *n == 1 { "" } else { "s" }, places.join(", "))
    }

    /// "5.00 deg from upright, bowed by 0.02 pixels".
    pub fn lean(&self) -> String {
        format!("{} deg from {}, bowed by {} pixels", d2(self.angle), if self.level { "level" } else { "upright" }, d2(self.bow()))
    }
}

/// The MTF of one picture, or the mean of several, with the least and the most that it can be.
fn pooled(all: &[Step]) -> (f64, f64, f64) {
    if let [one] = all {
        // The MTF is never under 0.
        return (one.v, (one.lo - one.moved).max(one.lo.min(0.)), one.hi + one.moved);
    }
    let n = all.len() as f64;
    let mean = |of: fn(&Step) -> f64| all.iter().map(of).sum::<f64>() / n;
    let v = mean(|x| x.v);
    let sd = (all.iter().map(|x| (x.v - v).powi(2)).sum::<f64>() / (n - 1.)).sqrt();
    // Each value can be off by its `moved`, and the standard deviation then grows by this at the most.
    let more = (all.iter().map(|x| x.moved.powi(2)).sum::<f64>() / (n - 1.)).sqrt();
    // Beyond the end of the list the last one is a little too large, never too small.
    let apart = STUDENT[(all.len() - 2).min(STUDENT.len() - 1)] * (sd + more) / n.sqrt();
    let moved = mean(|x| x.moved);
    (v, v - (v - mean(|x| x.lo)).hypot(apart) - moved, v + (mean(|x| x.hi) - v).hypot(apart) + moved)
}

/// One reading from those of the same edge in several pictures.
pub fn together(names: &[String], all: Vec<Result<Reading, String>>) -> Result<Reading, String> {
    let mut pictures = vec![];
    for (name, one) in names.iter().zip(all) {
        let mut r = one.map_err(|why| format!("in {name} {why}"))?;
        r.from.clone_from(name);
        pictures.push(r);
    }
    let mut r = pictures.first().cloned().ok_or("no picture was read")?;
    if let Some(o) = pictures.iter().find(|o| o.level != r.level) {
        return Err(format!("the edge does not lie the same way in {} and in {}", r.from, o.from));
    }
    r.angle = pictures.iter().map(|p| p.angle).sum::<f64>() / pictures.len() as f64;
    if pictures.len() > 1 {
        r.curve = (0..=sharp::STEPS).map(|i| pooled(&pictures.iter().map(|p| p.steps[i]).collect::<Vec<_>>())).collect();
        r.pictures = pictures;
    }
    Ok(r)
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    match work(args) {
        Ok(o) => o,
        Err(e) => bad(&e),
    }
}

/// Whether an area can be read from the picture at all.
pub fn inside(p: &Picture, [x0, y0, w, h]: [usize; 4]) -> Result<(), String> {
    if x0.checked_add(w).is_none_or(|e| e > p.w) || y0.checked_add(h).is_none_or(|e| e > p.h) {
        return Err(format!("the area reaches outside the picture of {} x {} pixels", p.w, p.h));
    }
    if w < 20 || h < 20 {
        return Err("the area is at least 20 x 20 pixels".into());
    }
    if w.saturating_mul(h) > MOST_AREA {
        return Err(format!("an area of {w} x {h} pixels is more than {MOST_AREA}; mark a smaller one around the edge"));
    }
    Ok(())
}

/// The values of an area, the lowest first, each with the number of pixels that have it.
fn counted(raw: &[Vec<f64>]) -> Vec<(f64, usize)> {
    let mut all: Vec<f64> = raw.iter().flatten().copied().collect();
    all.sort_unstable_by(f64::total_cmp);
    all.chunk_by(|a, b| a == b).map(|same| (same[0], same.len())).collect()
}

/// The highest value that at least one in `share` of all pixels have. Dust or a hot pixel can lie above it: up to 1 brighter pixel for 100 that have it. With
/// more than that the light is not cut off there, and there is none.
fn plateau(values: &[(f64, usize)], share: usize) -> Option<f64> {
    let all: usize = values.iter().map(|v| v.1).sum();
    let at = values.iter().rposition(|v| v.1 * share >= all)?;
    let over: usize = values[at + 1..].iter().map(|v| v.1).sum();
    (over * 100 <= values[at].1).then_some(values[at].0)
}

/// Where the bright side of a 16 bit picture is cut off below the top of the range: a fifth of all pixels have the one highest value, while the dark
/// side shows noise. Light has more noise where it is bright, so no real edge looks like that. In 8 bit the steps can hide the noise: see `clipped_in_steps`.
fn flat_top(raw: &[Vec<f64>], values: &[(f64, usize)]) -> Option<f64> {
    let all: usize = values.iter().map(|v| v.1).sum();
    let rare = |v: &(f64, usize)| v.1 * 20 <= all;
    let top = plateau(values, 5)?;
    // A dead pixel is no dark side.
    let low = values.iter().find(|v| v.0 > 0.)?;
    // Brighter pixels can also be the noise of a quiet sensor. Then most of the dark side has one value too.
    let clear = values.last().is_some_and(|v| v.0 == top) || values.iter().filter(|v| v.0 < top).all(rare);
    (top > low.0 && rare(low) && clear && !in_8_bit(raw)).then_some(top)
}

/// Whether the numbers have only the 256 steps of 8 bit, also in a file of 16 bit that was made from one of 8.
fn in_8_bit(raw: &[Vec<f64>]) -> bool {
    let whole = |step: u32| raw.iter().flatten().all(|v| ((*v * 65535.).round() as u32) % step == 0);
    whole(257) || whole(256)
}

/// Whether the bright side of an 8 bit picture is cut off below 255, at the value that a tenth of all pixels have and hardly any exceed (`top`), while the noise of the
/// dark side, taken over to the bright side as light, would be half a step or more there. With that much noise some pixels lie higher.
/// The noise is the median of a - 2 b + c over pixels three apart in a row, which light that rises evenly does not change. It is 1.65 standard deviations.
fn clipped_in_steps(raw: &[Vec<f64>], top: f64, light: &dyn Fn(f64) -> f64) -> bool {
    const STEP: f64 = 1. / 255.;
    let mut all: Vec<f64> = raw.iter().flatten().copied().collect();
    all.sort_by(f64::total_cmp);
    let dark = all[all.len() / 10];
    if dark >= top {
        return false;
    }
    let most = dark + 0.15 * (top - dark);
    let side = all.iter().filter(|v| **v <= most).count();
    // A quiet side halfway between two steps jumps between the two. That is no noise of half a step: three values are asked for.
    if all[..side].chunk_by(|a, b| a == b).filter(|same| same.len() * 25 >= side).count() < 3 {
        return false;
    }
    let mut off: Vec<f64> = raw.iter().flat_map(|r| r.windows(7)).filter(|w| w.iter().all(|v| *v <= most)).map(|w| (w[0] - 2. * w[3] + w[6]).abs()).collect();
    if off.len() < 50 {
        return false;
    }
    off.sort_by(f64::total_cmp);
    let noise = off[off.len() / 2] / 1.65;
    let slope = |v: f64| light((v + STEP).min(1.)) - light((v - STEP).max(0.));
    noise * slope(dark) >= 0.5 * STEP * slope(top)
}

/// The highest value that a tenth of all pixels have, when at most 1 pixel for 100 of these lies more than a step of 8 bit above it. Noise that came in after the
/// light was cut off lies within that step.
fn pile(values: &[(f64, usize)]) -> Option<f64> {
    let all: usize = values.iter().map(|v| v.1).sum();
    let at = values.iter().rposition(|v| v.1 * 10 >= all)?;
    let (top, held) = values[at];
    let over: usize = values[at + 1..].iter().filter(|v| v.0 > top + 1.5 / 255.).map(|v| v.1).sum();
    (over * 100 <= held).then_some(top)
}

/// The longest rise, from 1 to 99 % of the step and in pixels along a row, that an edge as sharp as a pixel has. A pixel gathers the light over its own width, so that rise is
/// 1 pixel long and a little more by the lean, and near 11.3 and 14.0 deg the pixels of all rows lie up to a quarter of a pixel apart. In the copy in Python it was up
/// to 1.48 pixels wherever such an edge was seen to stop.
///
/// Up to here no number tells the two apart. At 5 deg an edge as sharp as a pixel, with nothing cut off, had shares of 0.25 and 0.28, a rise of 1.00 pixels and an MTF50 of
/// 0.60. An edge with an MTF50 of 0.22 that lost 28 % of its step at both sides had 0.24, 0.25, 0.98 and 0.62. A longer rise is no single pixel.
const ONE_PIXEL: f64 = 1.5;

/// How the rise of an edge ends, at its dark and at its bright side.
struct Ends {
    /// How long the whole rise is, from the beginning of the first part to the end of the last one, in pixels.
    rise: f64,
    /// How long the last part is, in pixels.
    long: [f64; 2],
    /// The same as a part of the half of the rise before it, over what a Gaussian blur has: about 1 where light runs out, near 0 where it is cut off.
    share: [f64; 2],
}

/// How far from its middle a Gaussian step has the part `p` left, in standard deviations, by formula 26.2.23 of Abramowitz and Stegun (wrong by less than 0.00045).
fn tail(p: f64) -> f64 {
    let t = (-2. * p.ln()).sqrt();
    t - (2.515_517 + t * (0.802_853 + t * 0.010_328)) / (1. + t * (1.432_788 + t * (0.189_269 + t * 0.001_308)))
}

/// The ends of the rise of an edge that was found, from the light of one channel. The pixels of the rise are put in order by their distance from the edge, and neighbors
/// that do not rise are pooled until all of them do, so that noise does not count as a rise. The last part goes from 1 to 5 % of the step and from 95 to 99 %, or
/// begins further in when a `step` of the file is more than that can show. None when the contrast has too few steps, or no such rise is there. No number for an end
/// where the picture was sharpened.
fn ends(im: &[Vec<f64>], cut: &[Vec<bool>], e: &Edge, step: f64) -> Option<Ends> {
    let (mut rise, mut left, mut right): (Vec<(f64, f64)>, Vec<f64>, Vec<f64>) = (vec![], vec![], vec![]);
    for (y, r) in im.iter().enumerate() {
        let here = e.at.0 + e.b * y as f64 + e.at.1 * curl(y, im.len());
        for (x, v) in r.iter().enumerate() {
            let d = x as f64 - here;
            if cut[y][x] || d.abs() >= e.reach {
                continue;
            }
            if d >= e.near.0 && d <= e.near.1 {
                rise.push((d, *v));
            } else if d < 0. {
                left.push(*v);
            } else {
                right.push(*v);
            }
        }
    }
    if left.len() < 10 || right.len() < 10 {
        return None;
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let (l, r) = (mean(&left), mean(&right));
    let (dark, bright) = (l.min(r), l.max(r));
    let least = (1.5 * step / (bright - dark)).max(0.01);
    if !(bright > dark && least <= 0.0375) {
        return None;
    }
    // From dark to bright, whichever side is which.
    for (d, v) in &mut rise {
        *d = if l > r { -*d } else { *d };
        *v = (*v - dark) / (bright - dark);
    }
    // Sharpening makes the light swing over its flat side, and such an end is steep without any clipping. Half a pixel at a time, so that noise is no swing.
    let mut halves = vec![(0_f64, 0_usize); (4. * e.reach) as usize + 1];
    for (d, v) in &rise {
        let h = &mut halves[((d + e.reach) * 2.) as usize];
        h.0 += v;
        h.1 += 1;
    }
    let (low, high) = halves.iter().filter(|h| h.1 >= 4).map(|h| h.0 / h.1 as f64).fold((0_f64, 1_f64), |(a, b), v| (a.min(v), b.max(v)));
    let swings = [low < -1.5 * least, high > 1. + 1.5 * least];
    rise.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Each pool: the sum of its values, how many they are, and its first and last place.
    let mut pools: Vec<(f64, f64, f64, f64)> = vec![];
    for (d, v) in rise {
        let mut new = (v, 1., d, d);
        while let Some(old) = pools.last().copied().filter(|o| o.0 * new.1 >= new.0 * o.1) {
            pools.pop();
            new = (old.0 + new.0, old.1 + new.1, old.2, new.3);
        }
        pools.push(new);
    }
    // Where the rise goes through a level, between the end of one pool and the beginning of the next.
    let through = |level: f64| -> Option<f64> {
        let i = pools.iter().position(|p| p.0 / p.1 >= level).filter(|i| *i > 0)?;
        let (a, b) = (pools[i - 1], pools[i]);
        let (low, high) = (a.0 / a.1, b.0 / b.1);
        Some(a.3 + (b.2 - a.3) * (level - low) / (high - low))
    };
    let from = (3. * least).max(0.05);
    let (a, b, c, d, z) = (through(least)?, through(from)?, through(0.5)?, through(1. - from)?, through(1. - least)?);
    let usual = (tail(least) - tail(from)) / tail(from);
    // An end that swings over says nothing: with no number for it, no comparison holds.
    let of = |side: usize, v: f64| if swings[side] { f64::NAN } else { v };
    Some(Ends { rise: z - a, long: [of(0, b - a), of(1, z - d)], share: [of(0, (b - a) / (c - b) / usual), of(1, (z - d) / (d - c) / usual)] })
}

/// The side at which the light is cut off, 0 for the dark and 1 for the bright one. `piles`: whether much of the area has one value there.
/// One side that stops at once beside one that runs out is cut off. A rise that stops on both sides can be a blur with an end, such as that of a moving camera, so
/// there both sides have to stop much more suddenly.
fn stops(e: &Ends, piles: [bool; 2]) -> Option<usize> {
    let alone = |s: usize| piles[s] && e.share[s] < 0.6 && e.long[s] < 0.65 * e.long[1 - s];
    if let Some(s) = [1, 0].into_iter().find(|s| alone(*s)) {
        return Some(s);
    }
    (piles == [true, true] && e.share.iter().all(|s| *s < 0.4)).then_some(1)
}

/// One edge with its two halves and its bend. `dead`: as in `edge`.
fn parts(im: &[Vec<f64>], cut: &[Vec<bool>], dead: Option<&[(usize, usize)]>, bent: bool, level: bool, pressed: Option<&Pressed>) -> Result<Reading, String> {
    let mut whole = edge(im, cut, dead, bent)?;
    // The halves and the bend leave out the same pixels, and look for no others.
    let gone = whole.dead.clone();
    let angle = whole.b.atan().to_degrees();
    if !(2. ..=15.).contains(&angle.abs()) {
        return Err(format!("the edge is {} deg from {}, and 2 to 15 deg are needed", d2(angle), if level { "level" } else { "upright" }));
    }
    let half = im.len() / 2;
    let gone_up: Vec<(usize, usize)> = gone.iter().copied().filter(|d| d.0 < half).collect();
    let gone_low: Vec<(usize, usize)> = gone.iter().filter(|d| d.0 >= half).map(|d| (d.0 - half, d.1)).collect();
    let (mut up, mut low) = match (edge(&im[..half], &cut[..half], Some(&gone_up), bent), edge(&im[half..], &cut[half..], Some(&gone_low), bent)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return Err(format!("in one half of the area {e}, so the two halves cannot be compared")),
    };
    for e in [&mut whole, &mut up, &mut low] {
        e.pressed = pressed.cloned();
    }
    let pixels = im.iter().map(Vec::len).sum();
    let mut r = Reading { whole, up, low, along: None, level, angle, rows: im.len(), stray: (0, vec![]), dead: vec![], put: vec![], pixels, still: None, curve: vec![], steps: vec![], from: String::new(), pictures: vec![] };
    if !bent {
        // Noise alone bends an edge by a few hundredths of a pixel and moves the MTF by under 0.01.
        let f = r.mtf50().unwrap_or(0.5);
        r.along = edge(im, cut, Some(&gone), true).ok().filter(|e| e.mtf(f) - r.mtf(f) > 0.01);
    }
    Ok(r)
}

/// The edge with the pixels of `back` put back: every mix of their lowest and highest values, and all of them at the middle. There are two at most.
fn put_back(im: &[Vec<f64>], cut: &[Vec<bool>], back: &[Back], bent: bool, level: bool, pressed: Option<&Pressed>) -> Result<Vec<Put>, String> {
    if back.is_empty() {
        return Ok(vec![]);
    }
    let share = 1. / back.len() as f64;
    let mut mixes: Vec<(f64, bool, Vec<f64>)> = (0..1_usize << back.len()).map(|mix| (share, false, back.iter().enumerate().map(|(i, b)| if mix & (1 << i) == 0 { b.lo } else { b.hi }).collect())).collect();
    mixes.push((1., true, back.iter().map(|b| (b.lo + b.hi) / 2.).collect()));
    let one = |(share, middle, values): (f64, bool, Vec<f64>)| -> Result<Put, String> {
        let (mut im, mut cut) = (im.to_vec(), cut.to_vec());
        for (b, v) in back.iter().zip(values) {
            let (y, x) = b.at;
            im[y][x] = v;
            cut[y][x] = false;
        }
        let r = parts(&im, &cut, Some(&[]), bent, level, pressed).map_err(|e| format!("a pixel in or beside the rise of the edge does not fit, and with a value that fits in its place {e}"))?;
        Ok(Put { r, share, middle })
    };
    mixes.into_iter().map(one).collect()
}

/// The MTF of the edge in one area, or why there is none. `c`: red, green, blue or the luminance; a grey picture has only 0.
pub fn reading(p: &Picture, [x0, y0, w, h]: [usize; 4], c: usize, gamma: f64, bent: bool) -> Result<Reading, String> {
    let light = |v: f64| {
        if gamma > 0. {
            v.powf(gamma)
        } else if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    // The luminance is a sum of light and not of the numbers in the file. A pixel that is cut off in one channel is cut off in the sum.
    let mix: Vec<(usize, f64)> = if c == LUMINANCE { WEIGHTS.iter().copied().enumerate().collect() } else { vec![(c, 1.)] };
    let (mut im, mut numbers): (Rows, Rows) = (vec![vec![0.; w]; h], vec![vec![0.; w]; h]);
    let mut cut = vec![vec![false; w]; h];
    let mut still = None;
    // The channels with much of the area at one value: the channel, that value at the dark and at the bright side, and a step of the file as light.
    let mut piled: Vec<(Rows, [Option<f64>; 2], f64, f64)> = vec![];
    for (c, share) in mix {
        let raw: Rows = (y0..y0 + h).map(|y| (x0..x0 + w).map(|x| p.at(x, y, c)).collect()).collect();
        let values = counted(&raw);
        let top = values.last().map_or(0., |v| v.0);
        // A sensor of 10, 12 or 14 bit in a file of 16 is full at its own top, written at the low or the high end of the 16 bits.
        let sensor = if !p.sixteen() {
            None
        } else if [1023, 4095, 16383, 65472, 65520, 65532].contains(&((top * 65535.).round() as u32)) {
            Some(top)
        } else {
            flat_top(&raw, &values)
        };
        // 8 bit, below 255, and much of the area at one value with hardly any above it: cut off when the noise says so, and told when nothing can say it.
        // Dust and hot pixels lie far above that value. A pixel one step above it is the noise of a side that is not cut off.
        let even = plateau(&values, 10).filter(|v| *v < 1. && in_8_bit(&raw) && !values.iter().any(|u| u.0 > *v && u.0 < *v + 1.5 / 255.));
        let full = sensor.or_else(|| even.filter(|v| clipped_in_steps(&raw, *v, &light)));
        if let (Some(v), None) = (even, full) {
            still = Some((v * 255.).round());
        }
        for (y, r) in raw.iter().enumerate() {
            for (x, v) in r.iter().enumerate() {
                cut[y][x] |= *v <= 0. || *v >= 1. || full.is_some_and(|t| *v >= t);
                im[y][x] += share * light(*v);
                numbers[y][x] += share * v;
            }
        }
        // What is at the end of the range, or was found to be cut off by its noise, is marked in `cut` already.
        let high = pile(&values).filter(|v| *v < 1. && full.is_none());
        let low = pile(&values.iter().rev().map(|v| (-v.0, v.1)).collect::<Vec<_>>()).map(|v| -v).filter(|v| *v > 0.);
        if high.is_some() || low.is_some() {
            let (of, step) = if in_8_bit(&raw) { (255., 1. / 255.) } else { (65535., 1. / 1023.) };
            let (bottom, top) = (low.unwrap_or(values[0].0), high.unwrap_or(top));
            let as_light = (light(top) - light((top - step).max(0.))).max(light(bottom + step) - light(bottom));
            piled.push((raw, [low, high], of, as_light));
        }
    }
    let mut stray = (0_usize, vec![]);
    for (y, r) in cut.iter().enumerate() {
        for x in (0..w).filter(|x| r[*x]) {
            stray.0 += 1;
            if stray.1.len() < 5 {
                stray.1.push((x0 + x, y0 + y));
            }
        }
    }
    // The edge runs the way in which the light changes least.
    let along: f64 = im.iter().map(|r| (r[w - 1] - r[0]).abs()).sum::<f64>() / h as f64;
    let down: f64 = (0..w).map(|x| (im[h - 1][x] - im[0][x]).abs()).sum::<f64>() / w as f64;
    let level = down > along;
    // How far the two sides of the edge are apart in the numbers of the file.
    let apart = if level { (0..w).map(|x| numbers[h - 1][x] - numbers[0][x]).sum::<f64>() / w as f64 } else { numbers.iter().map(|r| r[w - 1] - r[0]).sum::<f64>() / h as f64 };
    let pressed = p.packed.as_ref().map(|k| k.on(255. * apart.abs(), level, c));
    if level {
        im = (0..w).map(|x| im.iter().map(|r| r[x]).collect()).collect();
        cut = (0..w).map(|x| cut.iter().map(|r| r[x]).collect()).collect();
    }
    let mut r = parts(&im, &cut, None, bent, level, pressed.as_ref())?;
    for (raw, piles, of, step) in piled {
        let mut one: Rows = raw.iter().map(|r| r.iter().map(|v| light(*v)).collect()).collect();
        if level {
            one = (0..w).map(|x| one.iter().map(|r| r[x]).collect()).collect();
        }
        let Some(e) = ends(&one, &cut, &r.whole, step) else { continue };
        let side = stops(&e, piles.map(|p| p.is_some()));
        if let Some((side, v)) = side.and_then(|s| piles[s].map(|v| (["dark", "bright"][s], v))) {
            let v = (v * of).round();
            if e.rise <= ONE_PIXEL {
                return Err(format!("the rise of the edge stops at once at its {side} side and is only {} pixels long. Warning: the {side} side is {v} of {of} over much of the area. It cannot be told whether light is cut off there or the edge is as sharp as a pixel; expose for the middle of the range, so that the noise of the camera shows on both sides", d2(e.rise)));
            }
            return Err(format!("the rise of the edge stops at once at its {side} side. Warning: the {side} side is {v} of {of} over much of the area. Light that is not cut off runs out slowly, so the picture may be clipped (cut off) there and look sharper than it is; expose for the middle of the range"));
        }
    }
    r.dead = r.whole.dead.iter().map(|(row, column)| if level { (x0 + row, y0 + column) } else { (x0 + column, y0 + row) }).collect();
    // There are two cut-off pixels at most when one is lone, so all their places are in the list.
    stray.0 -= r.dead.len();
    stray.1.retain(|at| !r.dead.contains(at));
    r.stray = stray;
    r.still = still;
    r.put = put_back(&im, &cut, &r.whole.back, bent, level, pressed.as_ref())?;
    // At 0 the MTF is 1 by its own meaning.
    r.steps = (0..=sharp::STEPS).map(|i| if i == 0 { Step { v: 1., doubt: 0., lo: 1., hi: 1., moved: 0. } } else { r.step(i as f64 / sharp::STEPS as f64) }).collect();
    r.curve = r.steps.iter().map(|s| pooled(std::slice::from_ref(s))).collect();
    // A curve that never falls reads as sharp, so one that is no number must not get that far.
    if r.curve.iter().any(|c| !(c.0.is_finite() && c.1.is_finite() && c.2.is_finite())) {
        return Err("the numbers in the area give no MTF".into());
    }
    Ok(r)
}

/// "30 75 %" or "30 % 75 %". Empty when one of them is no number.
fn numbers(s: &str) -> Vec<f64> {
    s.replace('%', " ").split_whitespace().map(|x| x.parse::<f64>().ok().filter(|v| v.is_finite())).collect::<Option<_>>().unwrap_or_default()
}

/// Where the edges are.
enum Edges {
    /// None: the whole picture.
    One(Option<[usize; 4]>),
    Many(Where),
}

/// What the line says, before a picture is read.
pub struct Job {
    edges: Edges,
    gamma: f64,
    channel: Option<usize>,
    bent: bool,
    pub scale: Scale,
    pub borders: [f64; 2],
    pub weights: [f64; 3],
    /// The limits as they were typed.
    pub typed: Vec<String>,
    /// The limits on one edge.
    limits: Vec<Ask>,
    /// The limits on many.
    asked: Vec<(regions::Of, Ask)>,
    pub unit: Option<String>,
}

/// What was read from one picture, before the limits are held against it.
pub struct View {
    size: (usize, usize),
    seen: Seen,
    /// What the file says about itself.
    notes: Vec<String>,
}

/// What was read from the pictures of one unit.
pub struct Measured {
    pub head: String,
    /// The name of each picture and what was read from it, when there are several.
    pub pictures: Vec<(String, Field)>,
    pub regions: Vec<Region>,
    pub told: Vec<Item>,
    pub held: Vec<Held>,
    pub notes: Vec<String>,
    /// Whether the regions are not known to be all of them.
    pub short: bool,
}

impl Job {
    pub fn read(lines: &[String]) -> Result<Job, String> {
        let mut unit: Option<String> = None;
        let (mut area, mut gamma, mut channel, mut pixel): (Option<Option<[usize; 4]>>, Option<f64>, Option<usize>, Option<f64>) = (None, None, None, None);
        let (mut height, mut bent): (Option<f64>, Option<bool>) = (None, None);
        let mut asked: Vec<String> = vec![];
        let (mut list, mut borders, mut weights): (Option<String>, Option<[f64; 2]>, Option<[f64; 3]>) = (None, None, None);
        let mut squares: Option<Option<usize>> = None;
        for cell in lines.iter().flat_map(|l| cells(l)) {
            let low = cell.to_lowercase();
            let (word, tail) = low.split_once(' ').map_or((low.as_str(), ""), |(a, b)| (a, b.trim()));
            let twice = match word {
                "area" => {
                    let n: Vec<usize> = tail.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                    match n.as_slice() {
                        [x, y, w, h] if tail.split_whitespace().count() == 4 => area.replace(Some([*x, *y, *w, *h])).is_some(),
                        _ => return Err(format!("\"{cell}\": write it as area X Y WIDTH HEIGHT in whole pixels")),
                    }
                }
                "whole" if tail == "picture" => area.replace(None).is_some(),
                "linear" if tail.is_empty() => gamma.replace(1.).is_some(),
                // 0 stands for the curve of sRGB, which is no power.
                "srgb" if tail.is_empty() => gamma.replace(0.).is_some(),
                "gamma" => gamma.replace(tail.parse::<f64>().ok().filter(|g| (0.2..=5.).contains(g)).ok_or_else(|| format!("\"{cell}\": a gamma is a number such as 2.2"))?).is_some(),
                "channel" => {
                    let c = CHANNELS.iter().position(|c| *c == tail).ok_or_else(|| format!("\"{cell}\": channel luminance, red, green or blue"))?;
                    channel.replace(c).is_some()
                }
                "pixel" => pixel.replace(mm(tail).filter(|p| *p > 0.).ok_or_else(|| format!("\"{cell}\": write it as pixel 3.45 um"))?).is_some(),
                "picture" => {
                    let h = tail.strip_prefix("height").and_then(number_and_unit).filter(|(h, u)| *h >= 20. && ["px", "pixels", "lines"].contains(&u.as_str()));
                    height.replace(h.ok_or_else(|| format!("\"{cell}\": write it as picture height 2592 px"))?.0).is_some()
                }
                "fit" if ["straight", "curve"].contains(&tail) => bent.replace(tail == "curve").is_some(),
                "find" => {
                    let n: Vec<&str> = tail.split_whitespace().collect();
                    let many = match n.as_slice() {
                        ["squares"] => Some(None),
                        [n, "square" | "squares"] => n.parse::<usize>().ok().filter(|n| *n > 0).map(Some),
                        _ => None,
                    };
                    squares.replace(many.ok_or_else(|| format!("\"{cell}\": write it as find 15 squares, with the number of squares in the picture"))?).is_some()
                }
                // The name of the file keeps its capitals.
                "regions" if !tail.is_empty() => list.replace(cell[word.len()..].trim().to_string()).is_some(),
                "unit" if !tail.is_empty() => unit.replace(cell[word.len()..].trim().to_string()).is_some(),
                "borders" => {
                    let n = numbers(tail);
                    match n.as_slice() {
                        [a, b] if 0. < *a && a < b && *b < 100. => borders.replace([*a, *b]).is_some(),
                        _ => return Err(format!("\"{cell}\": write it as borders 30 75 %")),
                    }
                }
                "weights" => {
                    let n = numbers(tail);
                    match n.as_slice() {
                        [a, b, c] if n.iter().all(|x| (0. ..=1000.).contains(x)) => weights.replace([*a, *b, *c]).is_some(),
                        _ => return Err(format!("\"{cell}\": write it as weights 1 0.75 0.25, for centre, part way and corner")),
                    }
                }
                w if w.starts_with("mtf") || regions::WORDS.contains(&w) => {
                    asked.push(low.clone());
                    false
                }
                _ => return Err(format!("\"{cell}\" is not read by edge; see: wave edge --help")),
            };
            if twice {
                return Err(format!("\"{cell}\": given twice"));
            }
        }
        if usize::from(area.is_some()) + usize::from(list.is_some()) + usize::from(squares.is_some()) > 1 {
            return Err("say one of area, regions and find squares".into());
        }
        if area.is_some() && (borders.is_some() || weights.is_some()) {
            return Err("borders and weights belong to a file of regions: regions REGIONS.csv".into());
        }
        let edges = match (area, &list, squares) {
            (Some(a), ..) => Edges::One(a),
            (_, Some(path), _) => Edges::Many(Where::File(regions::list(path)?)),
            (.., Some(n)) => Edges::Many(Where::Squares(n)),
            _ => return Err("say where the edge is: area X Y WIDTH HEIGHT, whole picture, regions REGIONS.csv for many edges, or find 15 squares for a chart".into()),
        };
        let gamma = gamma.ok_or("say how the numbers follow the light: linear, srgb or gamma 2.2")?;
        let scale = Scale { pixel, height };
        let typed = asked.clone();
        // Read before the picture, so that a wrong line is told at once.
        let (limits, asked) = match &edges {
            Edges::One(_) => (asked.iter().map(|cell| sharp::ask(cell, &scale)).collect::<Result<Vec<Ask>, String>>()?, vec![]),
            Edges::Many(from) => (vec![], regions::limits(&asked, &scale, from)?),
        };
        Ok(Job { edges, gamma, channel, bent: bent.unwrap_or(false), scale, borders: borders.unwrap_or([30., 75.]), weights: weights.unwrap_or([1., 0.75, 0.25]), typed, limits, asked, unit })
    }

    /// Whether the regions lie in groups.
    pub fn many(&self) -> bool {
        matches!(self.edges, Edges::Many(_))
    }

    /// Whether the whole picture is the edge, so that its size says nothing.
    pub fn whole(&self) -> bool {
        matches!(self.edges, Edges::One(None))
    }

    /// How many limits were typed.
    pub fn count(&self) -> usize {
        self.limits.len() + self.asked.len()
    }

    pub fn finds(&self) -> bool {
        matches!(self.edges, Edges::Many(Where::Squares(_)))
    }

    /// The SHA-256 of the file of regions.
    pub fn list_sum(&self) -> Option<(String, String)> {
        match &self.edges {
            Edges::Many(Where::File(l)) => Some((l.path.clone(), l.sum.clone())),
            _ => None,
        }
    }

    /// The settings as they stand on a page.
    pub fn settings(&self) -> Vec<(String, String)> {
        let light = match self.gamma {
            1. => "linear".to_string(),
            g if g > 0. => format!("gamma {}", fmt(g)),
            _ => "srgb".to_string(),
        };
        let mut settings = vec![("Numbers follow the light".to_string(), light), ("Fit".to_string(), if self.bent { "curve" } else { "straight" }.to_string())];
        if let Some(c) = self.channel {
            settings.push(("Channel".into(), CHANNELS[c].into()));
        }
        if let Some(x) = self.scale.pixel {
            settings.push(("Pixel pitch".into(), format!("{} um", fmt(x * 1000.))));
        }
        if let Some(x) = self.scale.height {
            settings.push(("Picture height".into(), format!("{} px", fmt(x))));
        }
        if let Edges::Many(from) = &self.edges {
            settings.push(("Borders of the groups".into(), format!("{} and {} %", fmt(self.borders[0]), fmt(self.borders[1]))));
            settings.push(("Weights".into(), self.weights.iter().map(|w| fmt(*w)).collect::<Vec<_>>().join(", ")));
            if let Where::Squares(n) = from {
                settings.push(("Regions".into(), format!("the sides of the dark squares that were found; typed: {}", n.map_or("no number".to_string(), |n| format!("{n} squares")))));
            }
        }
        settings
    }

    /// Reads the edges of one picture.
    pub fn view(&self, p: &Picture) -> Result<View, String> {
        let c = p.channel(self.channel)?;
        let seen = match &self.edges {
            Edges::Many(from) => regions::see(from, !self.asked.is_empty(), &regions::Setup { picture: p, channel: c, gamma: self.gamma, bent: self.bent, scale: self.scale, borders: self.borders })?,
            Edges::One(area) => {
                let area = area.unwrap_or([0, 0, p.w, p.h]);
                inside(p, area)?;
                let got = reading(p, area, c, self.gamma, self.bent);
                Seen { regions: vec![Region { name: "edge".into(), area, far: 0., group: 0, got }], held: vec![], notes: vec![], gap: None }
            }
        };
        let mut notes = p.notes.clone();
        if p.packed.is_some() && self.gamma == 1. {
            notes.push("Warning: linear was typed, and the JPEG of a camera is almost never linear. If this one follows sRGB, the MTF is another one: type srgb.".into());
        }
        Ok(View { size: (p.w, p.h), seen, notes })
    }

    /// Holds the limits against the pictures of one unit. `names` are theirs, in the same order.
    pub fn judge(&self, names: &[String], views: Vec<View>) -> Result<Measured, String> {
        let size = views.first().ok_or("no picture was read")?.size;
        let (own, seen): (Vec<Vec<String>>, Vec<Seen>) = views.into_iter().map(|v| (v.notes, v.seen)).unzip();
        let many = names.len() > 1;
        let doubt = "The MTF is that of lens, sensor and any sharpening in the camera together. The doubt is that of the method, twice the noise and what uneven light can do, or the difference between the two halves of an area.";
        let mut notes = vec![if many {
            format!("{doubt} Each MTF is the mean of {} pictures, and the doubt has room for how much they differ: 95 % by Student's t.", names.len())
        } else {
            format!("{doubt} It is for this picture; the next one can differ by more.")
        }];
        notes.extend(regions::said(names, &own));
        let place = if many { format!("{} pictures", names.len()) } else { "a picture".to_string() };
        let from = match &self.edges {
            Edges::Many(from) => from,
            Edges::One(_) => return Ok(self.judge_one(names, seen, notes)),
        };
        let a = regions::work(&regions::Rule { from, limits: &self.asked, scale: self.scale, borders: self.borders, weights: self.weights }, names, seen);
        notes.extend(a.notes);
        Ok(Measured { head: format!("{} regions in {place} of {} x {} pixels.", a.regions.len(), size.0, size.1), pictures: a.pictures, regions: a.regions, told: a.told, held: a.held, notes, short: a.short })
    }

    /// The same for one edge.
    fn judge_one(&self, names: &[String], seen: Vec<Seen>, mut notes: Vec<String>) -> Measured {
        let hold = |got: &Result<Reading, String>| -> Vec<Held> {
            self.limits
                .iter()
                .map(|a| match got {
                    Ok(r) => sharp::judge("", &a.metric.name(), a, &sharp::find(r, &a.metric)),
                    Err(why) => sharp::unheld("edge", a, why.clone()),
                })
                .collect()
        };
        let mut told = vec![];
        let (mut pictures, mut alone, mut left): (Vec<(String, Field)>, Vec<Vec<Held>>, Vec<bool>) = (vec![], vec![], vec![]);
        if names.len() > 1 {
            for (name, s) in names.iter().zip(&seen) {
                let field = regions::field(&s.regions, &self.weights, false);
                let text = match (&field.lowest, s.regions.first().map(|r| &r.got)) {
                    (Some((_, v)), _) => format!("MTF50 {v:.4} cy/px"),
                    (None, Some(Err(why))) => why.clone(),
                    _ => "MTF50 over 1 cy/px".to_string(),
                };
                told.push(Item::tagged("Picture", name, V::Pass, text));
                pictures.push((name.clone(), field));
                alone.push(s.regions.iter().flat_map(|r| hold(&r.got)).collect());
                left.push(s.left_out());
            }
        }
        // One edge has no name that could be missing in a picture.
        let (regions, _) = regions::join(names, seen);
        let got = regions.first().map(|r| &r.got);
        let mut held: Vec<Held> = got.map(hold).unwrap_or_default();
        sharp::temper(&mut held, names, &alone, &left);
        let head = match got {
            Some(Ok(r)) => {
                for (warning, say) in r.told() {
                    notes.push(if warning { format!("Warning: {say}.") } else { format!("{say}.") });
                }
                if self.limits.is_empty() {
                    told.extend(readings(r, &self.scale));
                }
                format!("An edge {}, {} rows{}.", r.lean(), r.rows, if names.len() > 1 { format!(", in {} pictures", names.len()) } else { String::new() })
            }
            Some(Err(why)) => {
                if self.limits.is_empty() {
                    held.push(regions::open("edge", why.clone()));
                }
                "No MTF.".to_string()
            }
            None => "No MTF.".to_string(),
        };
        Measured { head, pictures, regions, told, held, notes, short: false }
    }

    pub fn channel_of(&self, p: &Picture) -> usize {
        p.channel(self.channel).unwrap_or(0)
    }
}

/// Where the answer is written, by the ending of each name after `--to`.
pub struct Files {
    pub page: Option<String>,
    pub book: Option<String>,
    pub list: Option<String>,
}

/// Takes every `--to` out of the words.
fn files(args: &[String]) -> Result<(Files, Vec<String>), String> {
    let (mut to, mut words) = (Files { page: None, book: None, list: None }, vec![]);
    let mut rest = args.iter();
    while let Some(a) = rest.next() {
        if a != "--to" {
            words.push(a.clone());
            continue;
        }
        let name = rest.next().map_or("", |n| n.as_str());
        let low = name.to_lowercase();
        let slot = [(".html", &mut to.page), (".xlsx", &mut to.book), (".csv", &mut to.list)].into_iter().find(|(end, _)| low.ends_with(end) && low.len() > end.len());
        match slot {
            Some((_, place)) if place.is_none() => *place = Some(name.to_string()),
            _ => return Err("--to takes a new file name ending in .html, .xlsx or, with find squares, .csv, each of them once".into()),
        }
    }
    Ok((to, words))
}

/// How many of the first words are names of pictures. The first word always is one, or a folder.
fn leading(words: &[String]) -> usize {
    let one = |w: &str| named(w) && (!w.contains([' ', ',']) || std::path::Path::new(w).is_file());
    words.iter().filter(|w| !w.starts_with("--")).take_while(|w| one(w.trim_end_matches(','))).count().max(1)
}

/// Reads each picture of the unit and keeps the first one, which is shown on the page. The second answer has the SHA-256 of each.
fn views(paths: &[String], names: &[String], job: &Job) -> Result<(Picture, Vec<(String, String)>, Vec<View>), String> {
    let (mut first, mut sources, mut views): (Option<Picture>, Vec<(String, String)>, Vec<View>) = (None, vec![], vec![]);
    let mut pixels: Vec<u64> = vec![];
    for (path, name) in paths.iter().zip(names) {
        let p = picture(path)?;
        if paths.len() > 1 {
            // Noise makes the pixels of two pictures differ. The same ones are one picture, copied or saved again, and would say that nothing scatters.
            let sum = p.pixels();
            if let Some(i) = pixels.iter().position(|o| *o == sum) {
                return Err(format!("{name} has the same pixels as {}, so it is the same picture twice. Take a new one", names[i]));
            }
            pixels.push(sum);
        }
        if let Some(f) = first.as_ref().filter(|f| (f.w, f.h) != (p.w, p.h)) {
            return Err(format!("{name} has {} x {} pixels and {} has {} x {}. The pictures of one unit are of the same size and from the same place", p.w, p.h, names[0], f.w, f.h));
        }
        views.push(job.view(&p).map_err(|e| if paths.len() > 1 { format!("{name}: {e}") } else { e })?);
        sources.push((path.clone(), p.sum.clone()));
        if first.is_none() {
            first = Some(p);
        }
    }
    Ok((first.ok_or("no picture was read")?, sources, views))
}

fn work(args: &[String]) -> Result<Outcome, String> {
    let (to, words) = files(args)?;
    let cli = parse("edge", &words, leading(&words))?;
    if cli.files.len() == 1 && std::path::Path::new(&cli.files[0]).is_dir() {
        return lot::work(&cli, &to);
    }
    if cli.files.len() > MOST_PICTURES {
        return Err(format!("{} pictures of one unit are more than {MOST_PICTURES}. For one picture from each of many units, give their folder", cli.files.len()));
    }
    let job = Job::read(&cli.lines)?;
    if to.list.is_some() && !job.finds() {
        return Err("--to found.csv writes the regions that were found, so it goes with: find 15 squares".into());
    }
    let short: Vec<String> = cli.files.iter().map(|f| base(f)).collect();
    // Two pictures of one name lie in two folders, and then the folder tells them apart.
    let names = if short.iter().enumerate().any(|(i, n)| short[..i].contains(n)) { cli.files.clone() } else { short };
    let (p, mut sources, seen) = views(&cli.files, &names, &job)?;
    let mut m = job.judge(&names, seen)?;
    if let Some(u) = &job.unit {
        m.head = format!("Unit {u}. {}", m.head);
    }
    let mut written = vec![];
    if to.page.is_some() || to.book.is_some() {
        sources.extend(job.list_sum());
        let page = edgepage::Page { names: &names, pictures: &m.pictures, sources, unit: job.unit.as_deref(), picture: &p, channel: job.channel_of(&p), listed: job.many(), borders: job.borders, regions: &m.regions, told: &m.told, held: &m.held, limits: job.count(), scale: job.scale, settings: job.settings(), notes: &m.notes };
        if let Some(to) = &to.page {
            write_new(to, &edgepage::page(&page)?)?;
            written.push(to.clone());
        }
        if let Some(to) = &to.book {
            write_bytes(to, &quarter_report::book::book(&edgepage::report(&page))?)?;
            written.push(to.clone());
        }
    }
    if let Some(to) = &to.list {
        if m.regions.is_empty() {
            return Err(format!("no square was found, so {to} was not written"));
        }
        write_new(to, &regions::as_list(&m.regions))?;
        written.push(to.clone());
        if m.short {
            m.notes.push(format!("Warning: {to} has the sides of the squares that were found. One that is missing is not in it, so add its sides before you use the file for a limit on a mean."));
        }
    }
    m.notes.extend(written.iter().map(|to| format!("Written to {to}.")));
    let items: Vec<Item> = m.told.into_iter().chain(m.held.iter().map(|h| h.item())).collect();
    Ok(finish(&m.head, &m.notes, &items, cli.json))
}

/// What is printed of one edge when no limit is given.
fn readings(r: &Reading, scale: &Scale) -> Vec<Item> {
    let mut items = vec![];
    for f in [0.05, 0.1, 0.15, 0.2, 0.25, 0.3, 0.35, 0.4, 0.45, 0.5] {
        let at = scale.pixel.map_or(String::new(), |p| format!(" ({} lp/mm)", d2(f / p)));
        items.push(Item::tagged("MTF", &format!("{} cy/px{at}", fmt(f)), V::Pass, format!("{} with a doubt of {}", d3(r.mtf(f)), d3(r.doubt(f)))));
    }
    for m in sharp::shown() {
        let f = sharp::find(r, &m);
        items.push(Item::tagged(&m.name(), "of the edge", V::Pass, format!("{}{}", sharp::words(&f, 1., "cy/px"), f.v.map_or(String::new(), |v| scale.also(v)))));
    }
    items
}
