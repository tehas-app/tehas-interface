//! The plain number words of the pages: thousands with commas, short
//! forms, a count with its noun, and "1 min ago". In tehas-industry these
//! are in `crates/workshop/src/usage.rs`, crate-visible; the pages that
//! print them move here, so they are `pub`.

/// `1,234,567`.
pub fn full(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A number for an axis or a headline: in full below 10,000, short above.
pub fn compact(n: u64) -> String {
    let short = |div: f64, unit: &str| {
        let v = n as f64 / div;
        let text = if v < 100.0 {
            format!("{v:.1}")
        } else {
            format!("{v:.0}")
        };
        format!("{}{unit}", text.trim_end_matches(".0"))
    };
    match n {
        0..=9_999 => full(n),
        10_000..=999_999 => short(1e3, "K"),
        1_000_000..=999_999_999 => short(1e6, "M"),
        _ => short(1e9, "B"),
    }
}

pub fn plural(n: u64, one: &str) -> String {
    format!("{} {one}{}", full(n), if n == 1 { "" } else { "s" })
}

/// `1 min ago` and the like, for a person.
pub fn ago(seconds: i64) -> String {
    let s = seconds.max(0);
    match s {
        0..=119 => format!("{s} s ago"),
        120..=7199 => format!("{} min ago", s / 60),
        7200..=172_799 => format!("{} h ago", s / 3600),
        _ => format!("{} days ago", s / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::ago;

    /// An hour is still said in minutes until there are two, and a day in
    /// hours until there are two.
    #[test]
    fn one_hour_is_minutes_and_one_day_is_hours() {
        assert_eq!(ago(3_600), "60 min ago");
        assert_eq!(ago(97_200), "27 h ago");
    }
}
