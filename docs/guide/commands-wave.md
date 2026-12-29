# Wave: every command

The command line of Wave, as the program itself lists it. Type `wave --help` to print it, and what the files look like. `wave COMMAND --help` says what one command takes, with an example.

In a plain folder on Windows it is `Wave\cli\wave.exe`; after an installer it is `%LOCALAPPDATA%\Programs\Quarter\Wave\cli\wave.exe`. On a Mac it is `Wave.app/Contents/MacOS/cli/wave`, and on Linux `Wave/cli/wave`. Nothing is added to your PATH: name the whole path.

Exit codes: 0 passed or the same, 1 different or failed, 2 refused or could not run, 3 a limit failed, 5 something was not checked. Where a line in the list gives others, that line counts.

## New on 24 December 2026

These have not been through a full test run yet. Check their answers by hand, and [report what is wrong](report.md).

`colour`, `configs`, `conventions`, `cost`, `doe`, `edge`, `figure`, `freeform`, `ghosts`, `glass-swap`, `history`, `iso`, `materials`, `merit`, `multilayer`, `optimize`, `pack`, `prescription`, `quote`, `rays`, `shack`, `start`, `stress`, `tolerances`, `tolerate`, `warp`

## The list

Put everything behind the command word and the names of its files in one pair of quotes, as in `wave sensor "snr, signal 5000 e, ..., snr >= 36 dB"`. The list leaves the quotes out. Without them the command line takes `>` and `<` for orders to write into a file or to read one, and the limit is lost.

```text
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
```

Back to [Wave: how to](wave.md) and [getting started](start-wave.md).
