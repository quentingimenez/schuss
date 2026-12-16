//! The patterns and formats of the strings of `contracts/bundle.schema.json`, as ECMA-262 and JSON
//! Schema read them ("Les formats" in `contracts/README.md`): each function says whether a string
//! has the pattern and the format of its field.

/// `$defs/text`: no space at either end and no control character, where a space is what `\s`
/// matches in ECMA-262 and a control character what `\p{Cc}` matches.
pub(crate) fn is_text(text: &str) -> bool {
    let edge = |c: Option<char>| c.is_some_and(|c| !is_space(c));
    edge(text.chars().next()) && edge(text.chars().next_back()) && !text.chars().any(is_control)
}

/// `\p{Cc}`: the C0 and C1 controls and DEL.
fn is_control(c: char) -> bool {
    matches!(c, '\0'..='\u{1f}' | '\u{7f}'..='\u{9f}')
}

/// `\s` of ECMA-262 but the controls, which `is_control` refuses anyway: the space separators
/// (Zs), U+FEFF and the line and paragraph separators. Rust's `char::is_whitespace` differs: it
/// leaves out U+FEFF.
fn is_space(c: char) -> bool {
    matches!(
        c,
        ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// `$defs/id`: lowercase letters and digits, separated by one `.`, `_` or `-`; 128 at most.
pub(crate) fn is_id(text: &str) -> bool {
    text.len() <= 128
        && text.split(['.', '_', '-']).all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

/// `country`: two capital letters.
pub(crate) fn is_country(text: &str) -> bool {
    text.len() == 2 && text.bytes().all(|b| b.is_ascii_uppercase())
}

/// `emergency_number`: two to six digits.
pub(crate) fn is_emergency_number(text: &str) -> bool {
    (2..=6).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit())
}

/// `sha256`: 64 hexadecimal digits in lower case.
pub(crate) fn is_sha256(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The file of the tiles: lowercase letters, digits, `.`, `_` and `-`, ending with `.pmtiles`.
pub(crate) fn is_tile_file(text: &str) -> bool {
    text.strip_suffix(".pmtiles")
        .is_some_and(|stem| !stem.is_empty())
        && text.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
        })
}

/// `timezone`: `UTC`, or an area that starts with a capital letter, then parts after a `/`.
pub(crate) fn is_timezone(text: &str) -> bool {
    let mut parts = text.split('/');
    let area = parts.next().unwrap_or_default();
    text == "UTC"
        || (area.starts_with(|c: char| c.is_ascii_uppercase())
            && area.bytes().all(|b| b.is_ascii_alphabetic() || b == b'_')
            && text.contains('/')
            && parts.all(|part| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'+' | b'-'))
            }))
}

/// `website`: `http` or `https` in lower case, a domain name of two labels or more whose last is
/// letters or punycode (`xn--`), then a path, a query and a fragment of URL characters. No user,
/// no port, no IP address.
pub(crate) fn is_website(text: &str) -> bool {
    let Some(rest) = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"))
    else {
        return false;
    };
    let (host, tail) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let (tail, fragment) = tail.split_once('#').unwrap_or((tail, ""));
    let (route, query) = tail.split_once('?').unwrap_or((tail, ""));
    let domain = host.rsplit_once('.').is_some_and(|(labels, top)| {
        labels.split('.').all(|label| is_label(label, 63))
            && (((2..=63).contains(&top.len()) && top.bytes().all(|b| b.is_ascii_alphabetic()))
                || top
                    .strip_prefix("xn--")
                    .is_some_and(|code| is_label(code, 59)))
    });
    domain && is_url_part(route, "/") && is_url_part(query, "/?") && is_url_part(fragment, "/?")
}

/// A label of a domain name, `max` characters at most: letters, digits and `-`, not at either end.
fn is_label(label: &str, max: usize) -> bool {
    (1..=max).contains(&label.len())
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// A part of a URL: the characters of a path segment (RFC 3986) and `more`, where `%` comes with
/// two hexadecimal digits.
fn is_url_part(part: &str, more: &str) -> bool {
    let mut bytes = part.bytes();
    while let Some(b) = bytes.next() {
        let allowed = match b {
            b'%' => {
                bytes.next().is_some_and(|h| h.is_ascii_hexdigit())
                    && bytes.next().is_some_and(|h| h.is_ascii_hexdigit())
            }
            _ => {
                b.is_ascii_alphanumeric()
                    || b"._~!$&'()*+,;=:@-".contains(&b)
                    || more.as_bytes().contains(&b)
            }
        };
        if !allowed {
            return false;
        }
    }
    true
}

/// `generated_at`: an RFC 3339 date and time with a `T`, and a `Z` or an offset in hours and
/// minutes. The day exists, and seconds go from 00 to 59, whatever their fraction.
pub(crate) fn is_date_time(text: &str) -> bool {
    let (rest, offset) = match text.strip_suffix('Z') {
        Some(rest) => (rest, "+00:00"),
        None => text
            .split_at_checked(text.len().saturating_sub(6))
            .unwrap_or_default(),
    };
    let (clock, fraction) = rest.split_at_checked(19).unwrap_or_default();
    let fraction = fraction.is_empty()
        || fraction
            .strip_prefix('.')
            .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()));
    let (clock, offset) = (clock.as_bytes(), offset.as_bytes());
    if !(fraction && shaped(clock, b"9999-99-99T99:99:99") && shaped(offset, b"s99:99")) {
        return false;
    }
    let month = digits(&clock[5..7]);
    (1..=12).contains(&month)
        && (1..=days_in_month(digits(&clock[..4]), month)).contains(&digits(&clock[8..10]))
        && digits(&clock[11..13]) <= 23
        && digits(&clock[14..16]) <= 59
        && digits(&clock[17..]) <= 59
        && digits(&offset[1..3]) <= 23
        && digits(&offset[4..]) <= 59
}

/// Whether `text` has the shape of `shape`, where `9` stands for a digit and `s` for a sign.
fn shaped(text: &[u8], shape: &[u8]) -> bool {
    text.len() == shape.len()
        && text.iter().zip(shape).all(|(&b, &s)| match s {
            b'9' => b.is_ascii_digit(),
            b's' => b == b'+' || b == b'-',
            _ => b == s,
        })
}

/// The number that ASCII digits write.
fn digits(text: &[u8]) -> u32 {
    text.iter().fold(0, |n, d| n * 10 + u32::from(d - b'0'))
}

/// The days of `month` (1 to 12) in `year`, of the Gregorian calendar.
fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
