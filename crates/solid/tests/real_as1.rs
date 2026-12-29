//! Real use: the AS1 test assembly, as two programs wrote it (as1-oc-214.stp and as1_pe_203.stp), which we did not make. It
//! is on the test computer only, so the tests are ignored elsewhere. Run on the test computer:
//! lt.sh real-try "-p quarter-solid --test real_as1 -- --ignored --nocapture" kernel/samples/real-try

use std::collections::BTreeMap;

const AT: &str = "/home/worker/kernel/samples/real-try/statics";
const FILES: [&str; 2] = ["as1-oc-214.stp", "as1_pe_203.stp"];

/// What is in the two files, as text: the header, how many of each kind of entity, and the lines of the assembly.
#[test]
#[ignore = "reads the AS1 files on the test computer"]
fn the_files_as_text() {
    for f in FILES {
        let text = String::from_utf8_lossy(&std::fs::read(format!("{AT}/{f}")).expect("the file")).into_owned();
        println!("== {f}: {} bytes, {} lines", text.len(), text.lines().count());
        let head = text.find("ENDSEC").map_or("", |e| &text[..e]);
        println!("{head}");
        // The entities: one statement ends with ';' and may run over lines.
        let data = text.find("DATA;").map_or("", |d| &text[d..]);
        let mut count: BTreeMap<String, usize> = BTreeMap::new();
        let mut keep = vec![];
        for s in data.split(';') {
            let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
            let Some(eq) = s.find('=') else { continue };
            let body = s[eq + 1..].trim_start();
            let name: String = body.trim_start_matches('(').chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            *count.entry(name.clone()).or_default() += 1;
            let wanted = ["PRODUCT", "PRODUCT_DEFINITION", "NEXT_ASSEMBLY_USAGE_OCCURRENCE", "CONTEXT_DEPENDENT_SHAPE_REPRESENTATION", "ITEM_DEFINED_TRANSFORMATION", "MAPPED_ITEM", "REPRESENTATION_MAP", "PROPERTY_DEFINITION", "MATERIAL_DESIGNATION", "MEASURE_REPRESENTATION_ITEM", "DERIVED_UNIT", "DERIVED_UNIT_ELEMENT", "SHAPE_DEFINITION_REPRESENTATION", "SHAPE_REPRESENTATION_RELATIONSHIP", "MANIFOLD_SOLID_BREP", "BREP_WITH_VOIDS", "CARTESIAN_TRANSFORMATION_OPERATOR_3D"];
            if wanted.contains(&name.as_str()) || body.starts_with('(') {
                keep.push(s.chars().take(260).collect::<String>());
            }
        }
        println!("-- counts");
        count.iter().for_each(|(k, v)| println!("{v:6} {k}"));
        println!("-- the lines of the assembly");
        keep.iter().take(400).for_each(|l| println!("{l}"));
    }
}
