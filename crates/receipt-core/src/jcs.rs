//! RFC 8785, JSON Canonicalisation Scheme.
//!
//! Three rules carry the whole thing. Object members are sorted by the UTF-16 code
//! units of their names, not by their UTF-8 bytes, which differ above U+FFFF.
//! Strings use the shortest legal escape. Numbers use the ECMAScript
//! `Number::toString` form, which for every integer a receipt carries is the plain
//! decimal integer.

use serde_json::{Map, Value};
use std::fmt::Write as _;

/// Canonical bytes for a value. Infallible: every `Value` has a canonical form.
pub fn canonicalize(value: &Value) -> Vec<u8> {
    let mut out = String::new();
    write_value(&mut out, value);
    out.into_bytes()
}

fn write_value(out: &mut String, value: &Value) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(n) => out.push_str(&number(n)),
        Value::String(s) => write_string(out, s),
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_value(out, item);
            }
            out.push(']');
        }
        Value::Object(map) => write_object(out, map),
    }
}

fn write_object(out: &mut String, map: &Map<String, Value>) {
    let mut keys: Vec<&String> = map.keys().collect();
    keys.sort_by_key(|k| utf16(k));
    out.push('{');
    for (i, key) in keys.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        write_string(out, key);
        out.push(':');
        write_value(out, &map[*key]);
    }
    out.push('}');
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn write_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{9}' => out.push_str("\\t"),
            '\u{a}' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\u{d}' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// ECMAScript `Number::toString`, which is what RFC 8785 points at.
fn number(n: &serde_json::Number) -> String {
    if let Some(i) = n.as_i64() {
        return i.to_string();
    }
    if let Some(u) = n.as_u64() {
        return u.to_string();
    }
    es_double(n.as_f64().expect("json number is i64, u64 or f64"))
}

/// The ECMAScript 2024 number-to-string algorithm, section 6.1.6.1.20.
pub fn es_double(v: f64) -> String {
    if v == 0.0 {
        return "0".to_string();
    }
    if v.is_nan() || v.is_infinite() {
        // Neither can appear in JSON. Canonicalising one is a programming error,
        // and failing loudly beats emitting bytes nobody can verify.
        panic!("not a finite number: {v}");
    }
    if v < 0.0 {
        return format!("-{}", es_double(-v));
    }
    // Shortest decimal that round-trips, as digits and a decimal exponent.
    let shortest = format!("{v:e}"); // e.g. "1.5e2", "5e-324"
    let (mantissa, exp) = shortest.split_once('e').expect("exponential form");
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let digits = digits.trim_end_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    let k = digits.len() as i64;
    let n = exp.parse::<i64>().expect("decimal exponent") + 1;

    if k <= n && n <= 21 {
        format!("{digits}{}", "0".repeat((n - k) as usize))
    } else if 0 < n && n <= 21 {
        format!("{}.{}", &digits[..n as usize], &digits[n as usize..])
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", "0".repeat((-n) as usize))
    } else {
        let head = &digits[..1];
        let tail = &digits[1..];
        let e = n - 1;
        let sign = if e >= 0 { "+" } else { "-" };
        if tail.is_empty() {
            format!("{head}e{sign}{}", e.abs())
        } else {
            format!("{head}.{tail}e{sign}{}", e.abs())
        }
    }
}
