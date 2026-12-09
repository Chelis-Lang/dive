//! Finite scalar keys and their Python `repr` order.
//!
//! The Python engine sorts function indices, set members and layout paths
//! with `sorted(..., key=repr)`. The static variable order and every count
//! derived from it depend on that order, so the port reproduces `repr` for
//! the key alphabet exactly.
//!
//! What the engine asks of `repr`, by call site in `scripts/symbolic`:
//!
//! | Python | Here |
//! |---|---|
//! | `sorted(keys, key=repr)`: `allocate`'s `indices`, `static_set`, `subset_choices`, the escapes of `inferred_layout` | [`sorted`], [`compare`], [`Interner::sort`] |
//! | `tuple(map(repr, path))` and `repr(path[1])` in `allocate`'s leaf order | [`path_reprs`], [`repr`] |
//! | `sorted(extra, key=repr)` on `(path, key)` pairs: `Grow`, `domain_members` | [`coord_repr`], [`sort_by_repr`] |
//! | `json.dumps` of a key or of such a pair | [`Key::to_json`], [`coord_json`] |
//!
//! A `repr` order is a string order: `('int', 10)` sorts before `('int', 2)`,
//! `'p1'` before `'p10'` before `'p2'`, and a model value before every tagged
//! tuple.
//!
//! Names are reproduced for every character up to U+00FF. `CPython` escapes a
//! character above that range when its Unicode database calls it
//! unprintable, which changes with the interpreter's Unicode version, so
//! such a name is refused by name.
//!
//! Ported from `scripts/symbolic/engine.py` (`literal`, `integer`, `padding`
//! and every `sorted(..., key=repr)`). The vectors of
//! `tests/fixtures/python-text.json` are `CPython`'s own output.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::fmt::Write as _;

use crate::error::Error;
use crate::pyjson::{self, Json};

/// The area this module covers.
pub const AREA: &str = "Python repr order";

/// One finite scalar: an alternative of an atom, a member of a set or an
/// index of a function.
///
/// The Python engine writes a model value as a bare `str` and every other
/// kind as a tagged tuple; the variants follow that alphabet.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// A model value, by name (Python `'a'`). The name of a state variable
    /// at the head of a layout path is written the same way.
    Model(String),
    /// A TLA+ string (Python `('string', 'a')`).
    Str(String),
    /// An integer in the nominal TLC range (Python `('int', 1)`).
    Int(i64),
    /// A Boolean (Python `('boolean', True)`).
    Bool(bool),
    /// A record, fields sorted by name (Python `('record', (('f', k), ...))`).
    Record(Vec<(String, Key)>),
    /// A tuple (Python `('tuple', (k, ...))`).
    Tuple(Vec<Key>),
    /// A finite set of scalars in `repr` order (Python `('subset', (k, ...))`).
    Subset(Vec<Key>),
    /// A spare bit pattern of a scalar field (Python `('padding', i)`).
    Padding(usize),
}

impl Key {
    /// Whether this is a spare bit pattern: the Python engine's `padding`.
    ///
    /// ```
    /// use dive_symbolic::pyrepr::Key;
    ///
    /// assert!(Key::Padding(3).is_padding());
    /// assert!(!Key::Int(3).is_padding());
    /// ```
    #[must_use]
    pub fn is_padding(&self) -> bool {
        matches!(self, Self::Padding(_))
    }

    /// The value `json.dumps` sees for this key: a tuple is a list and a
    /// model value is a string.
    ///
    /// ```
    /// use dive_symbolic::pyjson;
    /// use dive_symbolic::pyrepr::Key;
    ///
    /// let key = Key::Record(vec![("f".into(), Key::Bool(true))]);
    /// assert_eq!(pyjson::dumps(&key.to_json())?, r#"["record", [["f", ["boolean", true]]]]"#);
    /// assert_eq!(pyjson::dumps(&Key::Model("a".into()).to_json())?, r#""a""#);
    /// # Ok::<(), dive_symbolic::Error>(())
    /// ```
    #[must_use]
    pub fn to_json(&self) -> Json {
        let tagged = |tag: &str, body: Json| Json::Array(vec![Json::from(tag), body]);
        let list = |items: &[Key]| Json::Array(items.iter().map(Key::to_json).collect());
        match self {
            Self::Model(name) => Json::from(name.as_str()),
            Self::Str(text) => tagged("string", Json::from(text.as_str())),
            Self::Int(number) => tagged("int", Json::from(*number)),
            Self::Bool(flag) => tagged("boolean", Json::from(*flag)),
            Self::Record(fields) => {
                let field = |(name, item): &(String, Key)| {
                    Json::Array(vec![Json::from(name.as_str()), item.to_json()])
                };
                tagged("record", Json::Array(fields.iter().map(field).collect()))
            }
            Self::Tuple(items) => tagged("tuple", list(items)),
            Self::Subset(items) => tagged("subset", list(items)),
            Self::Padding(index) => tagged("padding", Json::from(*index)),
        }
    }
}

/// Python's `repr` of a `str`: single quotes unless the text has a single
/// quote and no double quote; the backslash, the quote in use, tab, line feed
/// and carriage return escaped by name; every other unprintable character as
/// `\xNN`.
///
/// ```
/// use dive_symbolic::pyrepr::str_repr;
///
/// assert_eq!(str_repr("p1")?, "'p1'");
/// assert_eq!(str_repr("it's")?, r#""it's""#);
/// assert_eq!(str_repr(r#"both ' and ""#)?, r#"'both \' and "'"#);
/// assert_eq!(str_repr("a\n\u{7f}\u{e9}")?, "'a\\n\\x7f\u{e9}'");
/// # Ok::<(), dive_symbolic::Error>(())
/// ```
///
/// # Errors
///
/// [`Error::Refusal`] when the text has a character above U+00FF.
pub fn str_repr(text: &str) -> Result<String, Error> {
    let mut out = String::with_capacity(text.len() + 2);
    write_str(&mut out, text)?;
    Ok(out)
}

/// Python's `repr` of a key.
///
/// ```
/// use dive_symbolic::pyrepr::{Key, repr};
///
/// assert_eq!(repr(&Key::Model("a".into()))?, "'a'");
/// assert_eq!(repr(&Key::Int(-3))?, "('int', -3)");
/// assert_eq!(repr(&Key::Bool(true))?, "('boolean', True)");
/// assert_eq!(repr(&Key::Tuple(vec![Key::Int(1)]))?, "('tuple', (('int', 1),))");
/// assert_eq!(repr(&Key::Subset(Vec::new()))?, "('subset', ())");
/// # Ok::<(), dive_symbolic::Error>(())
/// ```
///
/// # Errors
///
/// [`Error::Refusal`] when a name in the key has a character above U+00FF.
pub fn repr(key: &Key) -> Result<String, Error> {
    let mut out = String::new();
    write_key(&mut out, key)?;
    Ok(out)
}

/// The order of `sorted(..., key=repr)` on two keys.
///
/// ```
/// use std::cmp::Ordering;
/// use dive_symbolic::pyrepr::{Key, compare};
///
/// assert_eq!(compare(&Key::Int(10), &Key::Int(2))?, Ordering::Less);
/// assert_eq!(compare(&Key::Model("z".into()), &Key::Int(0))?, Ordering::Less);
/// # Ok::<(), dive_symbolic::Error>(())
/// ```
///
/// # Errors
///
/// [`Error::Refusal`] when a name in either key has a character above U+00FF.
pub fn compare(left: &Key, right: &Key) -> Result<Ordering, Error> {
    Ok(repr(left)?.cmp(&repr(right)?))
}

/// `sorted(items, key=repr)` for any `repr`: a stable sort that computes each
/// text once.
///
/// ```
/// use dive_symbolic::pyrepr::{Key, repr, sort_by_repr};
///
/// let keys = sort_by_repr(vec![Key::Int(2), Key::Int(10), Key::Int(1)], repr)?;
/// assert_eq!(keys, [Key::Int(1), Key::Int(10), Key::Int(2)]);
/// # Ok::<(), dive_symbolic::Error>(())
/// ```
///
/// # Errors
///
/// The first error `repr` gives.
pub fn sort_by_repr<T>(
    items: impl IntoIterator<Item = T>,
    repr: impl Fn(&T) -> Result<String, Error>,
) -> Result<Vec<T>, Error> {
    let mut keyed = items
        .into_iter()
        .map(|item| Ok((repr(&item)?, item)))
        .collect::<Result<Vec<_>, Error>>()?;
    keyed.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(keyed.into_iter().map(|(_, item)| item).collect())
}

/// `sorted(keys, key=repr)`.
///
/// ```
/// use dive_symbolic::pyrepr::{Key, sorted};
///
/// let model = |name: &str| Key::Model(name.into());
/// let keys = sorted([Key::Int(0), model("p2"), model("p10"), model("p1")])?;
/// assert_eq!(keys, [model("p1"), model("p10"), model("p2"), Key::Int(0)]);
/// # Ok::<(), dive_symbolic::Error>(())
/// ```
///
/// # Errors
///
/// [`Error::Refusal`] when a name in a key has a character above U+00FF.
pub fn sorted(keys: impl IntoIterator<Item = Key>) -> Result<Vec<Key>, Error> {
    sort_by_repr(keys, repr)
}

/// `tuple(map(repr, path))`: the part of a leaf's sort key that orders layout
/// paths. Vectors of strings compare as Python compares the tuples.
///
/// ```
/// use dive_symbolic::pyrepr::{Key, path_reprs};
///
/// let x = Key::Model("x".into());
/// let ten = path_reprs(&[x.clone(), Key::Int(10)])?;
/// let two = path_reprs(&[x.clone(), Key::Int(2)])?;
/// assert_eq!(ten, ["'x'", "('int', 10)"]);
/// assert!(path_reprs(&[x])? < ten && ten < two);
/// # Ok::<(), dive_symbolic::Error>(())
/// ```
///
/// # Errors
///
/// [`Error::Refusal`] when a name in the path has a character above U+00FF.
pub fn path_reprs(path: &[Key]) -> Result<Vec<String>, Error> {
    path.iter().map(repr).collect()
}

/// Python's `repr` of the pair `(path, key)`, with `path` a tuple of keys:
/// the sort key of a `Grow` member and of `domain_members`.
///
/// ```
/// use dive_symbolic::pyrepr::{Key, coord_repr};
///
/// let path = [Key::Model("x".into())];
/// assert_eq!(coord_repr(&path, &Key::Int(2))?, "(('x',), ('int', 2))");
/// # Ok::<(), dive_symbolic::Error>(())
/// ```
///
/// # Errors
///
/// [`Error::Refusal`] when a name has a character above U+00FF.
pub fn coord_repr(path: &[Key], key: &Key) -> Result<String, Error> {
    let mut out = String::from("(");
    write_tuple(&mut out, path, write_key)?;
    out.push_str(", ");
    write_key(&mut out, key)?;
    out.push(')');
    Ok(out)
}

/// The value `json.dumps` sees for the pair `(path, key)`.
///
/// ```
/// use dive_symbolic::pyjson;
/// use dive_symbolic::pyrepr::{Key, coord_json};
///
/// let member = coord_json(&[Key::Model("x".into())], &Key::Int(2));
/// assert_eq!(pyjson::dumps(&member)?, r#"[["x"], ["int", 2]]"#);
/// # Ok::<(), dive_symbolic::Error>(())
/// ```
#[must_use]
pub fn coord_json(path: &[Key], key: &Key) -> Json {
    Json::Array(vec![
        Json::Array(path.iter().map(Key::to_json).collect()),
        key.to_json(),
    ])
}

/// The name an [`Interner`] gives a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyId(usize);

impl KeyId {
    /// The position of the key in its interner, in order of first interning.
    ///
    /// ```
    /// use dive_symbolic::pyrepr::{Interner, Key};
    ///
    /// let mut keys = Interner::new();
    /// keys.intern(&Key::Int(7))?;
    /// assert_eq!(keys.intern(&Key::Int(8))?.index(), 1);
    /// # Ok::<(), dive_symbolic::Error>(())
    /// ```
    #[must_use]
    pub fn index(self) -> usize {
        self.0
    }
}

/// Keys with their `repr` computed once, so sorting and comparing them does
/// not print them again.
///
/// ```
/// use dive_symbolic::pyrepr::{Interner, Key};
///
/// let mut keys = Interner::new();
/// let two = keys.intern(&Key::Int(2))?;
/// let ten = keys.intern(&Key::Int(10))?;
/// assert_eq!(keys.intern(&Key::Int(2))?, two);
/// assert_eq!(keys.len(), 2);
/// assert_eq!(keys.key(ten), Some(&Key::Int(10)));
/// assert_eq!(keys.repr(ten), Some("('int', 10)"));
/// let mut order = [two, ten];
/// keys.sort(&mut order);
/// assert_eq!(order, [ten, two]);
/// # Ok::<(), dive_symbolic::Error>(())
/// ```
#[derive(Clone, Debug, Default)]
pub struct Interner {
    keys: Vec<Key>,
    reprs: Vec<String>,
    ids: HashMap<Key, KeyId>,
}

impl Interner {
    /// An empty interner.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// How many distinct keys are interned.
    #[must_use]
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    /// Whether no key is interned.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// The name of `key`, the same for equal keys.
    ///
    /// # Errors
    ///
    /// [`Error::Refusal`] when a name in the key has a character above
    /// U+00FF.
    pub fn intern(&mut self, key: &Key) -> Result<KeyId, Error> {
        if let Some(id) = self.ids.get(key) {
            return Ok(*id);
        }
        let text = repr(key)?;
        let id = KeyId(self.keys.len());
        self.keys.push(key.clone());
        self.reprs.push(text);
        self.ids.insert(key.clone(), id);
        Ok(id)
    }

    /// The key `id` names, when this interner gave it out.
    #[must_use]
    pub fn key(&self, id: KeyId) -> Option<&Key> {
        self.keys.get(id.0)
    }

    /// Python's `repr` of the key `id` names, when this interner gave it out.
    #[must_use]
    pub fn repr(&self, id: KeyId) -> Option<&str> {
        self.reprs.get(id.0).map(String::as_str)
    }

    /// The order of `sorted(..., key=repr)` on two interned keys.
    #[must_use]
    pub fn compare(&self, left: KeyId, right: KeyId) -> Ordering {
        self.repr(left).cmp(&self.repr(right))
    }

    /// Sorts interned keys as `sorted(..., key=repr)` does.
    pub fn sort(&self, ids: &mut [KeyId]) {
        ids.sort_by(|left, right| self.compare(*left, *right));
    }
}

fn write_key(out: &mut String, key: &Key) -> Result<(), Error> {
    // Writing to a String cannot fail.
    match key {
        Key::Model(name) => write_str(out, name)?,
        Key::Str(text) => {
            out.push_str("('string', ");
            write_str(out, text)?;
            out.push(')');
        }
        Key::Int(number) => {
            let _ = write!(out, "('int', {number})");
        }
        Key::Bool(true) => out.push_str("('boolean', True)"),
        Key::Bool(false) => out.push_str("('boolean', False)"),
        Key::Record(fields) => {
            out.push_str("('record', ");
            write_tuple(out, fields, |out, (name, item)| {
                out.push('(');
                write_str(out, name)?;
                out.push_str(", ");
                write_key(out, item)?;
                out.push(')');
                Ok(())
            })?;
            out.push(')');
        }
        Key::Tuple(items) => {
            out.push_str("('tuple', ");
            write_tuple(out, items, write_key)?;
            out.push(')');
        }
        Key::Subset(items) => {
            out.push_str("('subset', ");
            write_tuple(out, items, write_key)?;
            out.push(')');
        }
        Key::Padding(index) => {
            let _ = write!(out, "('padding', {index})");
        }
    }
    Ok(())
}

/// A Python tuple: `()`, `(a,)`, `(a, b)`.
fn write_tuple<T>(
    out: &mut String,
    items: &[T],
    item: impl Fn(&mut String, &T) -> Result<(), Error>,
) -> Result<(), Error> {
    out.push('(');
    for (position, element) in items.iter().enumerate() {
        if position > 0 {
            out.push_str(", ");
        }
        item(out, element)?;
    }
    if items.len() == 1 {
        out.push(',');
    }
    out.push(')');
    Ok(())
}

/// `CPython`'s `unicode_repr` for the characters whose printability is fixed.
fn write_str(out: &mut String, text: &str) -> Result<(), Error> {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    out.push(quote);
    for character in text.chars() {
        match character {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ if character == quote => {
                out.push('\\');
                out.push(character);
            }
            ' '..='~' | '\u{a1}'..='\u{ac}' | '\u{ae}'..='\u{ff}' => out.push(character),
            '\0'..='\u{a0}' | '\u{ad}' => {
                // Writing to a String cannot fail.
                let _ = write!(out, "\\x{:02x}", u32::from(character));
            }
            _ => {
                return Err(Error::refusal(format!(
                    "finite scalar name with a character above U+00FF: {}",
                    pyjson::string(text)
                )));
            }
        }
    }
    out.push(quote);
    Ok(())
}
