//! `wave check SPEC.csv MEASURED.csv`: does the measured optics result meet the written spec?
//!
//! Plain text CSV in. Per requirement: PASS, FAIL with its margin, or Not checked with the reason. Nothing is traced or
//! simulated, nothing is interpolated: a requirement is judged only against a number that was measured at exactly its
//! frequency and field point, in a unit that can be compared without a guess.

use quarter_report::{Answer, Report, Source, Verdict};
use serde_json::{json, Value};

/// The most that is read of a file, a log or a table: more would fill the memory. A larger one is refused with both sizes.
pub const LARGEST_FILE: u64 = 1 << 30;

mod align;
mod antenna;
mod antgain;
mod bright;
mod cmd;
mod calibrate;
mod coating;
mod compare;
mod conventions;
mod dispersion;
mod display;
mod emissions;
mod eyebox;
mod exposure;
mod extinction;
mod grating;
mod housing;
mod lens;
mod measure;
mod meter;
mod light;
mod linewidth;
mod layer;
mod layout;
mod link;
mod lot;
mod nyquist;
pub mod opened;
pub mod laser;
pub mod m2;
pub mod optics;
mod own;
mod patcmp;
mod photo;
mod pick;
mod fill;
mod vergence;
mod warp;
mod pupil;
mod rays;
mod zaber;
mod zdesign;
mod tilt;
mod zmx;
pub use zmx::editor;
mod zwave;
mod prescription;
mod swap;
mod ghosts;
mod tolerate;
mod design;
mod iso;
mod edge;
mod edgepage;
mod sharp;
mod freeform;
mod figure;
mod colour;
mod colour_data;
mod shack;
mod shift;
mod stress;
mod materials;
mod names;
mod multilayer;
mod doe;
mod phase;
mod picture;
mod chart;
mod cost;
mod library;
mod help;
mod history;
mod pack;
mod configs;
mod reconcile;
mod regions;
mod sag;
mod pattern;
mod polar;
mod radius;
mod snr;
mod spectro;
mod spread;
mod stack;
mod stray;
mod swim;
mod sensitivity;
pub mod sums;
mod tab;
mod tolerances;
mod touch;
mod trace;
mod veil;
mod waves;
mod zernike;

pub use layout::{is_layout, start as start_layout};

pub const HELP: &str = "\
wave: does the measured MTF, distortion, lateral color, brightness, eyebox and tolerance result meet the spec?

usage:
  wave check SPEC.csv MEASURED.csv [--sign signoff.txt] [--json] [--to report.html] [--to report.xlsx]
  wave check SPEC.csv TABLE.txt --layout LAYOUT.txt   a table with one column for each field, described once in a small file
  wave calc beam, wavelength 1064 nm, waist 0.5 mm [, rayleigh range >= 500 mm]
  wave calc DESIGN.csv [--json] [--to report.html|.xlsx]   (see: wave calc --help)
  wave sensor snr, signal 5000 e, read noise 3 e, dark 20 e, background 0 e, pixels 1 [, snr >= 36 dB]
  wave sensor match, pixel 3.45 um, wavelength 550 nm, f number 2.8   (see: wave sensor --help)
  wave sum laser, cw, power 5 W, ...   how far a beam stays above an exposure limit that you state
  wave sum m2 WIDTHS.csv, wavelength 1064 nm [, m2 <= 1.5]            (see: wave sum --help)
  wave sum light, 5 mW, wavelength 532 nm, cone 30 deg       watt, lumen, candela, lux and nit into each other
  wave sum exposure, signal 40000 e/s, ...                   longest and shortest exposure of a pixel
  wave sum polarisation, light linear 0 deg, polariser 45 deg, retarder 90 deg at 20 deg   a chain of polarising parts
  wave sum retarder, quarter, wavelength 633 nm, birefringence 0.00902, ...   thickness and tolerance of a waveplate
  wave sum radius, spherometer, convex, ring radius 20 mm, sag 0.5 mm, ...    radius of curvature that was measured
  wave sum housing, glass diameter 50 mm, gap 0.05 mm, ...   the gap around a glass in metal, cold and warm
  wave antenna FILE.s1p, return loss >= 10 dB, band 2.4 .. 2.5 GHz   (see: wave antenna --help)
  wave pattern PATTERN.csv, gain >= 8 dBi, beamwidth <= 70 deg, side lobe level <= -13 dB, front to back >= 15 dB
  wave compare SPEC.csv OLD.csv NEW.csv           two builds or revisions of the same results, side by side
  wave conventions A.csv B.csv ...                units, field points and wavelengths the same way in every file
  wave spread PARTS.csv, eyebox width >= 10 mm    the worst unit, the spread and the trend over many units
  wave zernike POINTS.csv, order 4, noll, z4 <= 0.6 nm   (see: wave zernike --help)
  wave link length 10 km, loss per km 0.25 dB/km, connectors 2, ...   a fibre link budget (see: wave link --help)
  wave emissions SCAN.csv LIMITS.csv, detector quasi-peak, distance 3 m   a scan against a limit mask you bring (see: wave emissions --help)
  wave coating CURVE.csv, reflectance max <= 1 %, band 450 .. 650 nm, angle 0 deg, pol s   a coating curve against a spec (see: wave coating --help)
  wave nyquist pixel 5 um, wavelength 500 nm, f number 4, mtf >= 0.3, curve LENS.csv   lens against pixel pitch (see: wave nyquist --help)
  wave dispersion chromatic dispersion 17 ps/(nm km), source width 0.1 nm, signal bandwidth 0.026 nm, modal none, length 10 km, ...   dispersion limit of a fibre link (see: wave dispersion --help)
  wave layer medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm, band 450 .. 650 nm, step 50 nm, reflectance <= 2 %   one thin layer (see: wave layer --help)
  wave extinction parallel 5.2 mW, crossed 0.0021 mW, dark 0.001 mW, noise 0.0004 mW, extinction ratio >= 30 dB   polariser (see: wave extinction --help)
  wave linewidth SPECTRUM.csv, background none, fwhm <= 0.5 nm, resolving power >= 10000   width of a line (see: wave linewidth --help)
  wave grating reflection, period 1000 nm, wavelength 500 nm, incidence 30 deg, order 2   orders, angles, Littrow (see: wave grating --help)
  wave exclusion CURVE.csv, source sun, exclusion angle <= 30 deg, rejection >= 70 dB, out to 90 deg   (see: wave exclusion --help)
  wave glare CURVE.csv, pst <= 1e-6, at 30 deg      a measured PST curve against a limit (see: wave glare --help)
  wave swim TABLE.csv, image distance 1.5 m, swim <= 3 arcmin   pupil swim from distortion at several pupil positions (see: wave swim --help)
  wave eyebox EYE.csv, reference peak, level 50 %, width >= 10 mm   eyebox from brightness at eye positions (see: wave eyebox --help)
  wave calibrate LINES.csv, order 2, max residual <= 0.05 nm   wavelength calibration from known lines (see: wave calibrate --help)
  wave spectrometer reflection, lines 600 per mm, incidence 10 deg, order 1, ...   spectrometer layout (see: wave spectrometer --help)
  wave sensitivity medium index 1, layer index 1.38, substrate index 1.52, ...   a layer under thickness errors (see: wave sensitivity --help)
  wave photometry LAMP.ies, beam angle >= 20 deg, peak >= 1000 cd, flux >= 800 lm   an IES or EULUMDAT file (see: wave photometry --help)
  wave snr spectral radiance 1e-3 W/(m2 sr nm), slit width 25 um, f number 4, ...   signal to noise of a spectrometer (see: wave snr --help)
  wave measure focal length 50.04 mm, uncertainty 0.03 mm, nominal 50 mm, tolerance 0.1 mm   a measured value with its uncertainty (see: wave measure --help)
  wave glasses CATALOGUE.csv, nd >= 1.5, vd >= 60, cost <= 3   pick glasses from your table (see: wave glasses --help)
  wave sensors SENSORS.csv, pixel <= 3.45 um, qe >= 60 %       pick an image sensor from your table (see: wave sensors --help)
  wave fill MEASURED.csv, mtf, frequency 30 lp/mm, field 0.35  a value between two measured points, marked as filled
  wave vergence content 0.5 m .. inf, conflict <= 0.5 D       conflict and the place of the focal plane (see: wave vergence --help)
  wave pupil exit pupil 10 mm, eye pupil 4 mm, ...            exit pupil against the eye, eye relief (see: wave pupil --help)
  wave reconcile DRAWING.csv DESIGN.csv                        radii, thickness and glass of a drawing against the design
  wave tolerances DESIGN.csv, radius 0.2 %, thickness 0.05 mm, tilt 2 arcmin, ...   the tolerance list of a lens (see: wave tolerances --help)
  wave warp DISTORTION.csv, field is height, field by panel, panel 2064 x 2208 px, ...   a distortion correction map, checked (see: wave warp --help)
  wave zmx LENS.zmx, focus as drawn --to picture.svg   open a Zemax sequential lens file: layout, spots, ray fans, first order, tolerances
  wave rays LENS.csv INDEX.csv, wavelength 587.6 nm, beam 10 mm, field 0 deg, focus best, spot rms <= 20 um   trace rays, read the spot
  wave prescription LENS.csv, set 2 radius -48 mm --to new.csv   enter, check and change radius, thickness, glass and aperture
  wave glass-swap LENS.csv INDEX.csv, replace N-BK7 with N-K5, ...   a different glass in a lens, and the change of focus and spot
  wave ghosts LENS.csv INDEX.csv, reflectance 0.5 %, ..., ghost size >= 200 um   ghost images of each pair of surfaces
  wave tolerate sensitivity | yield | compensators | inverse LENS.csv INDEX.csv LIST.csv, ...   what the tolerances of a lens do to its spot
  wave merit LENS.csv INDEX.csv, ..., target focal length 50 mm within 0.1 mm, target spot rms 0 um within 10 um   how far a lens is from its targets
  wave optimize LENS.csv INDEX.csv, ..., target ..., vary radius 1 30 .. 90 mm, keep edge 1 >= 1 mm --to new.csv   change a lens towards its targets
  wave iso DRAWING.txt INSPECTION.csv      the ISO 10110 indications of a drawing against the inspection (see: wave iso --help)
  wave edge PICTURE.png, area 40 40 60 60, linear, pixel 3.45 um, mtf 72 lp/mm >= 0.3   the MTF from a picture of a slanted edge
  wave edge PICTURE.png, regions REGIONS.csv, linear, picture height 2592 px, corner mean mtf50 >= 1000 LW/PH, weighted mean mtf50 >= 1300 LW/PH, unit 0042 --to report.html   the sharpness of a camera from centre to corner (see: wave edge --help)
  wave edge PICTURE.png, find 15 squares, linear, corner mean mtf50 >= 0.2 cy/px --to report.html   the same, with the edges of a chart found by Wave
  wave edge 1.png 2.png 3.png, regions REGIONS.csv, linear, corner mean mtf50 >= 0.2 cy/px --to report.html   the same from several pictures of one camera, with how much they differ in the doubt
  wave edge FOLDER, units 24, find 15 squares, linear, corner mean mtf50 >= 0.2 cy/px --to report.xlsx   many cameras or lenses against the same limits, worst first
  wave freeform SURFACE.csv [MEASURED.csv], ...   a freeform surface from its terms, and a measured map against it (see: wave freeform --help)
  wave figure MAP.csv, wavelength 632.8 nm, out to 10 mm, irregularity <= 0.5 fringes at 546.07 nm   surface figure from interferometer fringes
  wave figure MAP.csv, transmitted, wavelength 632.8 nm, out to 10 mm, rms <= 0.07 waves   the wavefront behind a lens or a window
  wave colour SPECTRUM.csv, ra >= 80, cct 3800 .. 4200 K   chromaticity, colour temperature and colour rendering index (see: wave colour --help)
  wave shack SPOTS.csv, focal length 5 mm, pitch 0.5 mm, pupil radius 2.5 mm, order 4, remove tilt, rms <= 50 nm   the wavefront of a Shack-Hartmann sensor
  wave stress MAP.csv, stress optic 2.77 1/TPa, wavelength 632.8 nm, thickness 10 mm, out to 20 mm, retardance <= 20 nm   birefringence of a stressed glass
  wave materials TABLE.csv, material TiO2, at 550 nm, n >= 2.3   index tables of coating materials, with source and licence (see: wave materials --help)
  wave multilayer new MATERIALS.csv, layers 4 of MgF2 TiO2, ..., target reflectance 450 .. 650 nm 0 % within 0.5 %, vary 5 .. 200 nm   design or check a coating of many layers
  wave doe focal length 100 mm, diameter 10 mm, wavelength 550 nm, index 1.5, levels 8, efficiency >= 90 %   a diffractive lens, grating, axicon, beam shaper or any profile: phase, zones, efficiency
  wave cost LIST.csv PRICES.csv, budget <= 500 EUR   what the tolerances of a lens cost, and what a looser one saves (see: wave cost --help)
  wave quote LENS.csv STEPS.csv, pieces 100 --to quote.csv   the steps to make a lens (grind, polish, test, coat) with your prices
  wave start LIBRARY.csv, focal length 50 mm, f number 4, field 10 deg, wavelength 587.6 nm   a starting design from your library of patent and catalogue lenses
  wave history add DESIGN.log LENS.csv, revision B, by Ana Ruiz, why thinner front   the revisions of a design: also show, diff, get and check
  wave pack PLAN.txt --to report.html   a design report, a design review pack or a handover to production from the answers of these commands
  wave configs LENS.csv INDEX.csv STATES.txt, wavelength 587.6 nm, focus paraxial, vary each thickness 2 50 .. 80 mm, merit <= 1   one lens in several states: zoom, focus, temperature
  wave sag DESIGN.csv MEASURED.csv, remove piston tilt, pv <= 2 um   a measured surface against its design sag
  wave align PLAN.csv, rows 5, rss <= 22 um, worst case <= 40 um   an alignment plan, tilt and decentre by rss and worst case (see: wave align --help)
  wave trace SPEC.csv RESULTS.csv, spec lines 12, results 15   each spec line to a result and a test, and what is old (see: wave trace --help)
  wave --help
  wave --version

SPEC.csv, one requirement on each line (# starts a comment):
  mtf, 30 lp/mm, field 0.7, >= 0.35
  mtf, 30 lp/mm, field 0.7, >= 0.30, sagittal  (optional 5th cell: tangential, T, meridional, sagittal, S)
  distortion, field 1.0, <= 2 %             (the size counts: -2.5 % fails, the sign is shown)
  distortion, field 1.0, -2 .. 1 %          (a signed range, when the sign matters)
  distortion, whole field, <= 2 %           (the largest over the field, 0 to 1 or 0 to 100 %; every measured point must hold; the worst
                                             decides and is named; the end and a point between must be measured, but the axis counts as 0)
  distortion, fields 0 .. 30 deg, <= 2 %    (the same over a range; needed for fields in deg or mm, whose end no file states)
  lateral color, field 1.0, <= 5 um         (colour fringe at a field point; its size counts; a length in um or mm)
  lateral color, whole field, <= 5 um       (the same; or fields 0 .. 1.0. Here the axis must be measured too)
  relative illumination, field 1.0, >= 25 %          (the corner against the centre)
  relative illumination, fields 0 .. 1.0, >= 20 %    (every measured point in the range; the lowest decides)
  luminance, field 0, >= 100 cd/m2          (brightness at one field point; also nits, cd/m^2, cd/m²)
  luminance, point P3, >= 100 cd/m2         (a point named by a label; field P3 says the same)
  luminance, whole field, >= 100 cd/m2      (every measured point must hold; the worst decides and is named)
  illuminance, whole field, >= 300 lux      (lux or lx; also <= and a range such as 100 .. 300 cd/m2)
  luminance uniformity, min/max, >= 80 %    (lowest point divided by highest point, over every measured point)
  luminance uniformity, min/max, >= 80 %, 9 points   (the spec asks for 9 points: fewer is Not checked)
  eyebox width, >= 10 mm
  eyebox height, >= 8 mm
  eye relief, >= 12 mm
  tolerance element 2 decenter, <= 50 um    (any other measured limit: length, angle or %; with <= the size
                                             counts, the sign is a direction; a range such as -20 .. 50 um is signed)
  field of view, horizontal, >= 95 deg      (the full angle; horizontal, vertical or diagonal)
  half field of view, vertical, >= 40 deg   (a half angle is another number and is never doubled)
  pixels per degree, field 0, >= 20 ppd     (or: whole field, >= 15 ppd, 9 points)
  white point, 1931 xy, 0.3127 0.3290, point P5, <= 0.005     (how far from that white, in that space)
  white point, 1976 u'v', 0.1978 0.4683, whole field, <= 0.010, 9 points
  colour uniformity, 1976 u'v', largest pair, <= 0.010, 9 points    (or: from point P5)
  colour temperature, McCamy, point P5, 6000 .. 6500 K        (or Hernandez-Andres)
  wavefront error, rms, field 0, <= 0.07 waves at 550 nm      (or in nm; or: peak to valley)
  strehl ratio, field 0, >= 0.8                               (as measured)
  strehl ratio, Marechal at 550 nm, field 0, >= 0.8           (from the rms wavefront error)
  focal length, 22 mm                       (no limit: lets lp/mm meet cycles/degree at field 0)
  contrast ratio, field 0, >= 100           (rows: contrast ratio, or white luminance and black luminance)
  ghost level, field 0, <= 0.5 %            (rows: ghost level, or ghost luminance and image luminance)
  stray light, whole field, <= 1 %, 9 points
  chief ray angle mismatch, whole field, <= 5 deg, 5 points   (rows: lens chief ray angle and sensor chief ray angle)
  pixel crosstalk, field 1.0, <= 8 %
  diattenuation, each surface, <= 2 %, 6 surfaces     (or surface S3, or system; the field column names it)
  retardance, surface S2, 550 nm, 89 .. 91 deg        (deg, waves or nm; the wavelength is optional)
  seidel spherical, each surface, <= 0.002 mm, 6 surfaces   (also coma, astigmatism, field curvature, distortion;
                                                       surface S3 or sum; no unit, waves, mm, um or nm)
  waveguide efficiency, field 0, >= 200 nit/lm        (rows: waveguide efficiency, or luminance and one input flux in lm)
  f number, <= 2.8                          (limits on the design, one number each: also focal length, 21 .. 23 mm,
                                             total track, outer diameter, mass in g or kg,
                                             shortest wavelength, <= 450 nm and longest wavelength, >= 650 nm)
  spot rms radius, field 0.7, 550 nm, centroid, 9 rays, <= 5 um     (or chief ray; the Airy radius is only shown)
  encircled energy, radius 10 um, field 0, 550 nm, >= 80 %          (a radius between two measured ones is bounded, not guessed)
  chromatic aberration, lateral, field 1.0, 486.1 nm to 656.3 nm, <= 5 um
  chromatic aberration, longitudinal, 486.1 nm to 656.3 nm, <= 0.1 mm
  field curvature, fields 0 .. 1, <= 0.05 mm        (sagittal and tangential, each held)
  astigmatism, fields 0 .. 1, <= 0.08 mm            (tangential minus sagittal)
  best focus, 30 lp/mm, field 0.7, -0.05 .. 0.05 mm
  depth of focus, 30 lp/mm, field 0.7, mtf >= 0.3, >= 0.2 mm
  focus shift, wavelength, reference 550 nm, 450 nm .. 650 nm, <= 0.02 mm   (or temperature, reference 20 C, -20 C .. 60 C)
  binocular alignment, vertical, <= 0.1 deg         (or rotation; right eye minus left eye, with its sign)
  luminous intensity, field 0, >= 100 cd            (also mcd)
  luminous flux, >= 500 lm                          (the whole source: no point)

MEASURED.csv has a header line with the columns quantity, frequency, field, value, unit
(frequency and field may be empty; a field may carry its unit: 15 deg). An optional column
orientation (tangential, T, meridional, sagittal, S) tells the two MTF curves apart; a spec
line without an orientation must pass on both, and the report names the one that decided. When
only one of the two was measured, a pass is Not checked:
  quantity,frequency,field,value,unit
  mtf,30 lp/mm,0.7,0.41,
  distortion,,1.0,-1.2,%
  eyebox width,,,11.5,mm

Brightness: luminance is cd/m2 (also nits, cd/m^2, cd/m²), illuminance is lux (lx). They are
different quantities and are never converted into each other. fL (1 fL = 3.4262591 cd/m2) and fc
(1 fc = 10.7639104 lx) are read with those exact factors. A reading must be above 0 and have its unit.
The field column names a point: a number as before (0.7, 15 deg) or a label that starts with a letter
(P1 ... P9, C, TL). A label is never matched with a number, and a point may be measured only once.
Over the whole field every row of the quantity is a point and needs a name. Uniformity is lowest over
highest in percent (min/max); the spec must say min/max, other definitions such as (max - min) / max
are refused. With 9 points the file must hold at least 9 distinct points, and at least 2 in any case.
Over more points than asked, a uniformity that holds passes and one that fails is Not checked.
  luminance,,P1,120,cd/m2
  luminance,,P2,95,cd/m2

Display and wavefront rows:
  field of view horizontal,,,96,deg
  pixels per degree,,0,21,ppd
  chromaticity x,,P5,0.3140,        two rows for a point: x and y, or u' and v'; no unit
  chromaticity y,,P5,0.3310,
  wavefront error rms,,0,0.05,waves at 550 nm       (or nm; bare waves are Not checked)
  wavefront error peak to valley,,0,137,nm
  strehl ratio,,0,0.86,
Colour: 1931 xy and 1976 u'v' are converted into each other exactly. The limit is a distance in the
space that the spec names. A colour temperature is calculated from x and y by the formula that the
spec names, inside its range (McCamy 2856 to 6504 K, Hernandez-Andres 3000 to 15000 K).
Lens rows (the extra columns wavelength, radius, ray, defocus, temperature, eye and part are read when they are there):
  spot x,,0.7,3,um,,550 nm,,1          spot y ... ; chief ray x / y ; f number (no unit)
  encircled energy,,0,80,%,,550 nm,10 um
  chief ray height,,1.0,12.345,mm,,486.1 nm     focus position,,,20.10,mm,,486.1 nm,,,,20 C
  field curvature,,0.5,-0.02,mm,S              (S and T rows, one each per field)
  through focus mtf,30 lp/mm,0.7,0.52,,,0 mm   (the defocus column)
  vertical alignment,,,0.14,deg,,,,,,,right    (eye column: left or right, or L or R)
  luminous intensity,,0,120,cd      luminous flux,,,520,lm
A file with a part column is judged part by part, each from its own rows, and every part must hold.
The other requirements (mtf, distortion, luminance, eyebox width, ...) are judged eye by eye when their rows name an eye, and
both eyes must hold; one eye alone is Not checked. A row with a defocus that is not 0 is left out when the same point has a row in
focus (0 mm or an empty cell), and without one the line is Not checked. A wavelength, temperature,
radius or ray in the row is named beside the result, because the spec line does not ask for it.

Marechal: (1 - (2 pi rms)^2 / 2)^2 with rms in waves, used only where it gives more than 0.6.

Sign-off: --sign signoff.txt puts names and dates on the report, as people typed them:
  Statement: Measured on bench 3 with the lens at 23 C.
  Prepared by: Ana Ruiz | 2026-12-17
  Checked by: Ben Lee | 2026-12-18
  Approved by:
A name that is not there stays a line to sign by hand. It changes no result.

Spatial frequency: lp/mm and cycles/mm are the same thing; cycles/degree is its own unit. The two
meet only at field 0 and with a focal length line in the spec. MTF is a number from 0 to 1 (or % with the unit %). Distortion
needs its unit (% or fraction).

A requirement is judged only at a measured point: same frequency, same field, no
interpolation and no extrapolation. A missing point, a missing or mismatched unit, or a
value outside the measured range is Not checked, with the reason.

A quantity in MEASURED.csv that Wave does not know, and a tolerance that the spec does not have, is listed after the results
as not used. When its name has one or two wrong letters (luminence), the lines for which that row could count are Not checked.
Relative illuminance is read as relative illumination. Corner shading and lens shading are not: they may be what is missing
from it to 100 %, so the lines for which such a row could count are Not checked.

LAYOUT.txt says what the columns of a table are, one thing on each line (# starts a comment). The table has one
row for each frequency or for each part. Every column is named by the exact text of its heading:
  separator = tab                           (or semicolon, or comma)
  decimal = point                           (or comma; point when the line is left out)
  heading starts with = Frequency           (the lines above that line are not read, and the report says how many)
  frequency column = Frequency, unit lp/mm  (the unit is never assumed)
  column \"T 0.7\" = mtf, field 0.7, tangential
  column \"Dist\" = distortion, field 1.0, unit %, once
  part column = Serial                      (may be left out)
  not used = Remark, Operator               (or: column \"Remark\" = not used)
After the quantity come field 0.7 or point P3, the orientation, the unit, and if needed wavelength 550 nm, temperature, radius,
ray, eye or defocus. A column that is not in the layout, one that the table lacks, a heading that is there twice, a second
line of headings, a row with a different number of cells and a quantity that Wave does not know stop the run. A tolerance has
a free name, and one that the spec does not have is listed after the results. A cell that is
empty or has -, n/a, NaN or OVLD in it is Not checked, never 0. The word once says that a value that does not depend on the
frequency, such as a distortion, is written in one row only: the empty cells of that column are then left out, when it has
one number, or one for each part, and each frequency is there once. The report lists what each column was read as.

SPEC.csv and MEASURED.csv: comma only, no decimal commas, no quotes. The files of check are UTF-8, or UTF-16 with its mark at
the start.

exit codes:
  0  every requirement passed
  2  wrong usage, a file that cannot be read, or a line that cannot be read (named by its number)
  3  a requirement failed
  5  nothing failed, but something was not checked
";

#[derive(Debug, Default)]
pub struct Outcome {
    pub stdout: String,
    pub stderr: String,
    pub code: u8,
}

fn fail(msg: &str) -> Outcome {
    Outcome { stdout: String::new(), stderr: format!("wave: {msg}\n"), code: 2 }
}

// ---------------------------------------------------------------- units

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dim {
    Length,
    Angle,
    /// Per millimetre: lp/mm and cycles/mm.
    FreqMm,
    /// Per degree.
    FreqDeg,
    Percent,
    /// Candela per square metre; base: cd/m2.
    Luminance,
    /// Lux; base: lx.
    Illuminance,
    /// Pixels per degree.
    PixDeg,
    /// Candela.
    Intensity,
    /// Lumen.
    Flux,
}

/// A unit as it is typed: its kind and the factor to the base unit (mm, degree, lp/mm, cycles/degree, percent).
pub fn unit(u: &str) -> Option<(Dim, f64)> {
    let u = u.trim().to_lowercase();
    Some(match u.as_str() {
        "mm" => (Dim::Length, 1.),
        "cm" => (Dim::Length, 10.),
        "m" => (Dim::Length, 1000.),
        "um" | "µm" | "μm" => (Dim::Length, 0.001),
        "deg" | "degree" | "degrees" | "°" => (Dim::Angle, 1.),
        "arcmin" => (Dim::Angle, 1. / 60.),
        "arcsec" => (Dim::Angle, 1. / 3600.),
        "rad" => (Dim::Angle, 180. / std::f64::consts::PI),
        "mrad" => (Dim::Angle, 0.18 / std::f64::consts::PI),
        "lp/mm" | "cycles/mm" | "cy/mm" | "c/mm" => (Dim::FreqMm, 1.),
        "cycles/degree" | "cycles/deg" | "cy/deg" | "cpd" | "lp/deg" => (Dim::FreqDeg, 1.),
        "%" | "percent" => (Dim::Percent, 1.),
        "fraction" | "ratio" => (Dim::Percent, 100.),
        // Brightness. A luminance and an illuminance are different quantities and are never converted into each other.
        "cd/m2" | "cd/m^2" | "cd/m²" | "nit" | "nits" => (Dim::Luminance, 1.),
        "fl" | "foot-lambert" | "foot-lamberts" => (Dim::Luminance, 3.4262591),
        "lx" | "lux" => (Dim::Illuminance, 1.),
        "fc" | "foot-candle" | "foot-candles" => (Dim::Illuminance, 10.7639104),
        "ppd" | "pixels/degree" | "pixels/deg" | "px/deg" => (Dim::PixDeg, 1.),
        "cd" | "candela" => (Dim::Intensity, 1.),
        "mcd" => (Dim::Intensity, 0.001),
        "lm" | "lumen" | "lumens" => (Dim::Flux, 1.),
        _ => return None,
    })
}

/// Every unit that `unit` knows, for telling a unit that stands whole from one that the file may have cut.
const UNIT_NAMES: [&str; 46] = ["cd", "candela", "mcd", "lm", "lumen", "lumens", "ppd", "pixels/degree", "pixels/deg", "px/deg", "nm", "mm", "cm", "m", "um", "µm", "μm", "deg", "degree", "degrees", "°", "arcmin", "arcsec", "rad", "mrad", "lp/mm", "cycles/mm", "cy/mm", "c/mm", "cycles/degree", "cycles/deg", "cy/deg", "cpd", "cd/m2", "cd/m^2", "cd/m²", "nit", "nits", "fl", "foot-lambert", "foot-lamberts", "lx", "lux", "fc", "foot-candle", "foot-candles"];

/// True when `u` is the beginning of a longer unit: "m" of "mm", "lp" of "lp/mm". At the end of a file with no line end after
/// it, that is a unit that may be cut (9.5 mm written, 9.5 m kept).
fn may_be_cut_unit(u: &str) -> bool {
    let u = u.trim().to_lowercase();
    !u.is_empty() && (UNIT_NAMES.iter().chain(["lp/deg", "percent", "fraction", "ratio"].iter()).any(|n| n.len() > u.len() && n.starts_with(u.as_str())))
}

fn base_name(d: Dim) -> &'static str {
    match d {
        Dim::Length => "mm",
        Dim::Angle => "°",
        Dim::FreqMm => "lp/mm",
        Dim::FreqDeg => "cycles/degree",
        Dim::Percent => "%",
        Dim::Luminance => "cd/m²",
        Dim::Illuminance => "lx",
        Dim::PixDeg => "ppd",
        Dim::Intensity => "cd",
        Dim::Flux => "lm",
    }
}

// ---------------------------------------------------------------- numbers

/// "30 lp/mm", "30lp/mm", "0.7", "-1.2": the number and what stands after it.
fn number_and_unit(s: &str) -> Option<(f64, String)> {
    let s = s.trim();
    let end = s.char_indices().find(|(i, c)| !(c.is_ascii_digit() || matches!(c, '.' | '+' | '-') || (matches!(c, 'e' | 'E') && s[i + 1..].starts_with(|n: char| n.is_ascii_digit() || n == '-' || n == '+') && *i > 0))).map_or(s.len(), |x| x.0);
    let v: f64 = s[..end].parse().ok().filter(|v: &f64| v.is_finite())?;
    Some((v, s[end..].trim().to_string()))
}

/// A number with an optional unit, as a point of a spec or of a measurement.
#[derive(Clone, Debug, PartialEq)]
struct Val {
    v: f64,
    raw: String,
    /// None when the unit is missing or not known.
    dim: Option<(Dim, f64)>,
}

impl Val {
    fn parse(s: &str) -> Option<Val> {
        let (v, raw) = number_and_unit(s)?;
        let dim = unit(&raw);
        Some(Val { v, raw, dim })
    }
    fn base(&self) -> f64 {
        self.v * self.dim.map_or(1., |d| d.1)
    }
    fn kind(&self) -> Option<Dim> {
        self.dim.map(|d| d.0)
    }
    /// False for a unit that is not known ("0.5 foo"): that is no plain number, and is never matched with one.
    fn known(&self) -> bool {
        self.raw.is_empty() || self.dim.is_some()
    }
    /// 0 without a unit: the axis, in every unit.
    fn on_axis(&self) -> bool {
        self.raw.is_empty() && self.v == 0.
    }
    fn show(&self) -> String {
        format!("{}{}{}", fmt(self.v), if self.raw.is_empty() { "" } else { " " }, self.raw)
    }
}

fn fmt(v: f64) -> String {
    let t = format!("{v:.6}");
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1e-12)
}

/// `short`, a number as it is usually written, or as many digits of `v` as it takes to be on the side of each limit that `v` is on.
/// 0.116 beside a limit of 0.1 is never "0.1".
fn digits(v: f64, short: &str, least: Option<f64>, most: Option<f64>) -> String {
    let side = |x: f64, l: f64| if same(x, l) { 0 } else if x > l { 1 } else { -1 };
    let tells = |t: &str| t.parse::<f64>().is_ok_and(|x| least.iter().chain(&most).all(|l| side(x, *l) == side(v, *l)));
    if v == 0. || !v.is_finite() || tells(short) {
        return short.to_string();
    }
    let lead = v.abs().log10().floor() as i32;
    let written = |n: i32| {
        let places = (n - 1 - lead).clamp(0, 300) as usize;
        let t = format!("{v:.places$}");
        if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t }
    };
    (3..=16).map(written).find(|t| tells(t)).unwrap_or_else(|| format!("{v}"))
}

/// A number with its unit as the reports write it, with more digits when it would read as its limit or as beyond it.
fn beside(v: f64, least: Option<f64>, most: Option<f64>, unit: &str) -> String {
    let t = quarter_report::text(v, unit);
    let end = t.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-'))).unwrap_or(t.len());
    let (number, tail) = t.split_at(end);
    if number.is_empty() {
        return t;
    }
    // "1.00 kcd" is read in thousands, and so are its limits.
    let k = match tail.trim().strip_suffix(unit) {
        Some("G") => 1e9,
        Some("M") => 1e6,
        Some("k") => 1e3,
        Some("m") => 1e-3,
        Some("µ") => 1e-6,
        Some("n") => 1e-9,
        Some("p") => 1e-12,
        Some("f") => 1e-15,
        _ => 1.,
    };
    format!("{}{tail}", digits(v / k, number, least.map(|l| l / k), most.map(|m| m / k)))
}

/// The distance to the nearer limit as a part of that limit: below 0 it fails, and the smallest is the worst.
fn room(x: f64, least: Option<f64>, most: Option<f64>) -> f64 {
    let largest = least.iter().chain(&most).map(|l| l.abs()).fold(0., f64::max);
    // A limit of 0 has no scale of its own.
    let part = |d: f64, l: f64| if l != 0. { d / l.abs() } else if largest > 0. { d / largest } else { d };
    least.map_or(f64::INFINITY, |l| part(x - l, l)).min(most.map_or(f64::INFINITY, |m| part(m - x, m)))
}

/// What each part gave, the one that decides first: the headline and the page show the words up to the first comma. `judged` of the parts
/// have a result.
fn deciding_first(first: usize, parts: &[(String, String)], judged: usize, kind: &str) -> String {
    let told = |p: &(String, String)| if p.0.is_empty() { p.1.clone() } else { format!("{}: {}", p.0, p.1) };
    let mut all: Vec<String> = parts.iter().map(told).collect();
    if all.len() > 1 {
        let mut worst = all.remove(first);
        if !worst.contains(", ") {
            worst.push_str(&if judged > 1 { format!(", the least margin of {judged} {kind}") } else { format!(", the only one of {} {kind} with a result", parts.len()) });
        }
        all.insert(0, worst);
    }
    all.join("; ")
}

fn norm(s: &str) -> String {
    s.to_lowercase().replace(['_', '-'], " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The other spellings of lateral color that files carry.
fn lateral_alias(n: String) -> String {
    match n.as_str() {
        "lateral colour" | "lateral chromatic aberration" | "transverse chromatic aberration" => "lateral color".into(),
        _ => n,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Orient {
    Tangential,
    Sagittal,
}

impl Orient {
    fn name(self) -> &'static str {
        match self {
            Orient::Tangential => "tangential",
            Orient::Sagittal => "sagittal",
        }
    }
}

/// An orientation word: tangential / T / meridional, sagittal / S, or empty (none given).
fn orient_word(s: &str) -> Result<Option<Orient>, String> {
    match norm(s).as_str() {
        "" => Ok(None),
        "tangential" | "t" | "meridional" => Ok(Some(Orient::Tangential)),
        "sagittal" | "s" => Ok(Some(Orient::Sagittal)),
        _ => Err(format!("the orientation \"{}\" is not known: write tangential (T, meridional) or sagittal (S)", s.trim())),
    }
}

// ---------------------------------------------------------------- the spec

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Mtf,
    Distortion,
    /// Lateral colour (transverse chromatic aberration) at one field point: its size is limited.
    LatColor,
    /// Distortion or lateral colour over a range of fields, or over the whole field when there is no `span`: the worst measured point counts.
    OverField,
    /// Relative illumination at one field point.
    RelIllum,
    /// Relative illumination over a range of fields: the lowest measured point counts.
    RelIllumCurve,
    /// Eyebox width, eyebox height, eye relief, or "tolerance NAME".
    Named,
    /// Luminance or illuminance at a point, or over the whole field (every measured point holds; the worst decides).
    Bright,
    /// Uniformity of luminance or illuminance: lowest over highest of the measured points, in percent.
    Uniform,
    /// Pixels per degree, colour, wavefront error and Strehl ratio: judged in `own`.
    Own,
}

#[derive(Clone, Debug)]
struct Req {
    kind: Kind,
    /// The quantity as it is called in the files.
    name: String,
    freq: Option<Val>,
    field: Option<Val>,
    /// In the base unit of `dim` (for MTF: a fraction).
    least: Option<f64>,
    most: Option<f64>,
    /// Distortion and tolerance `<=` limit the size, not the signed number.
    magnitude: bool,
    dim: Option<Dim>,
    /// MTF only: the orientation the requirement is about; None means both (the worst counts).
    orient: Option<Orient>,
    /// Relative illumination, distortion or lateral colour over a range: the first and last field of the range.
    span: Option<(Val, Val)>,
    /// Brightness and uniformity only.
    bright: Option<bright::Bright>,
    /// The display and wavefront quantities.
    own: Option<own::Own>,
    /// MTF only: the focal length in mm that the spec states, for lp/mm against cycles/degree on the axis.
    focal: Option<f64>,
}

fn limit(s: &str) -> Result<(Option<f64>, Option<f64>, String), String> {
    let s = s.trim();
    if let Some((o, rest)) = ["<=", ">=", "≤", "≥"].into_iter().find(|o| s.starts_with(o)).map(|o| (o, s[o.len()..].trim())) {
        let (v, u) = number_and_unit(rest).ok_or_else(|| format!("no number after {o} in \"{s}\""))?;
        return Ok(if o == ">=" || o == "≥" { (Some(v), None, u) } else { (None, Some(v), u) });
    }
    if let Some((a, b)) = s.split_once("..") {
        let lo: f64 = a.trim().parse().ok().filter(|v: &f64| v.is_finite()).ok_or_else(|| format!("the start of the range \"{s}\" is not a number"))?;
        let (hi, u) = number_and_unit(b).ok_or_else(|| format!("the end of the range \"{s}\" is not a number"))?;
        if lo > hi {
            return Err(format!("the range \"{s}\" starts above its end"));
        }
        return Ok((Some(lo), Some(hi), u));
    }
    Err(format!("\"{s}\" is not a limit; write >= 0.35, <= 2 %, or -2 .. 2 %"))
}

/// A row of commas alone, or of nothing: a cleared row of a sheet, as Excel writes it.
pub fn blank_row(line: &str) -> bool {
    line.trim_start_matches('\u{feff}').chars().all(|c| c == ',' || c.is_whitespace())
}

/// A line that is a comment. Excel puts a cell in quotes when it has a comma in it, so a comment typed there starts with a quote,
/// and the empty cells of the sheet may follow it. A quote that is not closed on the line goes on over the next ones, and that
/// is no comment: those lines would be read. Nor is a line with more in it behind the quoted cell: a program that quotes every
/// word writes a row of numbers so, such as the part "#2" and its value.
pub fn is_comment(line: &str) -> bool {
    if line.starts_with('#') {
        return true;
    }
    let Some(inside) = line.strip_prefix('"').filter(|l| l.starts_with('#')) else { return false };
    // A quote inside the cell is written twice. Two spaces in its place keep every other letter where it was.
    let end = inside.replace("\"\"", "  ").find('"');
    end.is_some_and(|i| inside[i + 1..].chars().all(|c| c == ',' || c == ';' || c.is_whitespace()))
}

/// What is said of a sheet that separates its columns with semicolons, by the window and by `wave check`.
pub const SEMICOLONS: &str = "Its columns are separated by semicolons, and Wave reads commas. In a text editor, change decimal commas to points, then each semicolon to a comma, and save it.";

/// The same of cells that were copied out of a sheet, or saved as text: they have tabs between them.
pub const TABS: &str = "Its columns are separated by tabs, and Wave reads commas. In a text editor, change decimal commas to points, then each tab to a comma, and save it.";

/// True for a text whose first line would be one of a spec if its tabs were commas, and is none as it stands.
pub fn is_spec_with_tabs(text: &str) -> bool {
    let first = text.lines().map(|l| l.trim_start_matches('\u{feff}').trim()).find(|l| !blank_row(l) && !is_comment(l)).unwrap_or("");
    let limit = [">=", "<=", "\u{2265}", "\u{2264}", " .. "].iter().any(|s| first.contains(s));
    limit && first.contains('\t') && !is_requirement(first) && starts_like_spec(&first.replace(',', ".").replace('\t', ","))
}

/// Whether line `n` (from 1) of `text` is such a row, which says nothing. Commas at the very end of a file with no line end are
/// not one: they may be the start of a row of a file that was cut off.
fn cleared(text: &str, n: usize, line: &str) -> bool {
    blank_row(line) && (line.is_empty() || text.ends_with(['\n', '\r']) || n < text.lines().count())
}

/// Takes the empty cells off the end of a row, down to `width`: Excel pads every row of a CSV file to its widest one. The header
/// is padded alike, so where it is kept as it is, nothing is taken off the rows: a wider one has a decimal comma.
fn unpad<T: AsRef<str>>(cells: &mut Vec<T>, width: usize) {
    while cells.len() > width && cells.last().is_some_and(|c| c.as_ref().is_empty()) {
        cells.pop();
    }
}

/// The same for a file that has its number of columns from the header. `wide` is the header as it was written, with its padding:
/// Excel pads the rows no wider than that, so a wider one has a decimal comma in it. A row that is no wider may have one too: see `shift`.
fn unpad_rows<T: AsRef<str>>(cells: &mut Vec<T>, width: usize, wide: &mut Option<usize>) -> Result<(), String> {
    let wide = *wide.get_or_insert(cells.len());
    // With something in the last cell it is no padding: each reader has its own words for a cell too many.
    if cells.len() > wide && cells.last().is_some_and(|c| c.as_ref().is_empty()) {
        return Err(format!("{} cells found, the header has {wide} (a decimal comma splits a number in two)", cells.len()));
    }
    unpad(cells, width);
    Ok(())
}

/// The requirements, and the focal length in mm when the spec states one.
fn parse_spec(text: &str) -> Result<(Vec<Req>, Option<f64>), String> {
    let mut out = vec![];
    let mut focal: Option<f64> = None;
    let mut focal_last = false;
    for (i, raw) in text.lines().enumerate() {
        let n = i + 1;
        let line = raw.trim().trim_start_matches('\u{feff}');
        if is_comment(line) || cleared(text, n, line) {
            continue;
        }
        let bad = |m: String| format!("line {n}: {m}");
        let mut cells: Vec<&str> = line.split(',').map(str::trim).collect();
        unpad(&mut cells, 1);
        let head = own::canon(lateral_alias(norm(cells[0])));
        let want = |k: usize, shape: &str| if cells.len() == k { Ok(()) } else { Err(bad(format!("{} cells found, {k} expected: {shape}", cells.len()))) };
        let field_of = |c: &str| -> Result<Val, String> {
            let c = c.trim();
            let c = c.strip_prefix("field").or_else(|| c.strip_prefix("Field")).ok_or_else(|| bad(format!("\"{c}\" should read: field 0.7")))?;
            if c.contains("..") {
                return Err(bad(format!("\"field {}\" is a range, and field is one point. For a range write it as: fields 0 .. 1.0", c.trim())));
            }
            let v = Val::parse(c).ok_or_else(|| bad(format!("\"{c}\" is not a field point")))?;
            if !v.raw.is_empty() && v.dim.is_none() {
                return Err(bad(format!("the unit \"{}\" of the field is not known", v.raw)));
            }
            Ok(v)
        };
        // "fields 0 .. 1.0", or None when the cell is no range of fields.
        let fields_of = |c: &str| -> Result<Option<(Val, Val)>, String> {
            let Some(rest) = c.strip_prefix("fields").or_else(|| c.strip_prefix("Fields")) else { return Ok(None) };
            let (a, b) = rest.split_once("..").ok_or_else(|| bad(format!("\"{c}\" should read: fields 0 .. 1.0")))?;
            let b = Val::parse(b).ok_or_else(|| bad(format!("the end of \"{c}\" is not a field point")))?;
            let a = Val::parse(a).filter(|a| a.raw.is_empty() || a.raw.eq_ignore_ascii_case(&b.raw)).ok_or_else(|| bad(format!("the start of \"{c}\" is not a field point in the unit of its end")))?;
            let a = Val { raw: b.raw.clone(), dim: b.dim, ..a };
            if !b.raw.is_empty() && b.dim.is_none() {
                return Err(bad(format!("the unit \"{}\" of the field is not known", b.raw)));
            }
            if a.base() > b.base() {
                return Err(bad(format!("the fields \"{c}\" start above their end")));
            }
            Ok(Some((a, b)))
        };
        let is_whole = |c: &str| matches!(bright::scope_of(c), Ok(bright::Scope::Whole(_)));
        // One field point, a range of them, or the whole field: the first is the point, the second the range.
        let place_of = |c: &str, one: Kind| -> Result<(Kind, Option<Val>, Option<(Val, Val)>), String> {
            if is_whole(c) {
                return Ok((Kind::OverField, None, None));
            }
            if let Some(span) = fields_of(c)? {
                return Ok((Kind::OverField, None, Some(span)));
            }
            if !c.to_lowercase().starts_with("field") {
                return Err(bad(format!("\"{c}\" should read: field 0.7, fields 0 .. 1.0 or whole field")));
            }
            Ok((one, Some(field_of(c)?), None))
        };
        // With a limit, "focal length" is a requirement on the design; without one it states the focal length.
        focal_last = head == "focal length" && !cells.get(1).is_some_and(|c| c.starts_with(['<', '>', '≤', '≥']) || c.contains(".."));
        if focal_last {
            want(2, "focal length, 22 mm")?;
            let v = Val::parse(cells[1]).filter(|v| v.kind() == Some(Dim::Length) && v.base() > 0. && v.base().is_finite()).ok_or_else(|| bad(format!("\"{}\" is not a focal length: write a length above 0 with its unit, such as focal length, 22 mm", cells[1])))?;
            if focal.is_some() {
                return Err(bad("the focal length is given twice".into()));
            }
            focal = Some(v.base());
            continue;
        }
        let req = if head == "mtf" {
            if cells.len() != 4 && cells.len() != 5 {
                return Err(bad(format!("{} cells found, 4 or 5 expected: mtf, 30 lp/mm, field 0.7, >= 0.35  (optional 5th cell: tangential or sagittal)", cells.len())));
            }
            if cells.get(4).is_some_and(|c| c.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '<' | '>' | '≤' | '≥'))) {
                return Err(bad(format!("5 cells found, and the last one, \"{}\", is no orientation. A decimal comma splits a number in two: write 0.35 and not 0,35", cells[4])));
            }
            let orient = match cells.get(4) { Some(c) => orient_word(c).map_err(&bad)?, None => None };
            let f = Val::parse(cells[1]).ok_or_else(|| bad(format!("\"{}\" is not a spatial frequency", cells[1])))?;
            if !matches!(f.kind(), Some(Dim::FreqMm | Dim::FreqDeg)) {
                return Err(bad(format!("the frequency \"{}\" needs a unit: lp/mm, cycles/mm or cycles/degree", cells[1])));
            }
            if is_whole(cells[2]) || cells[2].to_lowercase().starts_with("fields") || cells[2].contains("..") {
                return Err(bad(format!("\"{}\": an MTF limit is at one field point: field 0.7. Write one line for each field", cells[2])));
            }
            let field = field_of(cells[2])?;
            let (lo, hi, u) = limit(cells[3]).map_err(bad)?;
            let k = match u.as_str() { "" => 1., _ => match unit(&u) { Some((Dim::Percent, f)) => f / 100., _ => return Err(bad(format!("an MTF limit has no unit, or %, not \"{u}\""))) } };
            if lo.iter().chain(&hi).any(|v| !(0. ..=1. + 1e-9).contains(&(v * k))) {
                return Err(bad(format!("an MTF limit lies from 0 to 1, or 0 to 100 %, and \"{}\" does not; a percent needs its %", cells[3])));
            }
            Req { kind: Kind::Mtf, name: "mtf".into(), freq: Some(f), field: Some(field), least: lo.map(|v| v * k), most: hi.map(|v| v * k), magnitude: false, dim: None, orient, span: None, bright: None, own: None, focal: None }
        } else if head == "distortion" {
            want(3, "distortion, field 1.0, <= 2 %   or   distortion, whole field, <= 2 %")?;
            let (kind, field, span) = place_of(cells[1], Kind::Distortion)?;
            let (lo, hi, u) = limit(cells[2]).map_err(bad)?;
            let Some((Dim::Percent, k)) = unit(&u) else { return Err(bad("a distortion limit needs its unit: % (or fraction)".into())) };
            let magnitude = lo.is_none();
            if hi.is_none() {
                return Err(bad("a distortion limit is <= (its size) or a range such as -2 .. 1 %; >= alone is not one".into()));
            }
            Req { kind, name: "distortion".into(), freq: None, field, least: lo.map(|v| v * k), most: hi.map(|v| v * k), magnitude, dim: Some(Dim::Percent), orient: None, span, bright: None, own: None, focal: None }
        } else if head == "lateral color" {
            want(3, "lateral color, field 1.0, <= 5 um   or   lateral color, whole field, <= 5 um")?;
            let (kind, field, span) = place_of(cells[1], Kind::LatColor)?;
            let (lo, hi, u) = limit(cells[2]).map_err(bad)?;
            let (None, Some(hi)) = (lo, hi) else { return Err(bad("a lateral color limit is a maximum on its size: <= 5 um".into())) };
            let Some((d, k)) = unit(&u).filter(|d| matches!(d.0, Dim::Length)) else {
                return Err(bad(format!("the limit of lateral color needs a length unit (um, mm, ...), not \"{u}\"")));
            };
            Req { kind, name: head, freq: None, field, least: None, most: Some(hi * k * 1000.), magnitude: true, dim: Some(d), orient: None, span, bright: None, own: None, focal: None }
        } else if head == "relative illumination" {
            want(3, "relative illumination, field 1.0, >= 25 %   or   relative illumination, fields 0 .. 1.0, >= 20 %")?;
            let (lo, hi, u) = limit(cells[2]).map_err(bad)?;
            let (Some(lo), None) = (lo, hi) else { return Err(bad("a relative illumination limit is a minimum: >= 25 %".into())) };
            let Some((Dim::Percent, k)) = unit(&u) else { return Err(bad("a relative illumination limit needs its unit: % (or fraction)".into())) };
            if let Some(span) = fields_of(cells[1])? {
                Req { kind: Kind::RelIllumCurve, name: head, freq: None, field: None, least: Some(lo * k), most: None, magnitude: false, dim: Some(Dim::Percent), orient: None, span: Some(span), bright: None, own: None, focal: None }
            } else {
                if !cells[1].to_lowercase().starts_with("field") {
                    return Err(bad(format!("\"{}\" should read: field 0.7, or fields 0 .. 1.0 for the whole field", cells[1])));
                }
                let field = field_of(cells[1])?;
                Req { kind: Kind::RelIllum, name: head, freq: None, field: Some(field), least: Some(lo * k), most: None, magnitude: false, dim: Some(Dim::Percent), orient: None, span: None, bright: None, own: None, focal: None }
            }
        } else if let Some(r) = own::parse(&head, &cells) {
            r.map_err(bad)?
        } else if head == "field of view" || head == "half field of view" {
            want(3, "field of view, horizontal, >= 90 deg")?;
            let side = norm(cells[1]);
            if !matches!(side.as_str(), "horizontal" | "vertical" | "diagonal") {
                return Err(bad(format!("\"{}\" does not say which field of view: write horizontal, vertical or diagonal", cells[1])));
            }
            let (lo, hi, u) = limit(cells[2]).map_err(bad)?;
            let Some((Dim::Angle, k)) = unit(&u) else { return Err(bad(format!("a field of view limit needs an angle (deg), not \"{u}\""))) };
            let most = if head == "field of view" { 360. } else { 180. };
            if lo.iter().chain(&hi).any(|v| !(v * k > 0. && v * k <= most)) {
                return Err(bad(format!("a {head} lies above 0 and up to {most} deg")));
            }
            Req { kind: Kind::Named, name: format!("{head} {side}"), freq: None, field: None, least: lo.map(|v| v * k), most: hi.map(|v| v * k), magnitude: false, dim: Some(Dim::Angle), orient: None, span: None, bright: None, own: None, focal: None }
        } else if bright::is_head(&head) {
            bright::parse(&head, &cells).map_err(bad)?
        } else if matches!(head.as_str(), "eyebox width" | "eyebox height" | "eye relief") || head.starts_with("tolerance ") {
            want(2, "eyebox width, >= 10 mm")?;
            let (lo, hi, u) = limit(cells[1]).map_err(bad)?;
            let Some((d, k)) = unit(&u).filter(|d| matches!(d.0, Dim::Length | Dim::Angle | Dim::Percent)) else {
                return Err(bad(format!("the limit of \"{}\" needs a unit (mm, um, deg, %, ...), not \"{u}\"", cells[0])));
            };
            // The sign of a tilt or a decentre is its direction: a `<=` tolerance limits the size. A range stays signed.
            let magnitude = head.starts_with("tolerance ") && lo.is_none();
            Req { kind: Kind::Named, name: head, freq: None, field: None, least: lo.map(|v| v * k), most: hi.map(|v| v * k), magnitude, dim: Some(d), orient: None, span: None, bright: None, own: None, focal: None }
        } else if cells[0].contains(';') {
            // A sheet of a country that writes 0,35: a comma in the line is in a number then.
            return Err(bad(format!("\"{}\" is not a requirement Wave knows. The columns are separated by semicolons, and Wave reads commas. In a text editor, change decimal commas to points, then each semicolon to a comma", cells[0])));
        } else {
            return Err(bad(format!("\"{}\" is not a requirement Wave knows: mtf, distortion, lateral color, relative illumination, luminance, illuminance, luminance uniformity, illuminance uniformity, eyebox width, eyebox height, eye relief, field of view, half field of view, pixels per degree, white point, colour uniformity, colour temperature, wavefront error, strehl ratio, spot rms radius, encircled energy, chromatic aberration, field curvature, astigmatism, best focus, depth of focus, focus shift, binocular alignment, luminous intensity, luminous flux, f number, focal length, total track, outer diameter, mass, shortest wavelength, longest wavelength, contrast ratio, ghost level, stray light, chief ray angle mismatch, pixel crosstalk, diattenuation, retardance, seidel spherical / coma / astigmatism / field curvature / distortion, waveguide efficiency, tolerance NAME", cells[0])));
        };
        out.push(req);
    }
    if out.is_empty() {
        return Err("no requirement in the spec".into());
    }
    if focal_last && may_be_cut(text) {
        return Err("the focal length is on the last line and that line has no line end, so it may be cut (22 mm kept as 22 m). Export the spec again, or add a line end if it is whole".into());
    }
    for r in out.iter_mut().filter(|r| r.kind == Kind::Mtf) {
        r.focal = focal;
    }
    Ok((out, focal))
}

/// The file ends with no line end, and what it ends in may be the beginning of something longer: 0.3 of 0.35, "m" of "mm".
/// Its last line is then not vouched for: a cut limit is another limit, and a cut width another beam.
pub(crate) fn may_be_cut(text: &str) -> bool {
    let Some(last) = text.lines().last().map(|l| l.trim_start_matches('\u{feff}')) else { return false };
    if is_comment(last.trim()) {
        return false;
    }
    // A comma at the very end: the padding of Excel comes with a line end, so here the next cell is missing.
    if !text.ends_with(['\n', '\r']) && last.trim_end().ends_with(',') {
        return true;
    }
    if text.ends_with(char::is_whitespace) {
        return false;
    }
    let tail: String = last.chars().rev().take_while(|c| !c.is_ascii_digit() && !c.is_whitespace() && *c != ',').collect::<Vec<_>>().into_iter().rev().collect();
    // A unit that itself ends in a digit (cd/m2) is whole, and is no cut number.
    let ends_in_unit = { let l = last.trim_end().to_lowercase(); ["cd/m2", "cd/m^2"].iter().any(|u| l.ends_with(u)) };
    (last.ends_with(|c: char| c.is_ascii_digit() || c == '.') && !ends_in_unit) || may_be_cut_unit(&tail)
}

// ---------------------------------------------------------------- the measurements

#[derive(Clone, Debug)]
struct Row {
    line: usize,
    name: String,
    freq: Option<Val>,
    field: Option<Val>,
    /// A point named by a label (P1, C, TL) instead of a number; upper case. Then `field` is None.
    label: Option<String>,
    value: f64,
    unit: String,
    orient: Option<Orient>,
    /// The last line of a file with no line end after it, and its unit is the beginning of a longer one: the file may be cut.
    cut: bool,
    /// With `cut`, for a file that names its own columns: the column that the file ends in, and what its cell holds.
    ends_in: Option<(String, String)>,
    /// Every other column of the file, by its name: wavelength, radius, ray, part, eye, defocus, temperature.
    extra: Vec<(String, String)>,
}

impl Row {
    fn col(&self, k: &str) -> &str {
        self.extra.iter().find(|e| e.0 == k).map_or("", |e| e.1.as_str())
    }
}

/// One measured number from the texts of its cells, by the names of the columns of a measured file. A table with a layout comes
/// through here too, so that a quantity, a point and an orientation are read in one way only.
fn row_of<'a>(n: usize, at: impl Fn(&str) -> &'a str, extra: Vec<(String, String)>) -> Result<Row, String> {
    let value: f64 = at("value").parse().ok().filter(|v: &f64| v.is_finite()).ok_or_else(|| format!("line {n}: the value \"{}\" is not a number", at("value")))?;
    let name = own::canon(lateral_alias(norm(at("quantity"))));
    if name.is_empty() {
        return Err(format!("line {n}: the quantity is empty"));
    }
    let point = |col: &str, strip_field: bool| -> Result<Option<Val>, String> {
        let c = at(col);
        let c = if strip_field { c.strip_prefix("field").unwrap_or(c) } else { c };
        if c.trim().is_empty() {
            return Ok(None);
        }
        Val::parse(c).map(Some).ok_or_else(|| format!("line {n}: the {col} \"{c}\" is not a number"))
    };
    let orient = orient_word(at("orientation")).map_err(|e| format!("line {n}: {e}"))?;
    let label = bright::label(at("field")).map(|l| l.to_uppercase());
    let field = if label.is_some() { None } else { point("field", true)? };
    Ok(Row { line: n, name, freq: point("frequency", false)?, field, label, value, unit: at("unit").to_string(), orient, cut: false, ends_in: None, extra })
}

fn parse_measured(text: &str) -> Result<Vec<Row>, String> {
    let mut head: Option<Vec<String>> = None;
    let mut table: Vec<(usize, Vec<&str>)> = vec![];
    for (i, raw) in text.lines().enumerate() {
        let n = i + 1;
        let line = raw.trim().trim_start_matches('\u{feff}');
        if is_comment(line) || cleared(text, n, line) {
            continue;
        }
        let mut cells: Vec<&str> = line.split(',').map(str::trim).collect();
        // The padding of Excel is in the header too. A row that is wider than the header has a decimal comma in it.
        let Some(h) = &head else {
            let h: Vec<String> = cells.iter().map(|c| norm(c)).collect();
            if let Some((_, twice)) = h.iter().enumerate().find(|(k, c)| !c.is_empty() && h[..*k].contains(c)) {
                return Err(format!("line {n}: the column \"{twice}\" appears twice in the header"));
            }
            for need in ["quantity", "value"] {
                if !h.iter().any(|c| c == need) {
                    // A sheet of a country that writes 0,35: the columns are all there, with a semicolon between them.
                    let names = |n: &str| line.split(';').any(|c| c.trim().eq_ignore_ascii_case(n));
                    if line.split(',').next().is_some_and(|c| c.contains(';')) && names("quantity") && names("value") {
                        return Err(SEMICOLONS.into());
                    }
                    let tabs = |n: &str| line.split('\t').any(|c| c.trim().eq_ignore_ascii_case(n));
                    if tabs("quantity") && tabs("value") {
                        return Err(TABS.into());
                    }
                    let quotes = if line.contains('"') { ". Write the names and the cells without quotes" } else { "" };
                    return Err(format!("line {n}: the header has no \"{need}\" column (columns: quantity, frequency, field, value, unit){quotes}"));
                }
            }
            head = Some(h);
            continue;
        };
        // Columns of the header that have no name may be left off.
        if cells.len() < h.len() && h[cells.len()..].iter().all(String::is_empty) {
            cells.resize(h.len(), "");
        }
        if cells.len() != h.len() {
            return Err(format!("line {n}: {} cells found, the header has {}", cells.len(), h.len()));
        }
        table.push((n, cells));
    }
    let Some(h) = &head else { return Err("the measured file is empty".into()) };
    shift::refuse(h, &table)?;
    let mut rows = vec![];
    for (n, cells) in &table {
        let at = |name: &str| h.iter().position(|c| c == name).map_or("", |p| cells[p]);
        let extra = h.iter().enumerate().filter(|(_, n)| !matches!(n.as_str(), "quantity" | "frequency" | "field" | "value" | "unit" | "orientation")).map(|(i, n)| match defocus_unit(n).filter(|_| !h.iter().any(|c| c == "defocus")) {
            // Passed over, a value out of focus would count as the one in focus.
            Some(u) if cells[i].parse::<f64>().is_ok() => ("defocus".to_string(), format!("{} {u}", cells[i])),
            Some(_) => ("defocus".to_string(), cells[i].to_string()),
            None => (n.clone(), cells[i].to_string()),
        }).collect();
        rows.push(row_of(*n, at, extra)?);
    }
    // No line end after the last row: its last field may be cut inside, whatever the order of the columns. A number is the
    // beginning of a longer one (12 of 12.5), a unit may be the beginning of a longer one ("m" for "mm"), and nothing tells
    // the two apart.
    let lines = text.lines().count();
    if !text.ends_with(['\n', '\r']) {
        let field = text.lines().last().unwrap_or("").trim().rsplit(',').next().unwrap_or("").trim();
        // A blank behind a cell shows that the cell is whole. Behind a comma it shows nothing.
        if let Some(last) = rows.last_mut().filter(|_| field.is_empty() || !text.ends_with(char::is_whitespace)) {
            if last.line == lines {
                let column = text.lines().last().unwrap_or("").trim().split(',').count().checked_sub(1).and_then(|i| h.get(i)).map(String::as_str).unwrap_or("");
                last.cut = match column {
                    // An empty one may be a % that is missing.
                    "unit" => field.is_empty() || may_be_cut_unit(&last.unit),
                    "value" | "frequency" | "field" => !field.is_empty(),
                    // The row ends where its orientation would begin: it must not count as one that has none.
                    "orientation" => field.is_empty(),
                    // Cut inside, or before it.
                    "wavelength" | "radius" | "ray" | "part" | "eye" | "defocus" | "temperature" => true,
                    c => defocus_unit(c).is_some(),
                };
                last.ends_in = Some((column.to_string(), field.to_string()));
            }
        }
    }
    Ok(rows)
}

/// The unit in a heading such as defocus_mm or Defocus (um), as `norm` writes it.
fn defocus_unit(heading: &str) -> Option<&str> {
    let u = heading.strip_prefix("defocus ")?.trim_matches(['(', ')', '[', ']']);
    unit(u).filter(|d| d.0 == Dim::Length).map(|_| u)
}

/// Why a row with `cut` is not used: what may be missing at the end of it.
fn cut_off(r: &Row) -> String {
    let what = match &r.ends_in {
        Some((column, cell)) if cell.is_empty() => format!("its last cell, the {column}, is empty, so the file may be cut off before the {column}{}", if column == "unit" { " (such as %)" } else { "" }),
        Some((column, cell)) => format!("its last field may be the beginning of a longer one ({column} \"{cell}\"), so the file may be cut off inside it"),
        None => format!("its last field may be the beginning of a longer one (unit \"{}\"), so the file may be cut off inside it", r.unit.trim()),
    };
    format!("line {} is the last of the file and has no line end, and {what}; export the file again, or add a line end if it is whole", r.line)
}

// ---------------------------------------------------------------- judging

enum Found {
    /// The numbers, how far a frequency that was rounded may put them off, and what a person has to know of them.
    Numbers(Vec<(Option<Orient>, f64)>, f64, String),
    No(String),
}

fn list(v: &mut Vec<f64>) -> String {
    v.sort_by(f64::total_cmp);
    v.dedup_by(|a, b| same(*a, *b));
    v.iter().map(|x| fmt(*x)).collect::<Vec<_>>().join(", ")
}

fn range_of(v: &[f64]) -> Option<(f64, f64)> {
    let lo = v.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    (lo <= hi).then_some((lo, hi))
}

/// The one number measured for this requirement, as it stands in its unit, or why there is none.
fn find(req: &Req, rows: &[Row]) -> Found {
    let mine: Vec<&Row> = rows.iter().filter(|r| r.name == req.name).collect();
    if mine.is_empty() {
        let near: Vec<&str> = if req.name.contains("field of view") { rows.iter().map(|r| r.name.as_str()).filter(|n| n.contains("field of view")).collect() } else { vec![] };
        return Found::No(if near.is_empty() {
            format!("no \"{}\" in the measured file", req.name)
        } else {
            format!("no \"{}\" in the measured file, which has {}; a direction is not taken for another, and a half angle is never doubled, because a field may be lopsided", req.name, near.join(", "))
        });
    }
    if let Some(r) = mine.iter().find(|r| r.cut) {
        return Found::No(cut_off(r));
    }
    let mut cand: Vec<&Row> = mine.clone();

    if let Some(want) = &req.field {
        let wd = want.kind();
        let have: Vec<&Val> = mine.iter().filter_map(|r| r.field.as_ref()).collect();
        let comparable: Vec<&&Val> = have.iter().filter(|v| v.known() && v.kind() == wd).collect();
        cand.retain(|r| r.field.as_ref().is_some_and(|f| f.known() && f.kind() == wd && same(f.base(), want.base())));
        if cand.is_empty() {
            let unit_note = want.show();
            if comparable.is_empty() {
                let others: Vec<String> = have.iter().map(|v| v.show()).collect();
                return Found::No(if have.is_empty() {
                    format!("the measured {} rows have no field point, the spec asks for field {unit_note}", req.name)
                } else {
                    format!("field {unit_note} is in {}, the measured fields are in another unit ({}); no conversion is made", if want.raw.is_empty() { "normalized field".into() } else { want.raw.clone() }, others.into_iter().take(4).collect::<Vec<_>>().join(", "))
                });
            }
            let mut b: Vec<f64> = comparable.iter().map(|v| v.base()).collect();
            let (lo, hi) = range_of(&b).unwrap();
            let all = list(&mut b);
            return Found::No(if want.base() < lo || want.base() > hi {
                format!("field {unit_note} is outside the measured fields ({} to {}); not extrapolated", fmt(lo), fmt(hi))
            } else {
                format!("no {} was measured at field {unit_note}; measured at {all}; not interpolated", req.name)
            });
        }
    }

    let (mut doubt, mut note) = (0_f64, String::new());
    if let Some(want) = &req.freq {
        let wd = want.kind();
        // On the axis a small angle a is the length f a in the focal plane (Wikipedia, "Angle of view (photography)", opened
        // 2026-12-21: alpha = d / f rad = 180 d / (pi f) deg), so 1 degree is f pi / 180 mm and
        // cycles/degree = lp/mm * f pi / 180. Off the axis the scale depends on the distortion, and nothing is converted.
        let on_axis = req.field.as_ref().is_some_and(|f| f.base() == 0.);
        let scale = req.focal.filter(|_| on_axis).map(|f| f * std::f64::consts::PI / 180.);
        let freq_in = |r: &Row| -> Option<f64> {
            let f = r.freq.as_ref()?;
            match (f.kind()?, wd?) {
                (a, b) if a == b => Some(f.base()),
                (Dim::FreqMm, Dim::FreqDeg) => scale.map(|s| f.base() * s),
                (Dim::FreqDeg, Dim::FreqMm) => scale.map(|s| f.base() / s),
                _ => None,
            }
        };
        let good: Vec<&Row> = cand.iter().copied().filter(|r| freq_in(r).is_some()).collect();
        // A converted frequency is rounded in the file (10.47 for 10.472): one part in a thousand is the same point.
        let off = |r: &Row| (freq_in(r).unwrap_or(f64::NAN) / want.base() - 1.).abs();
        let turned = |r: &Row| r.freq.as_ref().is_some_and(|f| f.kind() != wd);
        let hit: Vec<&Row> = good.iter().copied().filter(|r| if turned(r) { off(r) <= 1e-3 } else { same(freq_in(r).unwrap_or(f64::NAN), want.base()) }).collect();
        if let Some(r) = hit.iter().find(|r| turned(r)) {
            // How far the MTF can move over that rounding: 2 times it. A perfect lens moves by at most 0.64 times it.
            doubt = hit.iter().filter(|r| turned(r)).map(|r| off(r)).filter(|d| *d > 1e-9).fold(0., f64::max) * 2.;
            note = format!(", measured at {}, which is {} {} with the focal length of {} mm (on the axis)", r.freq.as_ref().map_or(String::new(), Val::show), fmt(freq_in(r).unwrap_or(f64::NAN)), wd.map_or("", base_name), fmt(req.focal.unwrap_or(f64::NAN)));
        }
        if hit.is_empty() {
            let bad: Vec<&Row> = cand.iter().copied().filter(|r| freq_in(r).is_none()).collect();
            if good.is_empty() {
                let unitless = bad.iter().any(|r| r.freq.as_ref().is_some_and(|f| f.raw.is_empty()));
                let other: Vec<String> = bad.iter().filter_map(|r| r.freq.as_ref()).filter(|f| !f.raw.is_empty()).map(|f| f.raw.clone()).collect();
                return Found::No(if unitless {
                    format!("the measured frequency has no unit (line {}); the spec asks for {}", bad[0].line, want.show())
                } else if let Some(o) = other.first() {
                    format!("the measured frequency is in {o}, the spec asks for {}; no conversion is made{}", want.show(), if req.focal.is_some() && !on_axis { ": a focal length converts only on the axis (field 0), and off it the distortion counts too" } else if req.focal.is_none() && matches!(wd, Some(Dim::FreqMm | Dim::FreqDeg)) { ". It needs the focal length: state it in the spec (focal length, 22 mm); it is used on the axis only" } else { "" })
                } else {
                    format!("no frequency in the measured rows at this point; the spec asks for {}", want.show())
                });
            }
            let mut b: Vec<f64> = good.iter().filter_map(|r| freq_in(r)).collect();
            let (lo, hi) = range_of(&b).unwrap();
            let all = list(&mut b);
            let u = base_name(wd.unwrap());
            return Found::No(if want.base() < lo || want.base() > hi {
                format!("{} is outside the measured range ({} to {} {u}); not extrapolated", want.show(), fmt(lo), fmt(hi))
            } else {
                format!("nothing was measured at {}; measured at {all} {u}; not interpolated", want.show())
            });
        }
        cand = hit;
    }

    if let (Kind::Mtf, Some(o)) = (&req.kind, req.orient) {
        cand.retain(|r| r.orient == Some(o));
        if cand.is_empty() {
            let has: Vec<&str> = mine.iter().filter_map(|r| r.orient).map(Orient::name).collect();
            return Found::No(if has.is_empty() {
                format!("the spec asks for the {} MTF, the measured rows have no orientation column or value", o.name())
            } else {
                format!("no {} MTF was measured at this point (the measured rows say {}); the other orientation is not used", o.name(), has.join(", "))
            });
        }
    }

    // Convert each candidate to the unit of the limit.
    let mut vals: Vec<(f64, usize, Option<Orient>)> = vec![];
    for r in &cand {
        let v = match req.kind {
            Kind::Mtf => match r.unit.trim() {
                "" => {
                    if !(-1e-9..=1. + 1e-9).contains(&r.value) {
                        return Found::No(format!("MTF {} (line {}) has no unit and is above 1; if it is a percent, write % in the unit column, or unit % in the layout of a table", fmt(r.value), r.line));
                    }
                    r.value
                }
                u => match unit(u) {
                    Some((Dim::Percent, k)) => r.value * k / 100.,
                    _ => return Found::No(format!("the MTF unit \"{u}\" (line {}) is not % or a plain ratio", r.line)),
                },
            },
            Kind::RelIllum => match ri_percent(r) {
                Ok(p) => p,
                Err(e) => return Found::No(e),
            },
            _ => match in_dim(req, r) {
                Ok(v) => v,
                Err(e) => return Found::No(e),
            },
        };
        if req.kind == Kind::Mtf && !(-1e-9..=1. + 1e-9).contains(&v) {
            return Found::No(format!("MTF {} % (line {}) is not possible: MTF lies between 0 and 100 %", fmt(v * 100.), r.line));
        }
        let full = if req.name.starts_with("half field of view") { 180. } else if req.name.starts_with("field of view") { 360. } else { f64::INFINITY };
        if full.is_finite() && !(v > 0. && v <= full) {
            return Found::No(format!("a {} of {} deg (line {}) is not possible: it lies above 0 and up to {full} deg", req.name, fmt(v), r.line));
        }
        // An eyebox of 0 mm is a FAIL of a limit that asks for some, and no PASS of one that asks for little.
        if req.name.starts_with("eye") && v <= 0. && !req.least.is_some_and(|l| v < l) {
            return Found::No(format!("{} of {} {} (line {}) is not possible: it lies above 0", req.name, fmt(r.value), r.unit.trim(), r.line));
        }
        vals.push((v, r.line, r.orient));
    }
    let mut groups: Vec<(Option<Orient>, f64)> = vec![];
    for (i, v) in vals.iter().enumerate() {
        let first = vals.iter().find(|w| w.2 == v.2).unwrap();
        if !same(first.0, v.0) {
            return Found::No(format!("two different measurements for this point (line {} and line {}); the file must say which one counts", first.1, vals[i].1));
        }
        if !groups.iter().any(|g| g.0 == v.2) {
            groups.push((v.2, v.0));
        }
    }
    if groups.len() > 1 && groups.iter().any(|g| g.0.is_none()) {
        return Found::No("this point has a row without an orientation next to rows that name one (tangential or sagittal); the file must say which counts".into());
    }
    Found::Numbers(groups, doubt, note)
}

/// The value of a row in the unit that the limit is held in, or why it cannot be used.
fn in_dim(req: &Req, r: &Row) -> Result<f64, String> {
    let want = req.dim.unwrap();
    if r.unit.trim().is_empty() {
        return Err(format!("the measured value has no unit (line {}); the spec is in {}", r.line, base_name(want)));
    }
    match unit(&r.unit) {
        // Lateral color is held in micrometres.
        Some((d, k)) if d == want => Ok(r.value * k * if req.name == "lateral color" { 1000. } else { 1. }),
        Some(_) => Err(format!("the measured unit \"{}\" (line {}) cannot be compared with the spec's {}", r.unit.trim(), r.line, base_name(want))),
        None => Err(format!("the measured unit \"{}\" (line {}) is not known", r.unit.trim(), r.line)),
    }
}

/// A relative illumination row in percent, or why it cannot be used.
fn ri_percent(r: &Row) -> Result<f64, String> {
    if r.unit.trim().is_empty() {
        return Err(format!("the measured value has no unit (line {}); write % or fraction", r.line));
    }
    match unit(&r.unit) {
        Some((Dim::Percent, k)) => {
            let p = r.value * k;
            // A little above 100 % is real: the pupil of a wide lens can grow off the axis. Far above it the unit is wrong.
            if (-1e-9..=110. + 1e-9).contains(&p) {
                Ok(p)
            } else {
                Err(format!("relative illumination {} % (line {}) is not possible: relative to the centre it lies between 0 and 100 %, or a little above (up to 110 % is taken); check the unit", fmt(p), r.line))
            }
        }
        Some(_) => Err(format!("the measured unit \"{}\" (line {}) cannot be compared with the spec's %", r.unit.trim(), r.line)),
        None => Err(format!("the measured unit \"{}\" (line {}) is not known", r.unit.trim(), r.line)),
    }
}

/// The measured points of a relative illumination range: (field in base unit, percent), sorted by field. Only points
/// measured inside the range, none made up.
fn curve_points(req: &Req, rows: &[Row]) -> Result<Vec<(f64, f64)>, String> {
    let (a, b) = req.span.as_ref().unwrap();
    let kind = a.kind();
    let mine: Vec<&Row> = rows.iter().filter(|r| r.name == req.name).collect();
    if mine.is_empty() {
        return Err(format!("no \"{}\" in the measured file", req.name));
    }
    if let Some(r) = mine.iter().find(|r| r.cut) {
        return Err(cut_off(r));
    }
    if let Some((r, f)) = mine.iter().filter_map(|r| r.field.as_ref().map(|f| (*r, f))).find(|(_, f)| !f.known()) {
        return Err(format!("the unit \"{}\" of the field (line {}) is not known, so a point of the curve cannot be placed", f.raw, r.line));
    }
    let fielded: Vec<&Row> = mine.iter().copied().filter(|r| r.field.as_ref().is_some_and(|f| f.known() && (f.kind() == kind || f.on_axis()))).collect();
    if fielded.is_empty() {
        return Err(if mine.iter().all(|r| r.field.is_none()) {
            format!("the measured {} rows have no field point, the spec asks for fields {} to {}", req.name, fmt(a.v), b.show())
        } else {
            format!("the spec's fields are in {}, the measured fields are in another unit; no conversion is made", if b.raw.is_empty() { "normalized field".into() } else { b.raw.clone() })
        });
    }
    let inside: Vec<&Row> = fielded.iter().copied().filter(|r| {
        let f = r.field.as_ref().unwrap().base();
        (f >= a.base() || same(f, a.base())) && (f <= b.base() || same(f, b.base()))
    }).collect();
    let mut pts: Vec<(f64, f64, usize)> = vec![];
    for r in inside {
        let p = ri_percent(r)?;
        let f = r.field.as_ref().unwrap().base();
        if let Some(old) = pts.iter().find(|q| same(q.0, f)) {
            if !same(old.1, p) {
                return Err(format!("two different measurements for field {} (line {} and line {}); the file must say which one counts", fmt(f), old.2, r.line));
            }
        } else {
            pts.push((f, p, r.line));
        }
    }
    if pts.is_empty() {
        let mut all: Vec<f64> = fielded.iter().map(|r| r.field.as_ref().unwrap().base()).collect();
        return Err(format!("nothing was measured between field {} and {}; measured at {}; not extrapolated", a.show(), b.show(), list(&mut all)));
    }
    pts.sort_by(|x, y| x.0.total_cmp(&y.0));
    Ok(pts.into_iter().map(|p| (p.0, p.1)).collect())
}

fn judge_curve(req: &Req, rows: &[Row]) -> Verdict {
    let (place, what) = describe(req);
    let mut v = Verdict { place: vec![place], what, value: None, found: "not measured".into(), least: req.least, most: None, unit: "%".into(), answer: Answer::NotChecked(String::new()) };
    let pts = match curve_points(req, rows) {
        Ok(p) => p,
        Err(why) => {
            v.answer = Answer::NotChecked(why);
            return v;
        }
    };
    let (a, b) = req.span.as_ref().unwrap();
    let low = pts.iter().copied().fold(pts[0], |m, p| if p.1 < m.1 { p } else { m });
    v.value = Some(low.1);
    v.found = format!("lowest {} at field {} of {} measured points", beside(low.1, req.least, None, "%"), fmt(low.0), pts.len());
    let least = req.least.unwrap();
    if low.1 < least && !same(low.1, least) {
        v.answer = Answer::Crossed;
    } else if !same(pts[0].0, a.base()) || !same(pts[pts.len() - 1].0, b.base()) {
        v.answer = Answer::NotChecked(format!("the measured fields run {} to {}, the spec asks for {} to {}; the ends are not extrapolated (every point that was measured holds)", fmt(pts[0].0), fmt(pts[pts.len() - 1].0), a.show(), b.show()));
    } else if let Some(r) = rows.iter().find(|r| r.name == req.name && r.field.as_ref().is_none_or(|f| f.kind() != a.kind()) && ri_percent(r).map_or(true, |p| p < least && !same(p, least))) {
        // It may lie inside the range, and it would fail there.
        v.answer = Answer::NotChecked(format!("line {} gives {} {} without a field in the unit of the spec, so it cannot be placed in the range, and it does not hold; the points that can be placed do", r.line, fmt(r.value), r.unit.trim()));
    } else if let Some(h) = quarter_report::gaps::in_sweep(&pts.iter().map(|p| p.0).collect::<Vec<f64>>(), a.base(), b.base()) {
        v.answer = Answer::NotChecked(format!("no field is measured between {} and {}, where a point stands every {} beside it; every point that was measured holds, but a lower one may lie in that part", fmt(h.from), fmt(h.to), fmt(h.usual)));
    } else {
        v.answer = Answer::Held;
    }
    v
}

/// One measured point of a limit over the field.
struct Spot<'a> {
    /// Its field in the unit of the others. None for a point with a name, or one that cannot be placed.
    at: Option<f64>,
    /// In the unit of the limit.
    value: f64,
    row: &'a Row,
}

/// The measured points of a limit over the field, and those that cannot be placed in the range that the spec asks for. Over the whole field every point counts.
fn spots<'a>(req: &Req, rows: &'a [Row]) -> Result<(Vec<Spot<'a>>, Vec<Spot<'a>>), String> {
    let mine: Vec<&Row> = rows.iter().filter(|r| r.name == req.name).collect();
    if mine.is_empty() {
        return Err(format!("no \"{}\" in the measured file", req.name));
    }
    if let Some(r) = mine.iter().find(|r| r.cut) {
        return Err(cut_off(r));
    }
    if let Some((r, f)) = mine.iter().filter_map(|r| r.field.as_ref().map(|f| (*r, f))).find(|(_, f)| !f.known()) {
        return Err(format!("the unit \"{}\" of the field (line {}) is not known, so a point cannot be placed", f.raw, r.line));
    }
    let fields: Vec<&Val> = mine.iter().filter_map(|r| r.field.as_ref()).collect();
    let first = fields.iter().copied().find(|f| !f.on_axis());
    let kind = match &req.span {
        Some((_, b)) => b.kind(),
        None => first.and_then(|f| f.kind()),
    };
    if let (None, Some(one), Some(other)) = (&req.span, first, fields.iter().find(|f| f.kind() != kind && !f.on_axis())) {
        return Err(format!("the measured fields are in more than one unit ({} and {}); no conversion is made", one.show(), other.show()));
    }
    let (mut placed, mut loose): (Vec<Spot>, Vec<Spot>) = (vec![], vec![]);
    for &r in &mine {
        let at = r.field.as_ref().filter(|f| f.kind() == kind || f.on_axis()).map(|f| f.base());
        if let (Some((a, b)), Some(x)) = (&req.span, at) {
            let (a, b) = (a.base(), b.base());
            if (x < a && !same(x, a)) || (x > b && !same(x, b)) {
                continue;
            }
        }
        let value = in_dim(req, r)?;
        let twice = placed.iter().find(|o| match (o.at, at) {
            (Some(x), Some(y)) => same(x, y),
            (None, None) => r.label.is_some() && o.row.label == r.label,
            _ => false,
        });
        match twice {
            Some(o) if !same(o.value, value) => return Err(format!("two different measurements for one point (line {} and line {}); the file must say which one counts", o.row.line, r.line)),
            Some(_) => {}
            None if req.span.is_none() || at.is_some() => placed.push(Spot { at, value, row: r }),
            None => loose.push(Spot { at, value, row: r }),
        }
    }
    if let (true, Some((a, b))) = (placed.is_empty(), &req.span) {
        return Err(if fields.is_empty() {
            format!("the measured {} rows have no field point, the spec asks for fields {} to {}", req.name, fmt(a.v), b.show())
        } else if fields.iter().all(|f| f.kind() != kind) {
            format!("the spec's fields are in {}, the measured fields are in another unit; no conversion is made", if b.raw.is_empty() { "normalized field".into() } else { b.raw.clone() })
        } else {
            format!("nothing was measured between field {} and {}; not extrapolated", a.show(), b.show())
        });
    }
    Ok((placed, loose))
}

/// Why the points that were measured do not answer for the whole range, or for the whole field: they have to reach both ends of the field, with one between them.
fn uncovered(req: &Req, pts: &[Spot]) -> Option<String> {
    let mut at: Vec<f64> = pts.iter().filter_map(|p| p.at).collect();
    at.sort_by(f64::total_cmp);
    let fields = || pts.iter().filter_map(|p| p.row.field.as_ref()).filter(|f| !f.on_axis());
    let kind = match &req.span {
        Some((_, b)) => b.kind(),
        None => fields().next().and_then(|f| f.kind()),
    };
    let u = kind.map_or(String::new(), |d| format!(" {}", if d == Dim::Angle { "deg" } else { base_name(d) }));
    let (a, b) = match (&req.span, range_of(&at)) {
        (Some((a, b)), _) => (a.base(), b.base()),
        (None, None) => return Some("no measured point says how far from the axis it lies, and the name of a point does not either, so nothing shows that the ends of the field were measured. Write the field of each point, such as 0.7 or 15 deg".into()),
        (None, Some((least, most))) => {
            // A field without a unit is a part of the full field, and so is one in percent or as a fraction.
            let full = match kind {
                None => 1.,
                Some(Dim::Percent) => 100.,
                Some(_) => {
                    let Some(far) = fields().max_by(|x, y| x.base().abs().total_cmp(&y.base().abs())) else { return Some("no measured point has its field".into()) };
                    let end = Val { v: far.v.abs(), ..far.clone() }.show();
                    let start = if least < 0. { format!("-{end}") } else { "0".into() };
                    return Some(format!("the largest field that was measured is {}, and nothing says that the field ends there. Write its ends in the spec, such as fields {start} .. {end} (every point that was measured holds)", far.show()));
                }
            };
            if least < -full * (1. + 1e-9) || most > full * (1. + 1e-9) {
                let far = if most > -least { most } else { least };
                let (unit, hint) = if kind.is_none() { ("without a unit", "the unit in the field column, or ") } else { ("in %", "") };
                return Some(format!("a field {unit} is a part of the full field, 0 to {}{u}, and field {}{u} was measured; write {hint}the range in the spec: fields {} .. {}{u}", fmt(full), fmt(far), fmt(least.min(0.)), fmt(most)));
            }
            (if least < 0. { -full } else { 0. }, full)
        }
    };
    let run = range_of(&at);
    // On the axis the distortion is 0 by its meaning, and few reports have a row there. That is taken when the first field is not far from it.
    let longest = at.windows(2).map(|w| w[1] - w[0]).fold(0., f64::max);
    let first = at.iter().map(|x| x.abs()).fold(f64::INFINITY, f64::min);
    if req.name == "distortion" && a <= 0. && b >= 0. && first > 0. && first <= 2. * longest * (1. + 1e-9) {
        at.push(0.);
        at.sort_by(f64::total_cmp);
    }
    let (Some((from, to)), Some((least, most))) = (run, range_of(&at)) else {
        return Some("no measured point has a field in the unit of the spec".into());
    };
    let mut gone = vec![];
    if !same(least, a) {
        gone.push(format!("{} to {}{u}", fmt(a), fmt(least)));
    }
    if !same(most, b) {
        gone.push(format!("{} to {}{u}", fmt(most), fmt(b)));
    }
    if !gone.is_empty() {
        return Some(format!("the measured fields run {} to {}{u}, and {} to {}{u} is asked for: nothing was measured from {}, and the ends are not extrapolated (every point that was measured holds)", fmt(from), fmt(to), fmt(a), fmt(b), gone.join(" and from ")));
    }
    // For the same reason the axis says nothing of the distortion between the ends.
    let between = |x: f64| !same(x, a) && !same(x, b) && (req.name != "distortion" || x != 0.);
    if a < b && !at.iter().any(|x| between(*x)) {
        return Some("only the ends were measured, and a larger one may lie between them (every point that was measured holds)".into());
    }
    let h = quarter_report::gaps::in_sweep(&at, a, b)?;
    Some(format!("no field is measured between {} and {}{u}, where a point stands every {} beside it; every point that was measured holds, but a larger one may lie in that part", fmt(h.from), fmt(h.to), fmt(h.usual)))
}

/// The largest distortion or lateral color over the field: the measured point nearest to failing decides.
fn judge_over(req: &Req, rows: &[Row]) -> Verdict {
    let (place, what) = describe(req);
    let u = unit_label(req);
    let mut v = Verdict { place: vec![place], what, value: None, found: "not measured".into(), least: req.least, most: req.most, unit: u.into(), answer: Answer::NotChecked(String::new()) };
    let (pts, loose) = match spots(req, rows) {
        Ok(p) => p,
        Err(why) => {
            v.answer = Answer::NotChecked(why);
            return v;
        }
    };
    let size = |x: f64| if req.magnitude { x.abs() } else { x };
    let margin = |x: f64| req.least.map_or(f64::INFINITY, |l| size(x) - l).min(req.most.map_or(f64::INFINITY, |m| m - size(x)));
    let holds = |x: f64| req.least.is_none_or(|l| size(x) >= l || same(size(x), l)) && req.most.is_none_or(|m| size(x) <= m || same(size(x), m));
    let told = |x: f64| format!("{}{}", if req.magnitude && x < 0. { "-" } else { "" }, beside(size(x), req.least, req.most, u));
    let Some(worst) = pts.iter().min_by(|x, y| margin(x.value).total_cmp(&margin(y.value))) else {
        v.answer = Answer::NotChecked("no point was measured".into());
        return v;
    };
    let spot = match (&worst.row.field, &worst.row.label) {
        (Some(f), _) => format!("field {}", f.show()),
        (None, Some(l)) => format!("point {l}"),
        (None, None) => format!("line {}, which has no field", worst.row.line),
    };
    v.value = Some(size(worst.value));
    v.found = format!("{} {} at {spot} of {} measured point{}", if req.magnitude { "largest" } else { "worst" }, told(worst.value), pts.len(), if pts.len() == 1 { "" } else { "s" });
    if req.magnitude {
        v.found += &format!(", size {} compared", told(size(worst.value)));
    }
    v.answer = if !holds(worst.value) {
        Answer::Crossed
    } else if let Some(p) = loose.iter().find(|p| !holds(p.value)) {
        // It may lie inside the range, and it would fail there.
        Answer::NotChecked(format!("line {} gives {} {} without a field in the unit of the spec, so it cannot be placed in the range, and it does not hold; the points that can be placed do", p.row.line, fmt(p.row.value), p.row.unit.trim()))
    } else if let Some(why) = uncovered(req, &pts) {
        Answer::NotChecked(why)
    } else {
        Answer::Held
    };
    v
}

fn describe(r: &Req) -> (String, String) {
    match r.kind {
        Kind::Mtf => ("MTF".into(), format!("{}, field {}", r.freq.as_ref().unwrap().show(), r.field.as_ref().unwrap().show())),
        Kind::Distortion => ("Distortion".into(), format!("field {}", r.field.as_ref().unwrap().show())),
        Kind::LatColor => ("Lateral color".into(), format!("field {}", r.field.as_ref().unwrap().show())),
        Kind::OverField => {
            let what = r.span.as_ref().map_or("whole field".to_string(), |(a, b)| format!("fields {} to {}", fmt(a.v), b.show()));
            let quantity = if r.name == "distortion" { "Distortion" } else { "Lateral color" };
            (quantity.into(), what)
        }
        Kind::RelIllum => ("Relative illumination".into(), format!("field {}", r.field.as_ref().unwrap().show())),
        Kind::RelIllumCurve => {
            let (a, b) = r.span.as_ref().unwrap();
            ("Relative illumination".into(), format!("fields {} to {}", fmt(a.v), b.show()))
        }
        Kind::Bright | Kind::Uniform => bright::describe(r),
        Kind::Own => own::describe(r),
        Kind::Named => {
            let (a, b) = r.name.split_once(' ').map_or((r.name.as_str(), ""), |x| x);
            let cap = |s: &str| s.chars().take(1).flat_map(char::to_uppercase).chain(s.chars().skip(1)).collect::<String>();
            match a {
                "eyebox" => ("Eyebox".into(), b.into()),
                "eye" => ("Eye relief".into(), String::new()),
                _ => (cap(a), b.into()),
            }
        }
    }
}

fn unit_label(r: &Req) -> &'static str {
    if r.name == "lateral color" {
        return "µm"; // a colour fringe is micrometres: its numbers are held in them
    }
    r.dim.map_or("", |d| match d { Dim::Length => "mm", Dim::Angle => "°", Dim::Percent => "%", Dim::FreqMm => "lp/mm", Dim::FreqDeg => "cycles/degree", Dim::Luminance => "cd/m²", Dim::Illuminance => "lx", Dim::PixDeg => "ppd", Dim::Intensity => "cd", Dim::Flux => "lm" })
}

fn judge(req: &Req, rows: &[Row]) -> Verdict {
    if req.kind == Kind::RelIllumCurve {
        return judge_curve(req, rows);
    }
    if req.kind == Kind::OverField {
        return judge_over(req, rows);
    }
    if matches!(req.kind, Kind::Bright | Kind::Uniform) {
        return bright::judge(req, rows);
    }
    if req.kind == Kind::Own {
        return own::judge(req, rows);
    }
    let (place, what) = describe(req);
    let u = unit_label(req);
    let mut v = Verdict { place: vec![place], what, value: None, found: String::new(), least: req.least, most: req.most, unit: u.into(), answer: Answer::NotChecked(String::new()) };
    match find(req, rows) {
        Found::No(why) => {
            v.found = "not measured".into();
            v.answer = Answer::NotChecked(why);
        }
        Found::Numbers(list, doubt, note) => {
            // The size counts for a "<=" limit on distortion and on a tolerance.
            let size = |x: f64| if req.magnitude { x.abs() } else { x };
            let margin = |x: f64| req.least.map_or(f64::INFINITY, |l| size(x) - l).min(req.most.map_or(f64::INFINITY, |m| m - size(x)));
            // Worst case: with both orientations measured, the one nearer to failing (or already failing) decides.
            let mut pick = list[0];
            for g in &list[1..] {
                if margin(g.1) < margin(pick.1) {
                    pick = *g;
                }
            }
            let (orient, x) = pick;
            let judged = size(x);
            v.value = Some(judged);
            // The sign is no part of a size that is limited.
            let told = |x: f64| format!("{}{}", if req.magnitude && x < 0. { "-" } else { "" }, beside(size(x), req.least, req.most, u));
            v.found = if req.magnitude { format!("{}, size {} compared", told(x), told(judged)) } else { told(x) };
            if let Some(o) = orient {
                if list.len() > 1 {
                    let both: Vec<String> = list.iter().map(|g| format!("{} {}", g.0.map_or("", Orient::name), told(g.1))).collect();
                    v.found = format!("{}, {} sets the result: worst of {}", v.found, o.name(), both.join(" and "));
                } else {
                    v.found = format!("{}, {}", v.found, o.name());
                }
            }
            // A value equal to a limit holds, even when unit conversion left it one rounding step away (0.29 * 100).
            let held = req.least.is_none_or(|l| judged >= l || same(judged, l)) && req.most.is_none_or(|m| judged <= m || same(judged, m));
            v.found.push_str(&note);
            // The converted frequency was rounded: closer to the limit than that can move the MTF, nobody can say.
            let close = doubt > 0. && req.least.iter().chain(&req.most).any(|l| (judged - l).abs() <= doubt);
            v.answer = if close {
                Answer::NotChecked(format!("{} is too close to the limit: the measured frequency is rounded, and that can move the MTF by {}{note}", quarter_report::text(judged, u), fmt(doubt)))
            } else if let (true, None, [(Some(one), _)]) = (held, req.orient, list.as_slice()) {
                // A file that lost its last rows looks just like this, and the curve that is not there can be the worse one.
                let other = if *one == Orient::Tangential { Orient::Sagittal } else { Orient::Tangential };
                Answer::NotChecked(format!("only the {} MTF was measured at this point, and it holds. The spec names no orientation, so the {} one must hold too; if one is enough, name it in the spec line", one.name(), other.name()))
            } else if held {
                Answer::Held
            } else {
                Answer::Crossed
            };
        }
    }
    v
}

/// The place that a requirement of `bright` or `own` names, when it names one.
fn scope_asked(req: &Req) -> Option<&bright::Scope> {
    if let Some(b) = &req.bright {
        return Some(&b.scope);
    }
    match req.own.as_ref()? {
        own::Own::Ppd(s) | own::Own::White(_, _, s) | own::Own::Temperature(_, s) | own::Own::Strehl(s) | own::Own::StrehlFromRms(_, s) => Some(s),
        own::Own::Wave(w) => w.scope.as_ref(),
        own::Own::Meter(m) => Some(&m.scope),
        own::Own::Colour(..) | own::Own::Lens(_) => None,
    }
}

/// True for a row that this requirement is judged from: its quantity, at its point, frequency and orientation.
fn judged_from(req: &Req, r: &Row) -> bool {
    let name = r.name.as_str();
    let mine = match req.own.as_ref() {
        None => name == req.name,
        Some(own::Own::Ppd(_)) => name == "pixels per degree",
        Some(own::Own::White(..) | own::Own::Colour(..) | own::Own::Temperature(..)) => name.starts_with("chromaticity "),
        Some(own::Own::StrehlFromRms(..)) => name == "wavefront error rms",
        Some(own::Own::Meter(m)) => {
            name == m.name
                || match m.name {
                    "contrast ratio" => matches!(name, "white luminance" | "black luminance"),
                    "ghost level" => matches!(name, "ghost luminance" | "image luminance"),
                    "chief ray angle mismatch" => matches!(name, "lens chief ray angle" | "sensor chief ray angle"),
                    "waveguide efficiency" => matches!(name, "luminance" | "input flux"),
                    _ => false,
                }
        }
        Some(_) => name == req.name,
    };
    let at_field = req.field.as_ref().is_none_or(|w| r.field.as_ref().is_some_and(|f| f.kind() == w.kind() && same(f.base(), w.base())));
    let at_point = match scope_asked(req) {
        // A row with no point (an input flux) is about every point.
        Some(bright::Scope::Point(want, _)) => bright::row_point(r).is_none_or(|(p, _)| bright::same_point(&p, want)),
        _ => true,
    };
    // A frequency in another unit may be converted later, so only one that is known to differ is left out.
    let at_freq = match (&req.freq, &r.freq) {
        (Some(w), Some(f)) => f.kind() != w.kind() || same(f.base(), w.base()),
        _ => true,
    };
    mine && at_field && at_point && at_freq && req.orient.is_none_or(|o| r.orient == Some(o))
}

/// True for a row whose defocus column says anything else than 0. An empty cell is a row in focus.
fn out_of_focus(r: &Row) -> bool {
    let c = r.col("defocus").trim();
    !c.is_empty() && Val::parse(c).is_none_or(|d| d.v != 0.)
}

/// True for two rows of one quantity at one point, frequency and orientation, under the same conditions but the focus.
fn same_spot(a: &Row, b: &Row) -> bool {
    let at = |x: &Option<Val>, y: &Option<Val>| match (x, y) {
        (None, None) => true,
        (Some(x), Some(y)) => x.kind() == y.kind() && same(x.base(), y.base()),
        _ => false,
    };
    // Said the same way, or the same number: 550 nm in focus says nothing of 650 nm.
    let alike = |k: &str| {
        let (x, y) = (a.col(k).trim(), b.col(k).trim());
        x == y || matches!((Val::parse(x), Val::parse(y)), (Some(x), Some(y)) if x.kind().is_some() && x.kind() == y.kind() && same(x.base(), y.base()))
    };
    ["wavelength", "temperature", "radius", "ray", "part"].into_iter().all(alike) && a.name == b.name && a.orient == b.orient && a.label == b.label && at(&a.field, &b.field) && at(&a.freq, &b.freq)
}

/// Columns that change what a number means and that a spec line cannot ask for. A row out of focus is not judged: it is left out
/// when the file has a row in focus at the same spot, as a file through the focus has, and else nothing is judged. The other
/// conditions are named beside the result, so that a PASS says at which wavelength it was reached.
fn judge_conditions(req: &Req, rows: &[Row]) -> Verdict {
    let mine: Vec<&Row> = rows.iter().filter(|r| judged_from(req, r)).collect();
    // A row that may be cut stays, so that the judge still sees it and says so.
    let away: Vec<&Row> = mine.iter().copied().filter(|r| out_of_focus(r) && !r.cut).collect();
    if let Some(r) = away.iter().find(|r| Val::parse(r.col("defocus").trim()).is_none() || !mine.iter().any(|o| !out_of_focus(o) && same_spot(o, r))) {
        let mut v = judge(req, rows);
        v.value = None;
        v.found = "not judged".into();
        v.answer = Answer::NotChecked(format!("line {} was measured at a defocus of {}, the spec asks for the value in focus, and the file has no row in focus to take in its place; add one with 0 mm or an empty cell in the defocus column", r.line, r.col("defocus").trim()));
        return v;
    }
    let left_out: Vec<usize> = away.iter().map(|r| r.line).collect();
    // Row by row and not by its line: in a table with a layout one line has the columns in focus and those out of it.
    let rows: Vec<Row> = rows.iter().filter(|r| !(judged_from(req, r) && out_of_focus(r) && !r.cut)).cloned().collect();
    let mut v = judge(req, &rows);
    if !left_out.is_empty() && matches!(v.answer, Answer::Held | Answer::Crossed) {
        v.found = format!("{}, in focus (rows at a defocus were left out: {})", v.found, left_out.len());
    }
    let mine: Vec<&Row> = rows.iter().filter(|r| judged_from(req, r)).collect();
    // A wavefront error says its wavelength itself, and a surface quantity may ask for one.
    let told = match &req.own {
        Some(own::Own::Wave(_) | own::Own::StrehlFromRms(..)) => true,
        Some(own::Own::Meter(m)) => m.at.is_some(),
        _ => false,
    };
    let mut said: Vec<String> = vec![];
    for k in ["wavelength", "temperature", "radius", "ray"] {
        let mut seen: Vec<&str> = vec![];
        for c in mine.iter().map(|r| r.col(k).trim()).filter(|c| !c.is_empty()) {
            if !seen.contains(&c) {
                seen.push(c);
            }
        }
        if !seen.is_empty() && !(told && k == "wavelength") {
            said.push(format!("{k} {}", seen.join(" and ")));
        }
    }
    if !said.is_empty() && matches!(v.answer, Answer::Held | Answer::Crossed) {
        v.found = format!("{}, measured at {}, which the spec does not ask for", v.found, said.join(", "));
    }
    v
}

/// The eye that a row names.
fn eye_of(r: &Row) -> Option<&'static str> {
    match norm(r.col("eye")).as_str() {
        "left" | "l" => Some("left"),
        "right" | "r" => Some("right"),
        _ => None,
    }
}

/// A file with an eye column is judged eye by eye, as a file with parts is, and both eyes must hold.
fn judge_eyes(req: &Req, rows: &[Row]) -> Verdict {
    let mine: Vec<&Row> = rows.iter().filter(|r| judged_from(req, r)).collect();
    if mine.iter().all(|r| r.col("eye").trim().is_empty()) {
        return judge_conditions(req, rows);
    }
    // One input flux with no eye was put into both.
    let known = |r: &Row| eye_of(r).is_some() || (r.name == "input flux" && r.col("eye").trim().is_empty());
    if let Some(r) = mine.iter().find(|r| !known(r)) {
        let mut v = judge(req, rows);
        v.value = None;
        v.found = "not judged".into();
        v.answer = Answer::NotChecked(format!("the eye column of line {} says \"{}\" and other rows name an eye or should; write left or right on every row of this quantity", r.line, r.col("eye").trim()));
        return v;
    }
    let eyes: Vec<&str> = ["left", "right"].into_iter().filter(|e| mine.iter().any(|r| eye_of(r) == Some(*e))).collect();
    let judged: Vec<(String, Verdict)> = eyes.iter().map(|e| {
        let theirs: Vec<Row> = rows.iter().filter(|r| r.col("eye").trim().is_empty() || eye_of(r) == Some(*e)).cloned().collect();
        (format!("{e} eye"), judge_conditions(req, &theirs))
    }).collect();
    let mut v = all_hold(&judged, "eyes");
    if eyes.len() == 1 && v.answer == Answer::Held {
        let (one, other) = if eyes[0] == "left" { ("left", "right") } else { ("right", "left") };
        v.value = None;
        v.answer = Answer::NotChecked(format!("only the {one} eye was measured, and it holds; the {other} eye must hold too. For a part with one eye leave the eye column empty"));
    }
    v
}

/// One verdict for several units, builds or eyes that must each hold: any FAIL fails, any open one leaves it open. The value and
/// the first words are those of the one that decides: of those that fail, or when all hold of all, the least margin for its limit.
fn all_hold(parts: &[(String, Verdict)], kind: &str) -> Verdict {
    let margin = |i: usize| { let v = &parts[i].1; v.value.map_or(f64::INFINITY, |x| room(x, v.least, v.most)) };
    let nearest = |answer: Answer| (0..parts.len()).filter(|i| parts[*i].1.answer == answer).min_by(|a, b| margin(*a).total_cmp(&margin(*b)));
    let found: Vec<(String, String)> = parts.iter().map(|p| (p.0.clone(), p.1.found.clone())).collect();
    let open: Vec<String> = parts.iter().filter_map(|p| if let Answer::NotChecked(w) = &p.1.answer { Some(format!("{}: {w}", p.0)) } else { None }).collect();
    let judged = parts.len() - open.len();
    match nearest(Answer::Crossed).or_else(|| if open.is_empty() { nearest(Answer::Held) } else { None }) {
        Some(i) => Verdict { found: deciding_first(i, &found, judged, kind), ..parts[i].1.clone() },
        None => Verdict { value: None, found: found.iter().map(|p| format!("{}: {}", p.0, p.1)).collect::<Vec<_>>().join("; "), answer: Answer::NotChecked(open.join("; ")), ..parts[0].1.clone() },
    }
}

/// A file with a part column (two units, two builds) is judged part by part, each from its own rows, and every part must
/// hold: any FAIL fails, any open part leaves the requirement open. The lens jobs split by part themselves.
fn judge_parts(req: &Req, rows: &[Row]) -> Verdict {
    if matches!(req.own, Some(own::Own::Lens(_))) {
        return judge(req, rows);
    }
    let mut names: Vec<&str> = vec![];
    for r in rows {
        let p = r.col("part").trim();
        if !p.is_empty() && !names.contains(&p) {
            names.push(p);
        }
    }
    if names.is_empty() {
        return judge_eyes(req, rows);
    }
    if let Some(x) = rows.iter().find(|x| x.col("part").trim().is_empty()) {
        let mut v = judge(req, rows);
        v.value = None;
        v.found = "not judged".into();
        v.answer = Answer::NotChecked(format!("the file has a part column and line {} has no part, so its rows cannot be given to a unit or a build; fill the part column on every row", x.line));
        return v;
    }
    let parts: Vec<(String, Verdict)> = names.iter().map(|n| {
        let mine: Vec<Row> = rows.iter().filter(|x| x.col("part").trim() == *n).cloned().collect();
        (format!("part {n}"), judge_eyes(req, &mine))
    }).collect();
    all_hold(&parts, "parts")
}

// ---------------------------------------------------------------- the report

/// A spec against a measured file that names its own columns.
pub fn check(spec_name: &str, spec_text: &str, meas_name: &str, meas_text: &str) -> Result<Report, String> {
    check_with(spec_name, spec_text, meas_name, meas_text, None)
}

/// A spec against a measured file, or against a table with the name and the text of its layout.
pub fn check_with(spec_name: &str, spec_text: &str, meas_name: &str, meas_text: &str, with: Option<(&str, &str)>) -> Result<Report, String> {
    let (reqs, focal) = parse_spec(spec_text).map_err(|e| format!("{spec_name}: {}", if is_spec_with_tabs(spec_text) { TABS.to_string() } else { e }))?;
    let mut table = match with {
        Some((name, text)) => {
            let l = layout::parse(text).map_err(|e| format!("{name}: {e}"))?;
            let read = layout::read(&l, meas_text).map_err(|e| format!("{meas_name}: {e}"))?;
            Some((name, text, l, read))
        }
        None => None,
    };
    let (rows, gaps) = match table.as_mut() {
        Some(t) => (std::mem::take(&mut t.3.rows), std::mem::take(&mut t.3.gaps)),
        None => (parse_measured(meas_text).map_err(|e| format!("{meas_name}: {e}"))?, vec![]),
    };
    // Names that no requirement has. One that is close to a quantity of the spec leaves that requirement open.
    let strays = names::strays(&reqs, rows.iter().chain(gaps.iter().map(|g| &g.row)));
    let mut verdicts: Vec<Verdict> = reqs.iter().map(|r| names::with_strays(r, layout::with_gaps(r, judge_parts(r, &rows), &gaps), &strays, with.is_some())).collect();
    if let Some(v) = verdicts.last_mut().filter(|_| may_be_cut(spec_text)) {
        v.answer = Answer::NotChecked("this is the last line of the spec and it has no line end, so its limit may be cut (0.35 kept as 0.3). Export the spec again, or add a line end if it is whole".into());
    }
    // A spec cut before ", 9 points" asks less than the whole one, and what is left of the line reads well.
    let counted = reqs.last().and_then(|q| q.bright.as_ref()).is_some_and(|b| matches!(b.scope, bright::Scope::Whole(None) | bright::Scope::Uniform(None)));
    if let Some(v) = verdicts.last_mut().filter(|v| counted && v.answer == Answer::Held && !spec_text.ends_with(char::is_whitespace) && !is_comment(spec_text.lines().last().unwrap_or("").trim())) {
        v.answer = Answer::NotChecked("this is the last line of the spec and it has no line end, so the number of points may be cut off it (\", 9 points\"). Export the spec again, or add a line end if it is whole".into());
    }
    let base = |p: &str| p.rsplit(['/', '\\']).next().unwrap_or(p).to_string();
    let mut r = Report {
        title: format!("Optics check: {} against {}", base(meas_name), base(spec_name)),
        made_by: format!("Wave {}, optics spec check", env!("CARGO_PKG_VERSION")),
        date: quarter_report::today(),
        summary: format!("{} requirements read from {}, {} measured rows read from {}.", reqs.len(), base(spec_name), rows.len(), base(meas_name)),
        places: vec!["Quantity".into()],
        verdicts,
        margins: true,
        sources: vec![Source { name: base(spec_name), sha256: quarter_report::sha256(spec_text.as_bytes()) }, Source { name: base(meas_name), sha256: quarter_report::sha256(meas_text.as_bytes()) }],
        how: vec![
            "A requirement is held only against a number measured at exactly its spatial frequency and field point. Nothing is interpolated or extrapolated.".into(),
            "lp/mm and cycles/mm are one unit. Cycles per degree is another. The two are converted only with a focal length that the spec states, and only on the axis: cycles/degree = lp/mm x focal length in mm x pi / 180. A rounded frequency is the same point within one part in a thousand, and what that can do to the MTF goes into the doubt.".into(),
            "Distortion and a tolerance with a <= limit are judged by their size, so -2.5 % fails a limit of 2 %. The sign is shown.".into(),
            "A limit on distortion or lateral color over a range of fields or the whole field is held at every measured point, and the worst one decides and is named. It passes only when the ends and a point between them were measured and no part of a sweep is missing. A field without a unit goes from 0 to 1, and one in % from 0 to 100. For a field in another unit, such as degrees, the spec has to state the range. On the axis the distortion is 0 by its meaning, so that row may be missing when the first field is near it. Between the points nothing is known.".into(),
            "MTF with an orientation column (tangential or sagittal) is judged per orientation. A requirement with no orientation must hold for both: the worse one decides and is named, and when only one was measured, a pass is Not checked.".into(),
            "Relative illumination is judged from the percent (or fraction) that was measured at exactly the field point. Over a range, the lowest measured point decides; a range whose ends were not measured is Not checked unless a measured point already fails.".into(),
            "Lateral color is judged by its size at exactly the field point, in a length (um or mm); an angle is never converted into one. Its sign is shown.".into(),
            "Luminance (cd/m², also nits) and illuminance (lux) are different quantities and are never converted into each other. Over the whole field every measured point must hold and the worst one decides and is named.".into(),
            "Uniformity is the lowest measured point divided by the highest, in percent (min/max). A spec must say so: other definitions give other numbers. Fewer distinct points than the spec asks for, or fewer than 2, is Not checked.".into(),
            "Margin is the distance to the nearer limit: positive when it holds, negative when it fails.".into(),
        ],
        last_word: "This compares numbers that someone measured or exported with a written spec. It does not trace rays, check how the measurement was made, or decide whether the design is good.".into(),
        unproven: vec![("CSV exports of optical design and lab tools".into(), "none was tried: the files held so far are made-up examples".into())],
        ..Report::default()
    };
    r.settings = vec![("Matching".into(), "exact frequency and field, no interpolation".into())];
    if let Some(f) = focal {
        r.settings.push(("Focal length, as the spec states it".into(), format!("{} mm", fmt(f))));
    }
    r.how.extend(own::how(&reqs));
    names::on_report(&mut r, &strays, &base(meas_name));
    if let Some((name, text, l, read)) = &table {
        r.summary = format!("{} requirements read from {}, {} measured numbers in {} rows read from {} with the layout {}.", reqs.len(), base(spec_name), rows.len(), read.lines, base(meas_name), base(name));
        layout::on_report(&mut r, l, read, &base(meas_name), &base(name));
        r.sources.push(Source { name: base(name), sha256: quarter_report::sha256(text.as_bytes()) });
    }
    Ok(r)
}

// The reader of UTF-8 and UTF-16 text files. It is shared with the other apps.
pub use quarter_report::text_of;

/// Puts the SHA-256 of the files on the report, as they are on the disk. `check` has only their text, and the text of a UTF-16
/// file has different bytes. In the order of the report: the spec, the measured file, the layout, the sign-off. None: the hash
/// of the text stays.
pub fn put_hashes(r: &mut Report, of_files: &[Option<&str>]) {
    for (s, sum) in r.sources.iter_mut().zip(of_files) {
        if let Some(sum) = sum {
            s.sha256 = sum.to_string();
        }
    }
}

/// True for one line that reads as a requirement of a spec, with its limit.
pub fn is_requirement(line: &str) -> bool {
    parse_spec(line).is_ok()
}

/// True for a text whose first line begins as a line of a spec does, also when the rest of that line is wrong. A table begins
/// with a heading or with what the bench wrote above it.
pub fn starts_like_spec(text: &str) -> bool {
    let first = text.lines().map(|l| l.trim().trim_start_matches('\u{feff}').trim_start()).find(|l| !blank_row(l) && !is_comment(l));
    first.is_some_and(|l| !l.contains('\t') && !parse_spec(l).is_err_and(|e| e.contains("is not a requirement Wave knows")))
}

fn result_line(v: &Verdict) -> String {
    let name = format!("{} {}", v.place.join(" "), v.what).trim().to_string();
    let limit = v.range();
    match &v.answer {
        Answer::NotChecked(why) => format!("Not checked  {name}: {why}"),
        a => format!("{:<12} {name}: {}, limit {limit}, margin {}", a.word(), v.found, v.margin_text()),
    }
}

pub fn text(r: &Report) -> String {
    let mut out = format!("{}\n{}\n\n", if r.headline().is_empty() { "No requirements".into() } else { r.headline() }, r.score());
    // A number at the wrong point is the danger of a table, so what each column was read as is above the results.
    if let Some((title, all)) = layout::columns(r) {
        out.push_str(&format!("{title}:\n"));
        for (heading, what) in all {
            out.push_str(&format!("  {heading}: {what}\n"));
        }
        out.push('\n');
    }
    for v in &r.verdicts {
        out.push_str(&result_line(v));
        out.push('\n');
    }
    if let Some((title, all)) = names::listed(r) {
        out.push_str(&format!("\n{title}:\n"));
        for (name, why) in all {
            out.push_str(&format!("  \"{name}\": {why}\n"));
        }
    }
    if r.sign.is_some() {
        out.push('\n');
        for l in quarter_report::sign::statement(r).into_iter().chain(r.sign_text()) {
            out.push_str(&l);
            out.push('\n');
        }
    }
    out
}

pub fn json(r: &Report) -> Value {
    let results: Vec<Value> = r
        .verdicts
        .iter()
        .map(|v| {
            let m = v.margin();
            json!({
                "requirement": format!("{} {}", v.place.join(" "), v.what).trim(),
                "result": v.answer.word(),
                "value": v.value,
                "found": v.found,
                "least": v.least,
                "most": v.most,
                "unit": v.unit,
                "margin": m.map(|m| m.amount),
                "margin_percent": m.and_then(|m| m.percent),
                "reason": v.answer.why(),
            })
        })
        .collect();
    let mut j = json!({ "summary": r.headline(), "score": r.score(), "exit_code": r.exit_code(), "results": results });
    if let Some((_, all)) = layout::columns(r) {
        j["columns"] = all.into_iter().map(|(heading, what)| json!({ "column": heading.strip_prefix('"').and_then(|h| h.strip_suffix('"')).unwrap_or(heading), "read_as": what })).collect();
    }
    if let Some((_, all)) = names::listed(r) {
        j["not_used"] = all.into_iter().map(|(name, why)| json!({ "quantity": name, "reason": why })).collect();
    }
    if let Some(s) = &r.sign {
        j["statement"] = json!(quarter_report::sign::statement(r));
        j["signers"] = s.signers.iter().map(|s| json!({ "role": s.role, "name": s.name, "date": s.date })).collect();
    }
    j
}

/// Puts the names, dates and statement that people typed in a sign-off file on the report. They change no result.
pub fn sign(r: &mut Report, name: &str, text: &str) -> Result<(), String> {
    quarter_report::sign::put(r, name, text, "Wave")
}

// ---------------------------------------------------------------- the command

pub fn run(args: &[String]) -> Outcome {
    // The help of a command comes before anything else: no file is read or written then.
    if cmd::wants_help(args) && args.first().is_some_and(|a| !a.starts_with('-')) {
        return help::of(args);
    }
    dispatch(args)
}

fn dispatch(args: &[String]) -> Outcome {
    // calc lines carry negative numbers ("lens -50 mm"), so they are read before the options below.
    if args.first().is_some_and(|a| a == "calc") {
        return optics::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "sensor" || a == "sum") {
        return sums::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "antenna") {
        return antenna::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "pattern") {
        return pattern::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "link") {
        return link::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "linewidth") {
        return linewidth::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "grating") {
        return grating::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "extinction") {
        return extinction::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "layer") {
        return layer::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "dispersion") {
        return dispersion::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "nyquist") {
        return nyquist::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "coating") {
        return coating::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "emissions") {
        return emissions::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "conventions") {
        return conventions::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "compare") {
        return compare::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "spread") {
        return spread::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "zernike") {
        return zernike::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "exclusion") {
        return stray::exclusion(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "glare") {
        return stray::glare(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "swim") {
        return swim::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "eyebox") {
        return eyebox::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "calibrate") {
        return calibrate::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "spectrometer") {
        return spectro::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "sensitivity") {
        return sensitivity::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "trace") {
        return trace::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "align") {
        return align::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "measure") {
        return measure::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "snr") {
        return snr::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "photometry") {
        return photo::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "glasses") {
        return pick::glasses(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "sensors") {
        return pick::sensors(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "fill") {
        return fill::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "vergence") {
        return vergence::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "pupil") {
        return pupil::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "reconcile") {
        return reconcile::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "tolerances") {
        return tolerances::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "warp") {
        return warp::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "sag") {
        return sag::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "zmx") {
        return zmx::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "rays") {
        return rays::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "prescription") {
        return prescription::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "glass-swap") {
        return swap::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "ghosts") {
        return ghosts::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "tolerate") {
        return tolerate::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "merit") {
        return design::run_merit(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "optimize") {
        return design::run_optimize(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "iso") {
        return iso::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "edge") {
        return edge::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "freeform") {
        return freeform::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "figure") {
        return figure::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "colour") {
        return colour::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "shack") {
        return shack::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "stress") {
        return stress::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "materials") {
        return materials::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "multilayer") {
        return multilayer::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "doe") {
        return doe::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "cost") {
        return cost::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "quote") {
        return cost::run_quote(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "start") {
        return library::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "history") {
        return history::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "pack") {
        return pack::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "configs") {
        return configs::run(&args[1..]);
    }
    let mut files: Vec<&str> = vec![];
    let mut want_json = false;
    let mut to: Vec<&str> = vec![];
    let mut signed: Option<&str> = None;
    let mut with: Option<&str> = None;
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "--help" | "-h" => return Outcome { stdout: HELP.into(), ..Outcome::default() },
            "--version" | "-V" => return Outcome { stdout: format!("wave {} ({})\n", env!("CARGO_PKG_VERSION"), env!("WAVEFRONT_COMMIT")), ..Outcome::default() },
            "--json" => want_json = true,
            "--to" => {
                i += 1;
                match args.get(i) {
                    Some(p) => to.push(p),
                    None => return fail("--to takes a file name ending in .html or .xlsx"),
                }
            }
            "--sign" => {
                i += 1;
                match args.get(i) {
                    Some(p) if signed.is_none() => signed = Some(p),
                    Some(_) => return fail("--sign is given twice"),
                    None => return fail("--sign takes the file with the names and dates, such as signoff.txt"),
                }
            }
            "--layout" => {
                i += 1;
                match args.get(i) {
                    Some(p) if with.is_none() => with = Some(p),
                    Some(_) => return fail("--layout is given twice"),
                    None => return fail("--layout needs the file that names the columns of the table, such as layout.txt"),
                }
            }
            _ if a.starts_with('-') && a != "-" => return fail(&format!("unknown option {a}\nTry: wave --help")),
            _ => files.push(a),
        }
        i += 1;
    }
    for t in &to {
        let l = t.to_lowercase();
        if !(l.ends_with(".html") || l.ends_with(".htm") || l.ends_with(".xlsx")) {
            return fail(&format!("--to {t}: the file must end in .html or .xlsx"));
        }
    }
    let [verb, spec, meas] = files.as_slice() else {
        return fail("usage: wave check SPEC.csv MEASURED.csv [--layout layout.txt] [--sign signoff.txt] [--json] [--to report.html|.xlsx]");
    };
    if *verb != "check" {
        return fail(&format!("\"{verb}\" is not a command; the command is: check"));
    }
    // The text of a file, and the SHA-256 of its bytes as they are.
    let read = |p: &str| {
        opened::note(std::path::Path::new(p));
        let b = quarter_report::read_file(p, crate::LARGEST_FILE).map_err(|e| format!("{p}: {e}"))?;
        let sum = quarter_report::sha256(&b);
        text_of(p, b).map(|t| (t, sum))
    };
    let (st, mt) = match (read(spec), read(meas)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return fail(&e),
    };
    let lt = match with.map(read).transpose() {
        Ok(l) => l,
        Err(e) => return fail(&e),
    };
    if [Some(*spec), Some(*meas), with].into_iter().flatten().any(|p| p.to_lowercase().ends_with(".xlsx")) {
        return fail("Excel files are not read; save them as CSV");
    }
    let mut report = match check_with(spec, &st.0, meas, &mt.0, with.zip(lt.as_ref().map(|l| l.0.as_str()))) {
        Ok(r) => r,
        Err(e) => return fail(&e),
    };
    let mut sums = vec![Some(st.1), Some(mt.1)];
    sums.extend(lt.map(|l| Some(l.1)));
    if let Some(p) = signed {
        match read(p).and_then(|(t, sum)| sign(&mut report, p, &t).map(|()| sum)) {
            Ok(sum) => sums.push(Some(sum)),
            Err(e) => return fail(&e),
        }
    }
    put_hashes(&mut report, &sums.iter().map(Option::as_deref).collect::<Vec<_>>());
    for t in &to {
        let bytes: Result<Vec<u8>, String> = if t.to_lowercase().ends_with(".xlsx") { quarter_report::book::book(&report) } else { Ok(quarter_report::page::page(&report).into_bytes()) };
        match bytes.and_then(|b| quarter_versions::whole(std::path::Path::new(t), b).map_err(|e| e.to_string())) {
            Ok(()) => {}
            Err(e) => return fail(&format!("{t} could not be written: {e}")),
        }
    }
    let code = report.exit_code() as u8;
    let stdout = if want_json { format!("{}\n", json(&report)) } else { text(&report) };
    Outcome { stdout, stderr: String::new(), code }
}
