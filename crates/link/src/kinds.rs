//! Which Quarter app a file belongs to. The name decides where a name is enough; a table is read by its header.

use std::path::Path;

use quarter_shell::theme::AppId;

/// The files the apps know, in the words a person uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Schematic,
    Board,
    Netlist,
    Waves,
    /// Parts of a circuit, by reference designator.
    CircuitParts,
    /// Samples from an oscilloscope.
    Capture,
    FlightLog,
    Model,
    /// A mesh: STL, OBJ or 3MF.
    Solid,
    /// A part drawn in Statics, as text.
    Drawn,
    /// Parts of a machine, by part number.
    MachineParts,
    /// An aircraft designed in Pilot, as text.
    Aircraft,
    /// OpenRocket's file, which is Pilot's own for rockets.
    Rocket,
    Metrics,
    Notebook,
    Table,
    /// A Logix export, L5X.
    PlcProgram,
    /// A motor test of Control, as text.
    MotorTest,
    /// What an optical part must do, one requirement on a line: a spec that Wave checks against.
    OpticsSpec,
    /// Measured points of an optical part, by quantity.
    OpticsMeasured,
    /// What one app hands to another, `NAME.quarter.txt`: for the app on its `for` line.
    Handover(AppId),
}

impl Kind {
    pub fn app(self) -> AppId {
        match self {
            Kind::Schematic | Kind::Board | Kind::Netlist | Kind::Waves | Kind::CircuitParts | Kind::Capture => AppId::Voltage,
            Kind::FlightLog | Kind::Aircraft | Kind::Rocket => AppId::Pilot,
            Kind::Model | Kind::Solid | Kind::Drawn | Kind::MachineParts => AppId::Statics,
            Kind::Metrics | Kind::Notebook | Kind::Table => AppId::Entropy,
            Kind::PlcProgram | Kind::MotorTest => AppId::Control,
            Kind::OpticsSpec | Kind::OpticsMeasured => AppId::Wave,
            Kind::Handover(app) => app,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Schematic => "schematic",
            Kind::Board => "circuit board",
            Kind::Netlist => "netlist",
            Kind::Waves => "waveforms",
            Kind::CircuitParts => "circuit parts list",
            Kind::Capture => "scope capture",
            Kind::FlightLog => "flight log",
            Kind::Model => "3D model",
            Kind::Solid => "3D part",
            Kind::Drawn => "drawn part",
            Kind::MachineParts => "parts list",
            Kind::Aircraft => "aircraft",
            Kind::Rocket => "rocket",
            Kind::Metrics => "run results",
            Kind::Notebook => "notebook",
            Kind::Table => "data table",
            Kind::PlcProgram => "PLC program",
            Kind::MotorTest => "motor test",
            Kind::OpticsSpec => "optics spec",
            Kind::OpticsMeasured => "optics measurement",
            Kind::Handover(_) => "handover",
        }
    }
}

/// What a file is. `head` is how it begins: a few lines are enough, and it may be empty when only the name is known.
/// `None` is a file for Kernel itself, or one nobody here can say more about than its lines do.
pub fn kind_of(path: &Path, head: &[u8]) -> Option<Kind> {
    if head.starts_with(b"ULog\x01\x12\x35") {
        return Some(Kind::FlightLog);
    }
    if crate::handover::named(path) {
        return handed_to(head).map(Kind::Handover);
    }
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    let name = path.file_stem()?.to_string_lossy().to_ascii_lowercase();
    Some(match ext.as_str() {
        "kicad_sch" | "schdoc" => Kind::Schematic,
        // LTspice's ending is also that of a signature file.
        "asc" if head.starts_with(b"Version") => Kind::Schematic,
        "kicad_pcb" | "brd" | "pcbdoc" => Kind::Board,
        "cir" | "spice" | "sp" | "net" => Kind::Netlist,
        "vcd" | "fst" | "ghw" => Kind::Waves,
        "ulg" | "mcap" => Kind::FlightLog,
        "bag" if head.starts_with(b"#ROSBAG") => Kind::FlightLog,
        "step" | "stp" | "p21" => Kind::Model,
        "stl" | "3mf" => Kind::Solid,
        // Half a download has this ending too.
        "part" if head.windows(8).any(|w| w == b"[[step]]") || head.starts_with(b"name = ") => Kind::Drawn,
        "plane" => Kind::Aircraft,
        "ork" => Kind::Rocket,
        // A compiler's object files have this ending too.
        "obj" if head.starts_with(b"v ") || head.windows(3).any(|w| w == b"\nv ") => Kind::Solid,
        "parquet" | "feather" | "arrow" => Kind::Table,
        "ipynb" => Kind::Notebook,
        "l5x" => Kind::PlcProgram,
        // Debian packages have a file of this ending too.
        "control" if head.windows(6).any(|w| w == b"[code]" || w == b"[[join") => Kind::MotorTest,
        "csv" | "tsv" => table(&String::from_utf8_lossy(head))?,
        "json" if ["metric", "result", "eval", "bench", "score"].iter().any(|w| name.contains(w)) => Kind::Metrics,
        _ => return None,
    })
}

/// The app on the `for` line of a handover file. None when the head is not one, or names no app.
fn handed_to(head: &[u8]) -> Option<AppId> {
    let text = String::from_utf8_lossy(head);
    let mut lines = text.lines();
    lines.next()?.strip_prefix("quarter handover ")?;
    let name = lines.take(40).find_map(|l| l.strip_prefix("for\t"))?.trim();
    AppId::ALL.into_iter().find(|a| a.name().eq_ignore_ascii_case(name))
}

const CIRCUIT: &[&str] = &["reference", "references", "ref", "refs", "designator", "designators", "refdes", "footprint"];
const PART: &[&str] = &["partnumber", "partno", "pn", "itemnumber", "partnum"];
const FLIGHT: &[&str] = &["alt", "altitude", "roll", "pitch", "yaw", "airspeed", "thrust", "gyro", "accel", "baro", "heading", "vspeed", "climb", "throttle"];
const SCOPE: &[&str] = &["ch", "chan", "channel", "volt", "volts", "voltage", "amp", "amps", "current"];

/// What the lines of an optics spec begin with, as Wave reads them. Names that other lists have too, such as mass, are
/// left out.
const OPTICS: &[&str] = &[
    "mtf", "distortion", "lateral color", "lateral colour", "relative illumination", "field of view", "half field of view", "eyebox width", "eyebox height", "eye relief", "luminance",
    "illuminance", "luminance uniformity", "illuminance uniformity", "luminous intensity", "luminous flux", "pixels per degree", "angular resolution", "white point", "colour uniformity",
    "color uniformity", "colour temperature", "color temperature", "wavefront error", "strehl ratio", "strehl", "f number", "focal length", "spot rms radius", "encircled energy",
    "chromatic aberration", "field curvature", "astigmatism", "best focus", "depth of focus", "focus shift", "binocular alignment",
];

/// A spec for Wave has no header: each line names what is asked and ends in a limit, "mtf, 30 lp/mm, field 0.7, >= 0.35".
fn optics_spec(text: &str) -> bool {
    text.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).take(15).any(|l| {
        let mut cells = l.split(',').map(str::trim);
        let name = cells.next().unwrap_or("").to_lowercase().replace(['_', '-'], " ");
        OPTICS.contains(&name.as_str()) && cells.any(|c| c.starts_with(['<', '>', '\u{2264}', '\u{2265}']) || c.contains(".."))
    })
}

/// A table says what it is in its header, which may stand below a title or an export date.
fn table(text: &str) -> Option<Kind> {
    if optics_spec(text) {
        return Some(Kind::OpticsSpec);
    }
    for line in text.trim_start_matches('\u{feff}').lines().take(15) {
        let split = if line.contains('\t') { '\t' } else if line.matches(';').count() > line.matches(',').count() { ';' } else { ',' };
        let raw: Vec<String> = line.split(split).map(|c| c.trim().trim_matches('"').to_ascii_lowercase()).collect();
        let cells: Vec<String> = raw.iter().map(|c| c.chars().filter(char::is_ascii_alphanumeric).collect()).collect();
        let any = |names: &[&str]| cells.iter().any(|c| names.contains(&c.as_str()));
        if any(CIRCUIT) {
            return Some(Kind::CircuitParts);
        }
        if any(PART) {
            return Some(Kind::MachineParts);
        }
        if any(&["mpn", "manufacturerpartnumber"]) {
            return Some(Kind::CircuitParts);
        }
        // Wave needs only the first two. A parts list may have them too, so one of its own columns has to be there, or no other.
        if any(&["quantity"]) && any(&["value"]) && (any(&["frequency", "field"]) || cells.iter().all(|c| matches!(c.as_str(), "quantity" | "value" | "unit"))) {
            return Some(Kind::OpticsMeasured);
        }
        if any(&["metric", "name"]) && any(&["value"]) {
            return Some(Kind::Metrics);
        }
        if cells.iter().any(|c| matches!(c.as_str(), "t" | "ts" | "s" | "x" | "sec") || c.starts_with("time") || c.starts_with("second")) {
            // "alt_m" and "CH1 (V)" are read word by word, so "salt" is not an altitude.
            let words: Vec<&str> = raw.iter().flat_map(|c| c.split(|x: char| !x.is_ascii_alphabetic())).collect();
            let says = |names: &[&str]| words.iter().any(|w| names.contains(w));
            if says(FLIGHT) {
                return Some(Kind::FlightLog);
            }
            if says(SCOPE) {
                return Some(Kind::Capture);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(name: &str, head: &str) -> Option<Kind> {
        kind_of(Path::new(name), head.as_bytes())
    }

    #[test]
    fn a_table_is_known_by_its_header() {
        assert_eq!(of("bom.csv", "Exported 2026-12-13\nReference,Value,Footprint\nR1,10k,0402\n"), Some(Kind::CircuitParts));
        assert_eq!(of("bom.csv", "Part Number;Revision;Qty;Material\nA-1;B;2;6061\n"), Some(Kind::MachineParts));
        assert_eq!(of("flight.csv", "time_s,alt_m,roll_deg\n0,1,2\n"), Some(Kind::FlightLog));
        assert_eq!(of("cap.csv", "Time,CH1,CH2\n0,1,2\n"), Some(Kind::Capture));
        assert_eq!(of("r.csv", "name,value\nloss,0.1\n"), Some(Kind::Metrics));
        assert_eq!(of("people.csv", "first,last,salt\na,b,1\n"), None, "an ordinary table stays Kernel's");
        assert_eq!(of("soup.csv", "time,salt\n1,1\n"), None, "salt is not an altitude");
    }

    /// The files that Wave checks, from its own examples. What else has a quantity and a value in it stays what it was.
    #[test]
    fn wave_has_its_specs_and_its_measured_files() {
        for (spec, measured) in [
            (include_str!("../../../apps/wavefront/example/vr-lens-spec.csv"), include_str!("../../../apps/wavefront/example/vr-lens-measured.csv")),
            (include_str!("../../../apps/wavefront/example/headset-spec.csv"), include_str!("../../../apps/wavefront/example/headset-measured.csv")),
            (include_str!("../../../apps/wavefront/example/lens-spec.csv"), include_str!("../../../apps/wavefront/example/lens-measured.csv")),
            (include_str!("../../../apps/wavefront/example/brightness-spec.csv"), include_str!("../../../apps/wavefront/example/brightness-measured.csv")),
            (include_str!("../../../apps/wavefront/example/ri-spec.csv"), include_str!("../../../apps/wavefront/example/ri-measured.csv")),
            (include_str!("../../../apps/wavefront/example/lc-spec.csv"), include_str!("../../../apps/wavefront/example/lc-measured.csv")),
        ] {
            assert_eq!(of("a.csv", spec), Some(Kind::OpticsSpec), "{spec}");
            assert_eq!(of("b.csv", measured), Some(Kind::OpticsMeasured), "{measured}");
        }
        assert_eq!(Kind::OpticsSpec.app(), AppId::Wave);
        assert_eq!(of("m.csv", "quantity,value,unit\ndistortion,1,%\n"), Some(Kind::OpticsMeasured));
        assert_eq!(of("bom.csv", "Reference,Quantity,Value\nR1,1,10k\n"), Some(Kind::CircuitParts));
        assert_eq!(of("parts.csv", "Item,Quantity,Value\nScrew,4,M3\n"), None, "a list of things is no measurement");
        assert_eq!(of("lens.csv", "luminance,distortion\n1,2\n"), None, "names without a limit are no spec");
    }


    #[test]
    fn a_handover_goes_to_the_app_on_its_for_line() {
        let head = "quarter handover 1\nwhat\tmeasured\nby\tVoltage 0.0.5\nfor\tEntropy\nunit-name\tboard-03\n";
        assert_eq!(of("board-03/measured.quarter.txt", head), Some(Kind::Handover(AppId::Entropy)));
        assert_eq!(of("board-03/measured.quarter.txt", head).unwrap().app(), AppId::Entropy);
        assert_eq!(of("board-03/measured.quarter.txt", &head.replace("Entropy", "Nobody")), None);
        assert_eq!(of("board-03/measured.quarter.txt", ""), None, "the name alone does not say for whom");
        assert_eq!(of("board-03/notes.txt", head), None);
    }
}
