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
    let plain = s.len() == 10 && s.bytes().all(|b| b.is_ascii_digit() || b == b'-');
    Date::parse(s, format_description!("[year]-[month]-[day]"))
        .ok()
        .filter(|d| plain && (1970..=9999).contains(&d.year()))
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

/// Characters that show nothing, or that turn the text around them backwards.
/// The joiners U+200C and U+200D stay, because emoji and some scripts need them.
fn unseen(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}'
            | '\u{feff}' | '\u{00ad}' | '\u{115f}' | '\u{1160}' | '\u{3164}' | '\u{ffa0}' | '\u{2800}')
}

/// One line, such as a name: checks its length in characters.
pub fn text(label: &str, s: &str, min: usize, max: usize) -> Res<String> {
    let s: String = s
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !unseen(*c))
        .collect();
    fits(
        label,
        s.split_whitespace().collect::<Vec<_>>().join(" "),
        min,
        max,
    )
}

/// The same for longer writing, which may have several lines.
pub fn long_text(label: &str, s: &str, min: usize, max: usize) -> Res<String> {
    let s: String = s.chars().filter(|c| *c == '\n' || !unseen(*c)).collect();
    fits(label, s.trim().into(), min, max)
}

fn fits(label: &str, s: String, min: usize, max: usize) -> Res<String> {
    let s = if s.chars().all(|c| matches!(c, '\u{200c}' | '\u{200d}')) {
        String::new()
    } else {
        s
    };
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

    #[test]
    fn text_shows_what_it_says() {
        assert_eq!(text("Name", "Wei\n\n  Jie\u{202e}", 1, 9).unwrap(), "Wei Jie");
        assert!(text("Name", "\u{200b}\u{3164}\u{200d}", 1, 9).is_err());
        assert_eq!(long_text("Note", " a\nb ", 0, 9).unwrap(), "a\nb");
    }

    #[test]
    fn dates_are_plain() {
        assert!(parse_date("2026-02-28").is_some());
        for d in [
            "2026-02-30",
            "-2026-01-01",
            "+2026-01-01",
            "0000-01-01",
            "2026-1-1",
        ] {
            assert!(parse_date(d).is_none(), "{d}");
        }
    }
}
