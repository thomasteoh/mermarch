//! What a written value is worth. Everything in a file is text, so `4h` and
//! `240m` have to be read before they can be compared.

use std::cmp::Ordering;

#[derive(Clone, Debug, PartialEq)]
pub enum Worth {
    Number(f64),
    /// In seconds.
    Duration(f64),
    /// In bytes, with what follows, such as `/day`.
    Size(f64, String),
    /// In days since 1970-01-01.
    Date(i64),
    /// A time of day such as `05:00`, in minutes.
    Clock(u32),
    Text,
}

impl Worth {
    pub fn word(&self) -> &'static str {
        match self {
            Worth::Number(_) => "a number",
            Worth::Duration(_) => "a duration",
            Worth::Size(..) => "a size",
            Worth::Date(_) => "a date",
            Worth::Clock(_) => "a time of day",
            Worth::Text => "text",
        }
    }
}

pub fn worth(s: &str) -> Worth {
    let s = s.trim();
    let below = s.strip_prefix('-');
    if !below.unwrap_or(s).starts_with(|c: char| c.is_ascii_digit()) || s.len() > 64 {
        return Worth::Text;
    }
    // Only a number can be less than nothing.
    if let Some(s) = below {
        return number(s).map_or(Worth::Text, |n| Worth::Number(-n));
    }
    if let Some(n) = number(s) {
        return Worth::Number(n);
    }
    if let Some(d) = date(s) {
        return Worth::Date(d);
    }
    if let Some(m) = clock(s) {
        return Worth::Clock(m);
    }
    if let Some(d) = duration(s) {
        return Worth::Duration(d);
    }
    size(s).map_or(Worth::Text, |(n, per)| Worth::Size(n, per))
}

/// A plain number. `007` is a code, not a number.
pub fn number(s: &str) -> Option<f64> {
    let (whole, part) = s.split_once('.').unwrap_or((s, "0"));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let code = whole.len() > 1 && whole.starts_with('0');
    (digits(whole) && digits(part) && !code && s.len() <= 64).then(|| s.parse().ok()).flatten()
}

/// `90m`, `1h 30m`, `30d` or `7 years`, in seconds. A month is 30 days.
pub fn duration(s: &str) -> Option<f64> {
    let (mut rest, mut total) = (s.trim(), 0.0);
    if rest.is_empty() {
        return None;
    }
    while !rest.is_empty() {
        let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.')?;
        let n: f64 = rest[..end].parse().ok()?;
        rest = rest[end..].trim_start();
        let end = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
        let one = match &rest[..end] {
            "ms" => 0.001,
            "s" | "sec" | "second" | "seconds" => 1.0,
            "m" | "min" | "minute" | "minutes" => 60.0,
            "h" | "hour" | "hours" => 3600.0,
            "d" | "day" | "days" => 86_400.0,
            "w" | "week" | "weeks" => 604_800.0,
            "month" | "months" => 2_592_000.0,
            "y" | "year" | "years" => 31_536_000.0,
            _ => return None,
        };
        total += n * one;
        rest = rest[end..].trim_start();
    }
    total.is_finite().then_some(total)
}

/// `40 GB` or `40 GB/day`, in bytes, with what it's per.
pub fn size(s: &str) -> Option<(f64, String)> {
    let (n, unit) = crate::eval::amount(s)?;
    let per = unit.strip_prefix('B')?;
    (per.is_empty() || per.starts_with('/')).then(|| (n, per.to_string()))
}

/// `05:00`, in minutes after midnight.
pub fn clock(s: &str) -> Option<u32> {
    let (h, m) = s.split_once(':')?;
    let part = |s: &str, most: u32| s.parse::<u32>().ok().filter(|n| s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit()) && *n < most);
    Some(part(h, 24)? * 60 + part(m, 60)?)
}

/// A day, for callers that know what day it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    /// Since 1970-01-01.
    pub days: i64,
}

impl Date {
    pub fn read(s: &str) -> Option<Self> {
        date(s).map(|days| Self { days })
    }
}

/// `2027-06-30`, in days since 1970-01-01.
pub fn date(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let part = |a: usize, z: usize| s.get(a..z).filter(|p| p.bytes().all(|b| b.is_ascii_digit()))?.parse::<i64>().ok();
    let (y, m, d) = (part(0, 4)?, part(5, 7)?, part(8, 10)?);
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let longest = match m {
        2 => 28 + i64::from(leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    if !(1..=longest).contains(&d) {
        return None;
    }
    // Years start in March, so the leap day comes last.
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    let era = y.div_euclid(400);
    let year = y.rem_euclid(400);
    Some(era * 146_097 + year * 365 + year / 4 - year / 100 + (153 * m + 2) / 5 + d - 1 - 719_468)
}

/// Compares two values by what they're worth. `Err` says why they can't be.
pub fn compare(a: &str, b: &str) -> Result<Ordering, String> {
    use Worth::*;
    let (x, y) = (worth(a), worth(b));
    let floats = |a: &f64, b: &f64| a.partial_cmp(b).unwrap_or(Ordering::Equal);
    // `0.7s` and `700ms` are one length of time, though multiplying them out
    // leaves a difference in the last digit.
    let units = |a: &f64, b: &f64| if (a - b).abs() <= 1e-12 * a.abs().max(b.abs()) { Ordering::Equal } else { floats(a, b) };
    Ok(match (&x, &y) {
        (Number(a), Number(b)) => floats(a, b),
        (Duration(a), Duration(b)) => units(a, b),
        (Size(a, p), Size(b, q)) if p == q => units(a, b),
        (Date(a), Date(b)) => a.cmp(b),
        (Clock(a), Clock(b)) => a.cmp(b),
        (Size(..), Size(..)) => return Err(format!("`{a}` and `{b}` are sizes for different lengths of time, so they can't be compared")),
        _ => return Err(format!("`{a}` is {} and `{b}` is {}, so they can't be compared", x.word(), y.word())),
    })
}

/// What `yes`, `no`, `true` and `false` mean, in any capitals.
pub fn yes_no(s: &str) -> Option<bool> {
    let is = |w: &str| s.eq_ignore_ascii_case(w);
    if is("yes") || is("true") { Some(true) } else { (is("no") || is("false")).then_some(false) }
}

/// Whether two values are the same. Text is only ever equal to the same text,
/// but a duration and a size can't be weighed against each other at all.
pub fn same(a: &str, b: &str) -> Result<bool, String> {
    // `true` is another way to write `yes`.
    if a == b || (yes_no(a).is_some() && yes_no(a) == yes_no(b)) {
        return Ok(true);
    }
    match (worth(a), worth(b)) {
        (Worth::Text, _) | (_, Worth::Text) => Ok(false),
        _ => compare(a, b).map(|o| o == Ordering::Equal),
    }
}

/// Compares two versions a part at a time, so `1.10` comes after `1.9`. None
/// when either isn't one.
pub fn versions(a: &str, b: &str) -> Option<Ordering> {
    let parts = |s: &str| -> Option<Vec<u64>> {
        let mut all = s.trim().trim_start_matches(['v', 'V']).split('.').map(|p| p.parse().ok()).collect::<Option<Vec<u64>>>()?;
        while all.len() > 1 && all.last() == Some(&0) {
            all.pop();
        }
        Some(all)
    };
    Some(parts(a)?.cmp(&parts(b)?))
}

/// A number the way people write it.
pub fn show(n: f64) -> String {
    format!("{n}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_compare_by_worth() {
        let less = |a, b| compare(a, b) == Ok(Ordering::Less);
        assert!(less("59m", "1h") && less("9", "10") && less("900 MB", "1.1 GB") && less("2026-12-25", "2027-01-01") && less("05:00", "17:30"));
        assert!(same("1h 30m", "90m") == Ok(true) && same("60m", "1h") == Ok(true) && same("a", "1") == Ok(false) && same("007", "7") == Ok(false));
        for (a, b) in [("1h", "1"), ("1 GB", "1 GB/day"), ("a", "b"), ("2026-12-25", "05:00"), ("4h", "GRS")] {
            assert!(compare(a, b).is_err(), "{a} {b}");
        }
        assert!(same("1h", "3600").is_err());
        assert!(same("yes", "true") == Ok(true) && same("no", "true") == Ok(false) && less("-18", "0") && less("-2", "-1.5"));
        // Every tenth of a unit is worth what it says.
        for n in 1..2000 {
            let (whole, part) = (n / 10, n % 10);
            assert_eq!(same(&format!("{whole}.{part}s"), &format!("{}ms", n * 100)), Ok(true), "{n}");
            assert_eq!(same(&format!("{whole}.{part} TB"), &format!("{} GB", n * 100)), Ok(true), "{n}");
            let (under, over) = (format!("{}ms", n * 100 - 1), format!("{whole}.{part}s"));
            assert_eq!(compare(&under, &over), Ok(Ordering::Less), "{n}");
        }
        assert_eq!([versions("1.10", "1.9"), versions("v2", "2.0"), versions("1.2.3", "1.2.10")], [Some(Ordering::Greater), Some(Ordering::Equal), Some(Ordering::Less)]);
        assert_eq!(versions("2022 LTS", "1"), None);
    }

    #[test]
    fn dates_are_checked() {
        assert_eq!([date("1970-01-01"), date("2000-03-01"), date("2026-12-25")], [Some(0), Some(11_017), Some(20_812)]);
        assert!(["2026-02-29", "2026-13-01", "2026-00-10", "2026-1-01", "2026-12-32", "日本-12-25"].iter().all(|d| date(d).is_none()));
        assert_eq!(date("2028-02-29").zip(date("2028-03-01")).map(|(a, b)| b - a), Some(1));
    }
}
