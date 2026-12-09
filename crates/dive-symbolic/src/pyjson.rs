//! JSON values and the text Python's `json` module writes for them.
//!
//! Rows, traces, predicates and receipts are compared byte for byte with the
//! Python engine, and receipts are signed over the text. So the engine writes
//! JSON itself instead of going through `serde_json`: objects keep insertion
//! order, integers are exact at any size, and the separators and escapes are
//! Python's.
//!
//! [`dumps`] writes everything but floats today. Slice F1 fills
//! [`float_repr`] and [`pack`] from CPython-generated vectors.

use std::fmt::Write as _;

use num_bigint::BigInt;

use crate::error::Error;
use crate::ordered::OrderedMap;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "Python JSON text";

/// A JSON value with ordered objects and exact integers.
///
/// ```
/// use dive_symbolic::pyjson::{self, Json};
///
/// let row = Json::object([
///     ("verdict", Json::from("success")),
///     ("distinct", Json::from(3_u64)),
///     ("invariants", Json::Array(vec![Json::from("TypeOK")])),
/// ]);
/// assert_eq!(
///     pyjson::dumps(&row)?,
///     r#"{"verdict": "success", "distinct": 3, "invariants": ["TypeOK"]}"#
/// );
/// # Ok::<(), dive_symbolic::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    /// `null` (Python `None`).
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// An integer of any size.
    Int(BigInt),
    /// A float.
    Float(f64),
    /// A string.
    Str(String),
    /// An array.
    Array(Vec<Json>),
    /// An object, in insertion order.
    Object(OrderedMap<String, Json>),
}

impl Json {
    /// An object with these pairs, in this order.
    pub fn object<K: Into<String>>(pairs: impl IntoIterator<Item = (K, Json)>) -> Self {
        Self::Object(
            pairs
                .into_iter()
                .map(|(key, value)| (key.into(), value))
                .collect(),
        )
    }

    /// The string, when this is one.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(text) => Some(text),
            _ => None,
        }
    }

    /// The integer, when this is one.
    #[must_use]
    pub fn as_int(&self) -> Option<&BigInt> {
        match self {
            Self::Int(number) => Some(number),
            _ => None,
        }
    }

    /// The Boolean, when this is one.
    #[must_use]
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(flag) => Some(*flag),
            _ => None,
        }
    }

    /// The member `key`, when this is an object that has it.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Self::Object(members) => members.get(&key.to_owned()),
            _ => None,
        }
    }
}

impl From<bool> for Json {
    fn from(flag: bool) -> Self {
        Self::Bool(flag)
    }
}

impl From<&str> for Json {
    fn from(text: &str) -> Self {
        Self::Str(text.to_owned())
    }
}

impl From<String> for Json {
    fn from(text: String) -> Self {
        Self::Str(text)
    }
}

impl From<BigInt> for Json {
    fn from(number: BigInt) -> Self {
        Self::Int(number)
    }
}

impl From<num_bigint::BigUint> for Json {
    fn from(number: num_bigint::BigUint) -> Self {
        Self::Int(number.into())
    }
}

impl From<u64> for Json {
    fn from(number: u64) -> Self {
        Self::Int(number.into())
    }
}

impl From<i64> for Json {
    fn from(number: i64) -> Self {
        Self::Int(number.into())
    }
}

impl From<usize> for Json {
    fn from(number: usize) -> Self {
        Self::Int(number.into())
    }
}

impl<T: Into<Json>> From<Option<T>> for Json {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}

impl<T: Into<Json>> From<Vec<T>> for Json {
    fn from(items: Vec<T>) -> Self {
        Self::Array(items.into_iter().map(Into::into).collect())
    }
}

/// The text of `json.dumps(value)` with Python's defaults: `", "` and `": "`
/// separators, insertion order, ASCII-only strings.
///
/// # Errors
///
/// [`Error::NotPorted`] for a value that holds a float, until slice F1 lands.
pub fn dumps(value: &Json) -> Result<String, Error> {
    let mut out = String::new();
    write(&mut out, value)?;
    Ok(out)
}

/// The bytes of `json.dumps(value, ensure_ascii=True, separators=(",", ":"),
/// sort_keys=True)`: the canonical form receipts are signed over.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice F1 lands.
pub fn pack(value: &Json) -> Result<Vec<u8>, Error> {
    let _ = value;
    Err(Error::not_ported(AREA))
}

/// Python's `repr` of a float, as `json.dumps` writes it.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice F1 lands.
pub fn float_repr(value: f64) -> Result<String, Error> {
    let _ = value;
    Err(Error::not_ported(AREA))
}

fn write(out: &mut String, value: &Json) -> Result<(), Error> {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(true) => out.push_str("true"),
        Json::Bool(false) => out.push_str("false"),
        Json::Int(number) => out.push_str(&number.to_string()),
        Json::Float(number) => out.push_str(&float_repr(*number)?),
        Json::Str(text) => write_string(out, text),
        Json::Array(items) => {
            out.push('[');
            for (position, item) in items.iter().enumerate() {
                if position > 0 {
                    out.push_str(", ");
                }
                write(out, item)?;
            }
            out.push(']');
        }
        Json::Object(members) => {
            out.push('{');
            for (position, (key, member)) in members.iter().enumerate() {
                if position > 0 {
                    out.push_str(", ");
                }
                write_string(out, key);
                out.push_str(": ");
                write(out, member)?;
            }
            out.push('}');
        }
    }
    Ok(())
}

/// `CPython`'s `py_encode_basestring_ascii`: printable ASCII stays, the short
/// escapes are used where JSON has them, and everything else is `\uXXXX` in
/// lower-case hex, with a surrogate pair above the basic plane.
fn write_string(out: &mut String, text: &str) {
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(character),
            _ => {
                let mut units = [0_u16; 2];
                for unit in character.encode_utf16(&mut units) {
                    // Writing to a String cannot fail.
                    let _ = write!(out, "\\u{unit:04x}");
                }
            }
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::{Json, dumps};
    use crate::error::Error;

    fn text(value: &Json) -> String {
        dumps(value).unwrap_or_else(|error| error.to_string())
    }

    // Each expectation is the output of CPython 3.11's json.dumps.
    #[test]
    fn strings_use_python_escapes() {
        assert_eq!(text(&Json::from("a\"b\\c")), r#""a\"b\\c""#);
        assert_eq!(text(&Json::from("\n\r\t\u{8}\u{c}")), r#""\n\r\t\b\f""#);
        assert_eq!(text(&Json::from("\u{1}\u{7f}")), r#""\u0001\u007f""#);
        assert_eq!(text(&Json::from("é\u{1f600}")), r#""\u00e9\ud83d\ude00""#);
        assert_eq!(text(&Json::from("~ /")), r#""~ /""#);
    }

    #[test]
    fn containers_use_python_separators() {
        assert_eq!(text(&Json::Array(Vec::new())), "[]");
        assert_eq!(text(&Json::object::<String>([])), "{}");
        let nested = Json::object([
            ("b", Json::from(vec![1_u64, 2])),
            ("a", Json::Null),
            ("c", Json::from(true)),
        ]);
        assert_eq!(text(&nested), r#"{"b": [1, 2], "a": null, "c": true}"#);
        assert_eq!(nested.get("c").and_then(Json::as_bool), Some(true));
    }

    #[test]
    fn integers_are_exact() {
        let big = "13385471536000000000000000000000000000001";
        let number: num_bigint::BigInt = big.parse().unwrap_or_default();
        assert_eq!(text(&Json::Int(number)), big);
        assert_eq!(text(&Json::from(-7_i64)), "-7");
    }

    #[test]
    fn floats_wait_for_their_slice() {
        assert_eq!(dumps(&Json::Float(0.5)), Err(Error::NotPorted(super::AREA)));
    }
}
