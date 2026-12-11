//! PHP's string, number and date functions where Bagisto's output depends on their exact behaviour.

use laravel::time::ZonedDateTime;
use regex::Regex;
use serde_json::{Map, Value};

/// A PHP float as `json_encode` writes it without `JSON_PRESERVE_ZERO_FRACTION`: whole values as
/// integers.
pub fn php_float(value: f64) -> Value {
    if value.is_finite() && value.fract() == 0.0 && value.abs() < 9.0e15 {
        Value::from(value as i64)
    } else {
        Value::from(value)
    }
}

/// `number_format($number, $decimals, $decimalSeparator, $thousandsSeparator)`, rounding half away
/// from zero as PHP does.
pub fn number_format(number: f64, decimals: usize, decimal_separator: &str, thousands_separator: &str) -> String {
    let factor = 10f64.powi(i32::try_from(decimals).unwrap_or(i32::MAX));
    let rounded = (number.abs() * factor).round() / factor;
    let formatted = format!("{rounded:.decimals$}");
    let (integer, fraction) = formatted.split_once('.').unwrap_or((&formatted, ""));

    let mut grouped = String::new();
    for (index, digit) in integer.chars().enumerate() {
        if index > 0 && (integer.len() - index).is_multiple_of(3) {
            grouped.push_str(thousands_separator);
        }
        grouped.push(digit);
    }

    let mut out = String::new();
    if number < 0.0 && rounded != 0.0 {
        out.push('-');
    }
    out.push_str(&grouped);
    if decimals > 0 {
        out.push_str(decimal_separator);
        out.push_str(fraction);
    }
    out
}

/// `rawurlencode($value)`: every byte but letters, digits and `-_.~` percent-encoded.
pub fn rawurlencode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// `rawurldecode($value)`: `%XX` sequences decoded, `+` left as it is.
pub fn rawurldecode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        let hex = (bytes[index] == b'%')
            .then(|| bytes.get(index + 1..index + 3))
            .flatten()
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());

        match hex {
            Some(byte) => {
                out.push(byte);
                index += 3;
            }
            None => {
                out.push(bytes[index]);
                index += 1;
            }
        }
    }

    String::from_utf8_lossy(&out).into_owned()
}

/// How PHP prints a float (`precision = 14`): `1.0` as `1`, `0.1 + 0.2` as `0.3`.
pub fn float_to_string(number: f64) -> String {
    if number.is_nan() {
        return "NAN".to_owned();
    }
    if number.is_infinite() {
        return if number > 0.0 { "INF" } else { "-INF" }.to_owned();
    }
    if number == 0.0 {
        return if number.is_sign_negative() { "-0" } else { "0" }.to_owned();
    }

    let exponent = number.abs().log10().floor() as i32;
    if !(-5..15).contains(&exponent) {
        let formatted = format!("{number:.13E}");
        let (mantissa, exp) = formatted.split_once('E').unwrap_or((&formatted, "0"));
        let mantissa = mantissa.trim_end_matches('0').trim_end_matches('.');
        let exp: i32 = exp.parse().unwrap_or(0);
        let mantissa = if mantissa.contains('.') {
            mantissa.to_owned()
        } else {
            format!("{mantissa}.0")
        };
        return format!("{mantissa}E{}{}", if exp < 0 { "-" } else { "+" }, exp.abs());
    }

    let decimals = usize::try_from((13 - exponent).max(0)).unwrap_or(0);
    let formatted = format!("{number:.decimals$}");
    if formatted.contains('.') {
        formatted.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        formatted
    }
}

/// `round($value, $precision)`: half away from zero, with PHP's pre-rounding of values that sit
/// just below a half because of their binary representation.
pub fn round(value: f64, precision: i32) -> f64 {
    if !value.is_finite() {
        return value;
    }

    let factor = 10f64.powi(precision);
    let scaled = value * factor;
    let pre_rounded: f64 = format!("{scaled:.14e}").parse().unwrap_or(scaled);

    pre_rounded.round() / factor
}

/// PHP 8's `<=>` of two strings: numerically when both are numeric, else byte by byte.
pub fn compare_strings(first: &str, second: &str) -> std::cmp::Ordering {
    match (first.trim().parse::<f64>(), second.trim().parse::<f64>()) {
        (Ok(first), Ok(second)) if !first.is_nan() && !second.is_nan() => {
            first.partial_cmp(&second).unwrap_or(std::cmp::Ordering::Equal)
        }
        _ => first.cmp(second),
    }
}

/// `ucfirst`.
pub fn ucfirst(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) if first.is_ascii() => first.to_ascii_uppercase().to_string() + chars.as_str(),
        Some(first) => first.to_string() + chars.as_str(),
        None => String::new(),
    }
}

/// `ucwords`: uppercases the first letter of each word, leaving the rest as is.
pub fn ucwords(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at_start = true;
    for character in text.chars() {
        if at_start && character.is_ascii() {
            out.push(character.to_ascii_uppercase());
        } else {
            out.push(character);
        }
        at_start = matches!(character, ' ' | '\t' | '\r' | '\n' | '\x0c' | '\x0b');
    }
    out
}

/// `basename`.
pub fn basename(path: &str) -> String {
    path.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_owned()
}

/// Laravel's `e($value)`: `htmlspecialchars($value, ENT_QUOTES, 'UTF-8')`.
pub fn e(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#039;")
}

/// `Str::limit($value, $limit, $end)`: cuts to `limit` characters and appends `end`.
pub fn str_limit(value: &str, limit: usize, end: &str) -> String {
    if value.chars().count() <= limit {
        return value.to_owned();
    }
    let cut: String = value.chars().take(limit).collect();
    cut.trim_end().to_owned() + end
}

/// The states of `php_strip_tags_ex`.
#[derive(Clone, Copy, PartialEq)]
enum StripState {
    Text,
    Tag,
    Php,
    Declaration,
    Comment,
}

/// `strip_tags($html)`: the state machine of PHP's `php_strip_tags_ex` without allowed tags. A `<`
/// followed by whitespace stays text, a `<` inside a tag nests, quotes inside a tag hide its `>`,
/// and `<!-- -->` comments, `<! >` declarations and `<? ?>` blocks are dropped.
pub fn strip_tags(html: &str) -> String {
    let chars: Vec<char> = html.chars().collect();
    let at = |index: usize| chars.get(index).copied().unwrap_or('\0');
    let before = |index: usize, back: usize| index.checked_sub(back).map_or('\0', |index| chars[index]);
    let is_space = |character: char| matches!(character, ' ' | '\t' | '\n' | '\x0b' | '\x0c' | '\r');

    let mut out = String::with_capacity(html.len());
    let mut state = StripState::Text;
    let (mut depth, mut brackets) = (0usize, 0i64);
    let mut in_quote: Option<char> = None;
    let mut last = '\0';
    let mut is_xml = false;
    let toggle_quote = |in_quote: &mut Option<char>, character: char| {
        if in_quote.is_none() || *in_quote == Some(character) {
            *in_quote = if in_quote.is_some() { None } else { Some(character) };
        }
    };

    let mut index = 0;
    while index < chars.len() {
        let character = chars[index];

        match state {
            StripState::Text => match character {
                '\0' => {}
                '<' if in_quote.is_some() => {}
                '<' if is_space(at(index + 1)) => out.push(character),
                '<' => {
                    last = '<';
                    state = StripState::Tag;
                }
                '>' if depth > 0 => depth -= 1,
                '>' if in_quote.is_some() => {}
                _ => out.push(character),
            },
            StripState::Tag => match character {
                '<' if in_quote.is_some() || is_space(at(index + 1)) => {}
                '<' => depth += 1,
                '>' if depth > 0 => depth -= 1,
                '>' if in_quote.is_some() => {}
                '>' => {
                    last = '>';
                    if !(is_xml && before(index, 1) == '-') {
                        in_quote = None;
                        is_xml = false;
                        state = StripState::Text;
                    }
                }
                '"' | '\'' if index > 0 => toggle_quote(&mut in_quote, character),
                '!' if before(index, 1) == '<' => {
                    state = StripState::Declaration;
                    last = character;
                }
                '?' if before(index, 1) == '<' => {
                    brackets = 0;
                    state = StripState::Php;
                }
                _ => {}
            },
            StripState::Php => match character {
                '(' if last != '"' && last != '\'' => {
                    last = '(';
                    brackets += 1;
                }
                ')' if last != '"' && last != '\'' => {
                    last = ')';
                    brackets -= 1;
                }
                '>' if depth > 0 => depth -= 1,
                '>' if in_quote.is_some() => {}
                '>' => {
                    if brackets == 0 && last != '"' && before(index, 1) == '?' {
                        in_quote = None;
                        state = StripState::Text;
                    }
                }
                '"' | '\'' => {
                    if index > 0 && before(index, 1) != '\\' {
                        if last == character {
                            last = '\0';
                        } else if last != '\\' {
                            last = character;
                        }
                    }
                    if index > 0 {
                        toggle_quote(&mut in_quote, character);
                    }
                }
                'l' | 'L'
                    if index > 4
                        && before(index, 1).eq_ignore_ascii_case(&'m')
                        && before(index, 2).eq_ignore_ascii_case(&'x')
                        && before(index, 3) == '?'
                        && before(index, 4) == '<' =>
                {
                    state = StripState::Tag;
                    is_xml = true;
                }
                _ => {}
            },
            StripState::Declaration => match character {
                '>' if depth > 0 => depth -= 1,
                '>' if in_quote.is_some() => {}
                '>' => {
                    in_quote = None;
                    state = StripState::Text;
                }
                '"' | '\'' if index > 0 && before(index, 1) != '\\' => toggle_quote(&mut in_quote, character),
                '-' if before(index, 1) == '-' && before(index, 2) == '!' => state = StripState::Comment,
                'E' | 'e'
                    if index > 6
                        && (1..=6)
                            .map(|back| before(index, back).to_ascii_lowercase())
                            .eq("doctyp".chars().rev()) =>
                {
                    state = StripState::Tag;
                }
                _ => {}
            },
            StripState::Comment => {
                if character == '>' && in_quote.is_none() && before(index, 1) == '-' && before(index, 2) == '-' {
                    state = StripState::Text;
                }
            }
        }

        index += 1;
    }

    out
}

/// `nl2br`: inserts `<br />` before each line break.
pub fn nl2br(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '\r' if chars.peek() == Some(&'\n') => {
                chars.next();
                out.push_str("<br />\r\n");
            }
            '\n' if chars.peek() == Some(&'\r') => {
                chars.next();
                out.push_str("<br />\n\r");
            }
            '\r' | '\n' => {
                out.push_str("<br />");
                out.push(character);
            }
            character => out.push(character),
        }
    }
    out
}

/// `wordwrap($text, $width, $break)` without `$cut`: replaces the spaces after which a line would
/// pass `width` bytes with `line_break`, leaving longer words whole.
pub fn wordwrap(text: &str, width: usize, line_break: &str) -> String {
    let bytes = text.as_bytes();
    let break_bytes = line_break.as_bytes();

    if bytes.is_empty() || break_bytes.is_empty() {
        return text.to_owned();
    }

    let mut wrapped_at = Vec::new();
    let (mut last_start, mut last_space) = (0, 0);
    let mut current = 0;

    while current < bytes.len() {
        if bytes[current] == break_bytes[0]
            && current + break_bytes.len() < bytes.len()
            && bytes[current..].starts_with(break_bytes)
        {
            current += break_bytes.len() - 1;
            last_start = current + 1;
            last_space = last_start;
        } else if bytes[current] == b' ' {
            if current - last_start >= width {
                wrapped_at.push(current);
                last_start = current + 1;
            }
            last_space = current;
        } else if current - last_start >= width && last_start < last_space {
            wrapped_at.push(last_space);
            last_start = last_space + 1;
            last_space = last_start;
        }

        current += 1;
    }

    let mut out = Vec::with_capacity(bytes.len() + wrapped_at.len() * break_bytes.len());
    for (index, byte) in bytes.iter().enumerate() {
        if wrapped_at.contains(&index) {
            out.extend_from_slice(break_bytes);
        } else {
            out.push(*byte);
        }
    }

    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

/// `addslashes`.
pub fn addslashes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\'' | '"' | '\\' => {
                out.push('\\');
                out.push(character);
            }
            '\0' => out.push_str("\\0"),
            character => out.push(character),
        }
    }
    out
}

/// `stripcslashes`: unescapes C-style sequences.
pub fn stripcslashes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(character) = chars.next() {
        if character != '\\' {
            out.push(character);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('a') => out.push('\x07'),
            Some('v') => out.push('\x0b'),
            Some('b') => out.push('\x08'),
            Some('f') => out.push('\x0c'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

/// `http_build_query` with PHP's default `+` encoding of spaces and `a[b]=c` nesting.
pub fn http_build_query(data: &Map<String, Value>) -> String {
    let mut pairs = Vec::new();
    for (key, value) in data {
        build_query_pairs(&crate::support::routes::urlencode(key), value, &mut pairs);
    }
    pairs.join("&")
}

fn build_query_pairs(prefix: &str, value: &Value, pairs: &mut Vec<String>) {
    use crate::support::routes::urlencode;

    match value {
        Value::Null => {}
        Value::Object(map) => {
            for (key, value) in map {
                build_query_pairs(&format!("{prefix}%5B{}%5D", urlencode(key)), value, pairs);
            }
        }
        Value::Array(items) => {
            for (index, value) in items.iter().enumerate() {
                build_query_pairs(&format!("{prefix}%5B{index}%5D"), value, pairs);
            }
        }
        Value::Bool(flag) => pairs.push(format!("{prefix}={}", u8::from(*flag))),
        Value::Number(number) => pairs.push(format!("{prefix}={number}")),
        Value::String(text) => pairs.push(format!("{prefix}={}", urlencode(text))),
    }
}

/// `json_encode($value)` with PHP's default flags: slashes escaped as `\/` and every character
/// outside ASCII as a `\uXXXX` escape (UTF-16).
pub fn json_encode(value: &Value) -> String {
    let encoded = value.to_string();
    let mut out = String::with_capacity(encoded.len());
    for character in encoded.chars() {
        match character {
            '/' => out.push_str("\\/"),
            character if character.is_ascii() => out.push(character),
            character => {
                let mut units = [0u16; 2];
                for unit in character.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
    }
    out
}

/// PHP's `date()` format characters.
pub fn date(format: &str, time: &ZonedDateTime) -> String {
    let mut out = String::new();
    let mut chars = format.chars();
    while let Some(character) = chars.next() {
        let part = match character {
            'd' => format!("{:02}", time.day()),
            'D' => time.strftime("%a").to_string(),
            'j' => time.day().to_string(),
            'l' => time.strftime("%A").to_string(),
            'N' => time.weekday().to_monday_one_offset().to_string(),
            'w' => time.weekday().to_sunday_zero_offset().to_string(),
            'z' => (time.day_of_year() - 1).to_string(),
            'F' => time.strftime("%B").to_string(),
            'M' => time.strftime("%b").to_string(),
            'm' => format!("{:02}", time.month()),
            'n' => time.month().to_string(),
            't' => time.days_in_month().to_string(),
            'L' => u8::from(time.in_leap_year()).to_string(),
            'Y' => time.year().to_string(),
            'y' => format!("{:02}", time.year() % 100),
            'a' => if time.hour() < 12 { "am" } else { "pm" }.to_owned(),
            'A' => if time.hour() < 12 { "AM" } else { "PM" }.to_owned(),
            'g' => (((time.hour() + 11) % 12) + 1).to_string(),
            'G' => time.hour().to_string(),
            'h' => format!("{:02}", ((time.hour() + 11) % 12) + 1),
            'H' => format!("{:02}", time.hour()),
            'i' => format!("{:02}", time.minute()),
            's' => format!("{:02}", time.second()),
            'u' => format!("{:06}", time.subsec_nanosecond() / 1000),
            'v' => format!("{:03}", time.millisecond()),
            'e' => time.time_zone().iana_name().unwrap_or("UTC").to_owned(),
            'T' => time.strftime("%Z").to_string(),
            'P' => time.strftime("%:z").to_string(),
            'O' => time.strftime("%z").to_string(),
            'U' => time.timestamp().as_second().to_string(),
            'c' => date("Y-m-d\\TH:i:sP", time),
            'r' => date("D, d M Y H:i:s O", time),
            '\\' => chars.next().map(String::from).unwrap_or_default(),
            other => other.to_string(),
        };
        out.push_str(&part);
    }
    out
}

/// The application timezone (`config('app.timezone')`).
pub fn timezone() -> String {
    laravel::config()
        .section::<crate::config::bagisto::Bagisto>()
        .timezone
        .clone()
}

/// The current time in the application timezone, as Carbon's `now()` gives it.
pub fn now() -> ZonedDateTime {
    let now = laravel::now();
    now.in_tz(&timezone()).unwrap_or(now)
}

/// Parses a date the way `Carbon::parse` reads Bagisto's stored values: `Y-m-d H:i:s` in the
/// application timezone, ISO 8601 with an offset, or a plain date.
pub fn parse_date(value: &str) -> Option<ZonedDateTime> {
    use laravel::time::{Timestamp, civil};

    let value = value.trim();
    let tz = timezone();
    if let Ok(timestamp) = value.parse::<Timestamp>() {
        return timestamp.in_tz(&tz).ok();
    }
    if let Ok(datetime) = civil::DateTime::strptime("%Y-%m-%d %H:%M:%S", value) {
        return datetime.in_tz(&tz).ok();
    }
    if let Ok(datetime) = value.parse::<civil::DateTime>() {
        return datetime.in_tz(&tz).ok();
    }
    if let Ok(date) = value.parse::<civil::Date>() {
        return date.in_tz(&tz).ok();
    }
    None
}

/// A PCRE pattern with its delimiters and flags (`/^[^\\]+$/u`) as a regex: `i`, `m`, `s` and `x`
/// carry over, `u` is how Rust's regexes match anyway. `None` when it has no delimiters or does
/// not compile.
pub fn regex(pattern: &str) -> Option<Regex> {
    let delimiter = pattern.chars().next()?;
    let end = pattern.rfind(delimiter).filter(|end| *end > 0)?;

    let flags: String = pattern[end + 1..]
        .chars()
        .filter(|flag| "imsx".contains(*flag))
        .collect();
    let body = &pattern[delimiter.len_utf8()..end];
    let body = if flags.is_empty() {
        body.to_owned()
    } else {
        format!("(?{flags}){body}")
    };

    Regex::new(&body).ok()
}

/// `preg_replace($pattern, $replacement, $subject)`, with PHP's `$1` back references.
pub fn preg_replace(pattern: &str, replacement: &str, subject: &str) -> String {
    match regex(pattern) {
        Some(regex) => regex.replace_all(subject, replacement).into_owned(),
        None => subject.to_owned(),
    }
}

/// `is_numeric($text)`: a decimal number, optionally signed, with a fraction or an exponent, and
/// whitespace around it.
pub fn is_numeric(text: &str) -> bool {
    let text = text.trim_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);

    unsigned.starts_with(|character: char| character.is_ascii_digit() || character == '.')
        && unsigned
            .chars()
            .all(|character| character.is_ascii_digit() || matches!(character, '.' | 'e' | 'E' | '+' | '-'))
        && text.parse::<f64>().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_format_matches_php() {
        assert_eq!(number_format(1234.565, 2, ".", ","), "1,234.57");
        assert_eq!(number_format(-0.004, 2, ".", ","), "0.00");
        assert_eq!(number_format(1_000_000.0, 0, ".", " "), "1 000 000");
        assert_eq!(number_format(-1234.5, 1, ",", "."), "-1.234,5");
    }

    #[test]
    fn floats_print_like_php() {
        assert_eq!(float_to_string(1.0), "1");
        assert_eq!(float_to_string(0.1 + 0.2), "0.3");
        assert_eq!(float_to_string(12.5), "12.5");
        assert_eq!(float_to_string(-3.25), "-3.25");
        assert_eq!(float_to_string(1e20), "1.0E+20");
    }

    #[test]
    fn string_helpers_match_php() {
        assert_eq!(ucwords("hello wORLD"), "Hello WORLD");
        assert_eq!(basename("/a/b/c.png"), "c.png");
        assert_eq!(str_limit("The quick brown fox", 9, "..."), "The quick...");
        assert_eq!(strip_tags("<p class=\"a>b\">Hi</p> there"), "Hi there");
        assert_eq!(
            strip_tags("if (a < b) { x = \"y\"; } done"),
            "if (a < b) { x = \"y\"; } done"
        );
        assert_eq!(strip_tags("<!-- <p>x</p> -->kept"), "kept");
        assert_eq!(strip_tags("<!DOCTYPE html><p>t</p>"), "t");
        assert_eq!(strip_tags("<x a=\"<\">in</x>out"), "inout");
        assert_eq!(strip_tags("<?php echo \"?>\"; ?>after"), "after");
        assert_eq!(strip_tags("it's <b class='q'>bold</b>"), "it's bold");
        assert_eq!(strip_tags("1 <2 > 0"), "1  0");
        assert_eq!(nl2br("a\nb"), "a<br />\nb");
        assert_eq!(addslashes("O'Re\"il"), "O\\'Re\\\"il");
    }

    #[test]
    fn date_formats_like_php() {
        let time: ZonedDateTime = "2026-03-05T14:07:09+05:30[Asia/Kolkata]".parse().unwrap();
        assert_eq!(date("Y-m-d H:i:s", &time), "2026-03-05 14:07:09");
        assert_eq!(date("D, j M y g:i A", &time), "Thu, 5 Mar 26 2:07 PM");
        assert_eq!(date("\\Y\\e\\s", &time), "Yes");
    }

    #[test]
    fn http_build_query_nests_like_php() {
        let data = serde_json::json!({"a": "b c", "f": {"x": 1}, "l": ["p", "q"]});
        assert_eq!(
            http_build_query(data.as_object().unwrap()),
            "a=b+c&f%5Bx%5D=1&l%5B0%5D=p&l%5B1%5D=q"
        );
    }
}
