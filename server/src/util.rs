use crate::error::{Res, bad};
use sha2::{Digest, Sha256};
use time::{
    Date, Duration, OffsetDateTime, format_description::well_known::Rfc3339, macros::format_description,
};

pub fn sha256(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

pub fn now() -> String {
    in_seconds(0)
}

/// UTC, whole seconds, so timestamps sort as text.
pub fn in_seconds(s: i64) -> String {
    let t = OffsetDateTime::now_utc() + Duration::seconds(s);
    t.replace_nanosecond(0).unwrap().format(&Rfc3339).unwrap()
}

pub fn parse_date(s: &str) -> Option<Date> {
    Date::parse(s, format_description!("[year]-[month]-[day]")).ok()
}

/// The latest calendar date anywhere on Earth right now, so nobody east of UTC
/// is told that today is in the future.
pub fn latest_today() -> Date {
    (OffsetDateTime::now_utc() + Duration::hours(14)).date()
}

pub fn token() -> String {
    hex::encode(rand::random::<[u8; 32]>())
}

/// A code people can read aloud: no I, L, O or U.
pub fn code(len: usize) -> String {
    const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    (0..len)
        .map(|_| LETTERS[(rand::random::<u8>() & 31) as usize] as char)
        .collect()
}

/// Accepts a code however it was typed: lower case, with dashes, O for 0.
pub fn tidy_code(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        })
        .collect()
}

/// Trims, drops control characters, and checks length in characters.
pub fn text(label: &str, s: &str, min: usize, max: usize) -> Res<String> {
    let s: String = s
        .trim()
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .collect();
    let n = s.chars().count();
    if n < min {
        return Err(bad(if min == 1 {
            format!("{label} is empty.")
        } else {
            format!("{label} needs at least {min} characters.")
        }));
    }
    if n > max {
        return Err(bad(format!("{label} can be at most {max} characters.")));
    }
    Ok(s)
}

/// A positive amount, kept to two decimals.
pub fn amount(n: f64) -> Res<f64> {
    let n = (n * 100.0).round() / 100.0;
    if !n.is_finite() || n <= 0.0 || n > 1_000_000.0 {
        return Err(bad("The amount must be more than 0 and at most 1,000,000."));
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_survive_being_typed() {
        assert_eq!(tidy_code("gp0l-o1"), "GP0101");
        let c = code(12);
        assert_eq!(tidy_code(&c.to_lowercase()), c);
    }

    #[test]
    fn amounts() {
        assert_eq!(amount(2.345).unwrap(), 2.35);
        for n in [0.0, -1.0, 0.001, f64::NAN, f64::INFINITY, 1e9] {
            assert!(amount(n).is_err(), "{n}");
        }
    }

    #[test]
    fn text_limits_count_characters() {
        assert_eq!(text("Name", " 林伟玲 ", 1, 3).unwrap(), "林伟玲");
        assert!(text("Name", "  ", 1, 3).is_err());
        assert!(text("Name", "abcd", 1, 3).is_err());
    }
}
