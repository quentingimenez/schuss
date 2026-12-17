//! Step 1 of the reading of a bundle: its bytes are JSON as `contracts/README.md` defines it.
//! That is RFC 8259 in UTF-8 without a BOM, with no key twice in one object (even written with an
//! escape), no lone half of a surrogate pair in a string, every number finite as a double, and at
//! most 64 nested arrays and objects, the root included.
//!
//! The reader moves forward by slicing what remains to read, never by counting: no loop of its
//! own waits on a position.

use alloc::collections::BTreeMap;
use alloc::collections::btree_map::Entry;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// The deepest nesting of arrays and objects, the root included.
const MAX_DEPTH: usize = 64;

/// The most bytes of a text of the bundle that a reason shows.
const SHOWN: usize = 64;

/// A JSON value.
pub(crate) enum Value {
    Null,
    Bool(bool),
    Number(Number),
    String(String),
    Array(Vec<Value>),
    /// The members, by key: each key once.
    Object(BTreeMap<String, Value>),
}

/// A JSON number.
#[derive(Clone, Copy)]
pub(crate) struct Number {
    /// The double nearest to the number, as `JSON.parse` reads it.
    pub(crate) value: f64,
    /// Whether it is written as an integer of the schema: digits only, maybe after a minus, but
    /// never `-0`.
    pub(crate) integer: bool,
}

/// Reads `bytes` as one JSON document, or says why they are not one.
pub(crate) fn parse(bytes: &[u8]) -> Result<Value, String> {
    let text = core::str::from_utf8(bytes).map_err(|_| fail("not UTF-8"))?;
    let mut parser = Parser { rest: text };
    let value = parser.value(0)?;
    parser.space();
    if parser.rest.is_empty() {
        Ok(value)
    } else {
        Err(fail("more after the document"))
    }
}

/// Why a text is not JSON.
fn fail(why: &str) -> String {
    format!("not JSON: {why}")
}

/// `text`, which the bundle wrote, as a reason shows it in the logs: on one line, its control and
/// invisible characters, quotes and backslashes escaped as Rust escapes them, and cut after
/// `SHOWN` bytes, with the length of the whole.
pub(crate) fn shown(text: &str) -> String {
    let mut shown = String::new();
    for c in text.chars() {
        let escaped: String = c.escape_debug().collect();
        if shown.len() + escaped.len() > SHOWN {
            return format!("{shown}... ({} bytes)", text.len());
        }
        shown.push_str(&escaped);
    }
    shown
}

/// A reader of JSON, with the text that remains to read.
struct Parser<'a> {
    rest: &'a str,
}

impl Parser<'_> {
    /// The next byte.
    fn peek(&self) -> Option<u8> {
        self.rest.as_bytes().first().copied()
    }

    /// Skips `len` bytes, all ASCII.
    fn skip(&mut self, len: usize) {
        self.rest = self.rest.get(len..).unwrap_or_default();
    }

    /// Skips `byte` if it comes next, and says whether it did.
    fn eat(&mut self, byte: u8) -> bool {
        let next = self.peek() == Some(byte);
        if next {
            self.skip(1);
        }
        next
    }

    /// Skips the whitespace of JSON: space, tab, line feed and carriage return.
    fn space(&mut self) {
        self.rest = self.rest.trim_start_matches([' ', '\t', '\n', '\r']);
    }

    /// Skips the digits that come next, and says whether there was one.
    fn digits(&mut self) -> bool {
        let before = self.rest.len();
        self.rest = self.rest.trim_start_matches(|c: char| c.is_ascii_digit());
        self.rest.len() < before
    }

    /// A value, `depth` arrays and objects deep.
    fn value(&mut self, depth: usize) -> Result<Value, String> {
        self.space();
        match self.peek() {
            Some(b'{') => self.object(depth),
            Some(b'[') => self.array(depth),
            Some(b'"') => self.string().map(Value::String),
            Some(b't') => self.word("true", Value::Bool(true)),
            Some(b'f') => self.word("false", Value::Bool(false)),
            Some(b'n') => self.word("null", Value::Null),
            _ => self.number().map(Value::Number),
        }
    }

    /// `value`, written `word`.
    fn word(&mut self, word: &str, value: Value) -> Result<Value, String> {
        let rest = self
            .rest
            .strip_prefix(word)
            .ok_or_else(|| fail("not a value"))?;
        self.rest = rest;
        Ok(value)
    }

    /// The items of an array or the members of an object, each one read by `item`: from the
    /// opening bracket, `depth` arrays and objects deep, to `close`.
    fn items(
        &mut self,
        depth: usize,
        close: u8,
        mut item: impl FnMut(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        if depth == MAX_DEPTH {
            return Err(fail("more than 64 nested arrays and objects"));
        }
        self.skip(1);
        self.space();
        if self.eat(close) {
            return Ok(());
        }
        loop {
            item(self)?;
            self.space();
            if self.eat(close) {
                return Ok(());
            }
            if !self.eat(b',') {
                return Err(fail("no comma between two items"));
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<Value, String> {
        let mut items = Vec::new();
        self.items(depth, b']', |parser| {
            items.push(parser.value(depth + 1)?);
            Ok(())
        })?;
        Ok(Value::Array(items))
    }

    fn object(&mut self, depth: usize) -> Result<Value, String> {
        let mut members = BTreeMap::new();
        self.items(depth, b'}', |parser| {
            parser.space();
            if parser.peek() != Some(b'"') {
                return Err(fail("a key that is not a string"));
            }
            let key = parser.string()?;
            parser.space();
            if !parser.eat(b':') {
                return Err(fail("no colon after a key"));
            }
            let value = parser.value(depth + 1)?;
            match members.entry(key) {
                Entry::Vacant(entry) => {
                    entry.insert(value);
                    Ok(())
                }
                Entry::Occupied(entry) => {
                    Err(format!("not JSON: \"{}\" twice", shown(entry.key())))
                }
            }
        })?;
        Ok(Value::Object(members))
    }

    /// A string, from its opening quote.
    fn string(&mut self) -> Result<String, String> {
        self.skip(1);
        let mut string = String::new();
        loop {
            let plain = self
                .rest
                .find(|c: char| c == '"' || c == '\\' || c < ' ')
                .unwrap_or(self.rest.len());
            string.push_str(self.rest.get(..plain).unwrap_or_default());
            self.skip(plain);
            if self.eat(b'"') {
                return Ok(string);
            }
            if !self.eat(b'\\') {
                return Err(fail("a control character or no end in a string"));
            }
            string.push(self.escape()?);
        }
    }

    /// The character of an escape, after its backslash.
    fn escape(&mut self) -> Result<char, String> {
        let escaped = self.peek();
        self.skip(1);
        Ok(match escaped {
            Some(b'"') => '"',
            Some(b'\\') => '\\',
            Some(b'/') => '/',
            Some(b'b') => '\u{8}',
            Some(b'f') => '\u{c}',
            Some(b'n') => '\n',
            Some(b'r') => '\r',
            Some(b't') => '\t',
            Some(b'u') => return self.unicode(),
            _ => return Err(fail("an unknown escape")),
        })
    }

    /// The character of a `\u` escape, after its `u`. A character beyond U+FFFF takes two, a
    /// high then a low surrogate. A low one alone is no `char`, and a high one must be followed by
    /// a low one: either one alone is refused.
    fn unicode(&mut self) -> Result<char, String> {
        let lone = || fail("a lone half of a surrogate pair");
        let mut code = self.hex()?;
        if (0xD800..=0xDBFF).contains(&code) {
            self.rest = self.rest.strip_prefix("\\u").ok_or_else(lone)?;
            let low = self.hex()?;
            if !(0xDC00..=0xDFFF).contains(&low) {
                return Err(lone());
            }
            code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
        }
        char::from_u32(code).ok_or_else(lone)
    }

    /// The four hexadecimal digits of a `\u` escape.
    fn hex(&mut self) -> Result<u32, String> {
        let unit = self
            .rest
            .get(..4)
            .and_then(|digits| {
                digits
                    .chars()
                    .try_fold(0, |unit, c| Some(unit * 16 + c.to_digit(16)?))
            })
            .ok_or_else(|| fail("a \\u escape without four hexadecimal digits"))?;
        self.skip(4);
        Ok(unit)
    }

    /// A number: `-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?`, rounded to the nearest double.
    fn number(&mut self) -> Result<Number, String> {
        let start = self.rest;
        let negative = self.eat(b'-');
        let whole = match self.peek() {
            Some(b'0') => self.eat(b'0'),
            Some(b'1'..=b'9') => self.digits(),
            _ => false,
        };
        if !whole {
            return Err(fail("not a value"));
        }
        let fraction = self.eat(b'.');
        if fraction && !self.digits() {
            return Err(fail("a decimal point without digits"));
        }
        let exponent = self.eat(b'e') || self.eat(b'E');
        if exponent {
            let _sign = self.eat(b'+') || self.eat(b'-');
            if !self.digits() {
                return Err(fail("an exponent without digits"));
            }
        }
        let text = start
            .get(..start.len() - self.rest.len())
            .unwrap_or_default();
        let value: f64 = text.parse().map_err(|_| fail("not a number"))?;
        if !value.is_finite() {
            return Err(format!("not JSON: {} is beyond the doubles", shown(text)));
        }
        let integer = !(fraction || exponent || (negative && value == 0.0));
        Ok(Number { value, integer })
    }
}
