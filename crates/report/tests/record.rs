//! The frozen example of `quarter result 1`, from the spec, read byte for byte for ever.

use quarter_report::record::{parse, rollup, Said};

#[test]
fn the_frozen_voltage_example_reads_with_its_serial_and_requirements() {
    let t = include_str!("record/result-1/measured.txt");
    let r = parse(t).unwrap();
    assert!(r.not_checked.is_empty() && !r.edited, "{:?}", r.not_checked);
    let x = &r.record;
    assert_eq!((x.product.as_deref(), x.serial.as_deref(), x.revision.as_deref()), (Some("flight-computer"), Some("SN-0003"), Some("C")));
    assert_eq!((x.by.app.as_str(), x.by.version.as_str(), x.by.commit.as_str()), ("Voltage", "0.1.1", "9bb5e8d4c2a1"));
    let req: Vec<(&str, Vec<String>)> = x.rows.iter().map(|w| (w.quantity.as_str(), w.requirement.clone())).collect();
    assert_eq!(req, [("mean", vec!["R-112".to_string()]), ("frequency", vec![]), ("rise", vec!["R-140".to_string()])]);
    assert_eq!(x.rows.iter().map(|w| w.verdict).collect::<Vec<_>>(), [Said::Pass, Said::Pass, Said::NotChecked]);
    assert_eq!(rollup(&r), Said::NotChecked);
    // Parts of the spec this reader does not take yet are named, never passed over.
    for k in ["stage", "method", "attempt", "measured-at", "firmware", "condition", "instrument"] {
        assert!(r.not_read.iter().any(|n| n == k), "{k} {:?}", r.not_read);
    }
}
