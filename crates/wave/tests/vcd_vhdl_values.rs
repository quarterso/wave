//! A dump of a VHDL design holds the nine values of IEEE 1164: U X 0 1 Z W L H -. What each means as a level is the
//! table of To_X01 in the standard's own package: U, X, W and - are not known, L is 0, H is 1
//! (std_logic_1164 body, https://github.com/ghdl/ghdl/blob/master/libraries/ieee/std_logic_1164-body.vhdl).
//! Z stays "nobody drives it", as for Verilog.

use quarter_wave::{HIGH, LOW, Radix, UNKNOWN, Waves};

const HEAD: &str = "$timescale 1ns $end\n$scope module tb $end\n$var wire 1 ! s $end\n$var wire 4 \" v $end\n$upscope $end\n$enddefinitions $end\n";

#[test]
fn a_wire_that_becomes_u_does_not_keep_its_old_level() {
    let w = Waves::vcd(format!("{HEAD}#0\n1!\nb0000 \"\n#5\nU!\n#10\nL!\n#15\nH!\n#20\n-!\n#25\n0!\n#30\nW!\n#35\n1!\n").as_bytes()).unwrap();
    let t = w.track(0);
    let level = |at: u64| t.at(at).map(|i| t.bit(i, 0));
    assert_eq!(level(2), Some(HIGH));
    assert_eq!(level(7), Some(UNKNOWN), "U is not known, the 1 from before must not stand");
    assert_eq!(level(12), Some(LOW), "L is a weak 0");
    assert_eq!(level(17), Some(HIGH), "H is a weak 1");
    assert_eq!(level(22), Some(UNKNOWN), "- is not known");
    assert_eq!(level(27), Some(LOW));
    assert_eq!(level(32), Some(UNKNOWN), "W is not known");
    assert_eq!(w.doubt, None, "nothing is wrong with such a file");
}

#[test]
fn weak_levels_in_a_bus_are_levels() {
    let w = Waves::vcd(format!("{HEAD}#0\n0!\nb0000 \"\n#5\nbLH1U \"\n#10\nbHLHL \"\n").as_bytes()).unwrap();
    let t = w.track(1);
    assert_eq!(t.text(t.at(7).unwrap(), Radix::Binary), "011x");
    // 1010 in binary is ten.
    assert_eq!(t.number(t.at(12).unwrap()), Some(10.));
}
