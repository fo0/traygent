//! JSON strings that hold half a surrogate pair. `JSON.stringify` writes one for a text cut
//! in the middle of an emoji (`"cut \ud83d"`); it is valid JSON, but no `String` can hold it
//! and serde_json refuses it. One such text must not make a whole file unreadable.
//!
//! In memory such a half stands as [`MARK`] and its four hex digits, and a real [`MARK`]
//! twice. So every text of a file has exactly one form, whatever escapes it was written in,
//! and no two share one: comparing, looking up and sorting out by name or prefix work on it
//! as on any other string. Any other text is just itself.
use serde::de::{Deserialize, Deserializer, Error, Visitor};
use serde_json::Value;

/// The last code point there is, a noncharacter no text uses.
const MARK: char = '\u{10FFFF}';

/// The text behind a JSON string token whose syntax was checked already ([`RawValue`]).
///
/// [`RawValue`]: serde_json::value::RawValue
pub(super) fn read(token: &str) -> Option<String> {
    match serde_json::from_str::<String>(token) {
        Ok(text) => Some(marks_doubled(&text)),
        Err(_) => serde_json::from_str::<Halves>(token)
            .ok()
            .map(|text| text.0),
    }
}

fn marks_doubled(text: &str) -> String {
    text.replace(MARK, "\u{10FFFF}\u{10FFFF}")
}

/// A string serde_json hands over as bytes: UTF-8 but for the halves, which it encodes like
/// any other code point of their size.
struct Halves(String);

impl<'de> Deserialize<'de> for Halves {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Bytes;
        impl Visitor<'_> for Bytes {
            type Value = Halves;
            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a JSON string")
            }
            fn visit_bytes<E: Error>(self, bytes: &[u8]) -> Result<Halves, E> {
                with_halves(bytes)
                    .map(Halves)
                    .ok_or_else(|| E::custom("not a text"))
            }
        }
        deserializer.deserialize_bytes(Bytes)
    }
}

fn with_halves(mut bytes: &[u8]) -> Option<String> {
    let mut text = String::new();
    loop {
        let valid = match std::str::from_utf8(bytes) {
            Ok(rest) => return Some(text + &marks_doubled(rest)),
            Err(error) => error.valid_up_to(),
        };
        let (before, rest) = bytes.split_at(valid);
        text.push_str(&marks_doubled(std::str::from_utf8(before).ok()?));
        // U+D800 to U+DFFF in three bytes: 1101_10xx at the least.
        let [0xED, high @ 0xA0..=0xBF, low @ 0x80..=0xBF, after @ ..] = rest else {
            return None;
        };
        let half = 0xD000 | (u32::from(high & 0x3F) << 6) | u32::from(low & 0x3F);
        text.push_str(&format!("{MARK}{half:04x}"));
        bytes = after;
    }
}

/// The text as a JSON string token, a half as the escape `JSON.stringify` writes.
pub(super) fn token(text: &str) -> String {
    let token = Value::from(text).to_string();
    unmarked(token, |half| format!("\\u{half}"))
}

/// The text as it can be shown: what is cut off shows as U+FFFD.
pub(super) fn shown(text: &str) -> String {
    unmarked(text.to_string(), |_| char::REPLACEMENT_CHARACTER.into())
}

/// `text` with every half replaced by what `write` makes of its four hex digits.
fn unmarked(text: String, write: impl Fn(&str) -> String) -> String {
    if !text.contains(MARK) {
        return text;
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some((before, after)) = rest.split_once(MARK) {
        out.push_str(before);
        match after.strip_prefix(MARK) {
            Some(after) => {
                out.push(MARK);
                rest = after;
            }
            None => {
                let (half, after) = after.split_at_checked(4).unwrap_or((after, ""));
                out.push_str(&write(half));
                rest = after;
            }
        }
    }
    out + rest
}
