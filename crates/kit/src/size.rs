//! A file size as a person reads it, the same in every app.

/// Bytes below 1 KB, KB below 1 MB, else MB.
pub fn text(len: u64) -> String {
    if len < 1_000 {
        format!("{len} B")
    } else if len < 999_500 {
        format!("{:.0} KB", len as f64 / 1e3)
    } else {
        format!("{:.1} MB", len as f64 / 1e6)
    }
}

#[cfg(test)]
mod tests {
    use super::text;

    #[test]
    fn a_small_file_is_not_0_0_mb() {
        assert_eq!(text(44_000), "44 KB");
        assert_eq!(text(1_600), "2 KB");
        assert_eq!(text(900), "900 B");
        assert_eq!(text(0), "0 B");
        assert_eq!(text(999_600), "1.0 MB", "not 1000 KB");
        assert_eq!(text(2_450_000), "2.5 MB");
    }
}
