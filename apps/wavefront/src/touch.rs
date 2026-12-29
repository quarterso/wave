//! A Touchstone version 1 file with one or two ports (.s1p, .s2p), read for S11 only. Frequency in Hz, kHz, MHz or GHz; pairs
//! as RI, MA or DB; the reference resistance R. The rules are those of the "Touchstone File Format Specification" (IBIS Open
//! Forum), version 1.1: the option line `# GHz S MA R 50`, `!` starts a comment, defaults GHz, S, MA, 50 ohm. Version 2.0
//! keywords, and Y, Z, H and G files, are refused. Nothing is guessed: a row with the wrong count of numbers is refused with its
//! line, and a last line without a line end is not used, because its last number may be cut.

pub struct Ts {
    /// In Hz, strictly rising.
    pub freq: Vec<f64>,
    /// |S11|.
    pub mag: Vec<f64>,
    /// The return loss in dB, as the file gives it: from the dB number itself, or -20 log10 |S11|. Infinite where |S11| is 0.
    pub rl: Vec<f64>,
    pub z0: f64,
    pub format: &'static str,
    pub ports: usize,
    /// The last line had no line end and was left out.
    pub dropped: bool,
    pub notes: Vec<String>,
}

pub fn read(name: &str, text: &str) -> Result<Ts, String> {
    let lower = name.to_lowercase();
    let ports = if lower.ends_with(".s1p") {
        1
    } else if lower.ends_with(".s2p") {
        2
    } else {
        return Err(format!("{name}: only .s1p and .s2p files are read (one and two ports)"));
    };
    let whole = text.ends_with('\n');
    let phys: Vec<&str> = text.trim_start_matches('\u{feff}').lines().collect();
    let (mut unit, mut format, mut z0) = (1e9_f64, "MA", 50.0_f64);
    let (mut option, mut z0_given) = (false, false);
    let mut ts = Ts { freq: vec![], mag: vec![], rl: vec![], z0, format, ports, dropped: false, notes: vec![] };
    let need = 1 + 2 * ports * ports;
    for (i, line) in phys.iter().enumerate() {
        let n = i + 1;
        let body = line.split('!').next().unwrap_or("").trim();
        if body.is_empty() {
            continue;
        }
        let last_open = i + 1 == phys.len() && !whole;
        if body.starts_with('[') {
            return Err(format!("{name}: line {n}: Touchstone 2.0 keywords ([...]) are not read here; save the file as version 1"));
        }
        if body.starts_with('#') {
            if last_open {
                return Err(format!("{name}: the file ends inside its option line (line {n}), which may be cut"));
            }
            if option {
                return Err(format!("{name}: line {n}: a second option line"));
            }
            if !ts.freq.is_empty() {
                return Err(format!("{name}: line {n}: the option line stands after data"));
            }
            option = true;
            let toks: Vec<&str> = body[1..].split_whitespace().collect();
            let mut k = 0;
            let mut unit_set = false;
            while k < toks.len() {
                let t = toks[k].to_lowercase();
                match t.as_str() {
                    "hz" | "khz" | "mhz" | "ghz" => {
                        if unit_set {
                            return Err(format!("{name}: line {n}: two frequency units"));
                        }
                        unit_set = true;
                        unit = super::cmd::hz(&t).unwrap_or(1e9);
                    }
                    "s" => {}
                    "y" | "z" | "g" | "h" => return Err(format!("{name}: line {n}: this file holds {} parameters; only S-parameters are read", t.to_uppercase())),
                    "db" => format = "DB",
                    "ma" => format = "MA",
                    "ri" => format = "RI",
                    "r" => {
                        k += 1;
                        let v: f64 = toks.get(k).and_then(|x| x.parse().ok()).filter(|v: &f64| v.is_finite() && *v > 0.).ok_or_else(|| format!("{name}: line {n}: R needs a resistance above 0, such as R 50"))?;
                        z0 = v;
                        z0_given = true;
                    }
                    _ => return Err(format!("{name}: line {n}: \"{}\" is not known in the option line", toks[k])),
                }
                k += 1;
            }
            continue;
        }
        if last_open {
            ts.dropped = true;
            continue;
        }
        let toks: Vec<&str> = body.split_whitespace().collect();
        if toks.len() != need {
            return Err(format!("{name}: line {n} has {} numbers; a {ports}-port row has {need} (frequency and {} pairs)", toks.len(), ports * ports));
        }
        let mut nums = Vec::with_capacity(need);
        for t in &toks {
            nums.push(t.parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| format!("{name}: line {n}: \"{t}\" is not a number"))?);
        }
        let f = nums[0] * unit;
        if f < 0. {
            return Err(format!("{name}: line {n}: a negative frequency"));
        }
        if let Some(&p) = ts.freq.last() {
            if f <= p {
                return Err(format!("{name}: line {n}: the frequency does not rise (repeated or out of order)"));
            }
        }
        let (a, b) = (nums[1], nums[2]);
        let (mag, rl) = match format {
            "RI" => {
                let m = a.hypot(b);
                (m, if m == 0. { f64::INFINITY } else { -20. * m.log10() })
            }
            "MA" => {
                if a < 0. {
                    return Err(format!("{name}: line {n}: a negative magnitude"));
                }
                (a, if a == 0. { f64::INFINITY } else { -20. * a.log10() })
            }
            _ => (10f64.powf(a / 20.), -a),
        };
        if !mag.is_finite() || mag > 1e6 {
            return Err(format!("{name}: line {n}: |S11| is not a reflection that any instrument gives (a column or a unit gone wrong?)"));
        }
        ts.freq.push(f);
        ts.mag.push(mag);
        ts.rl.push(rl);
    }
    if ts.freq.is_empty() {
        return Err(format!("{name}: no data rows{}", if ts.dropped { " (the only row has no line end, so it may be cut)" } else { "" }));
    }
    if !option {
        ts.notes.push("the file has no option line: the standard's defaults are taken (GHz, S, MA, 50 ohm)".into());
    } else if !z0_given {
        ts.notes.push("the option line has no R: the standard's default of 50 ohm is taken".into());
    }
    ts.z0 = z0;
    ts.format = format;
    if ports == 2 {
        ts.notes.push("two ports: S11 is judged; S21, S12 and S22 are read and not used".into());
    }
    if ts.dropped {
        ts.notes.push("the last line has no line end, so its last number may be cut; it is not used. Add a line end if the file is whole".into());
    }
    Ok(ts)
}
