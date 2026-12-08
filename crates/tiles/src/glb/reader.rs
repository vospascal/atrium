//! A reader for the glb files this crate writes, for the tests: the header,
//! the chunks and a JSON parser that is good enough for our own output (no
//! surrogate pairs, no exponents it does not write). It checks nothing that
//! the tests do not ask; it panics on what it cannot read.

/// A parsed JSON value. A number keeps its text, so that an `f32` can be read
/// back as the `f32` it was written from.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Json {
    Null,
    Bool(bool),
    Number(String),
    Text(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub(super) fn get(&self, name: &str) -> &Json {
        self.find(name)
            .unwrap_or_else(|| panic!("no member {name} in {self:?}"))
    }

    pub(super) fn find(&self, name: &str) -> Option<&Json> {
        match self {
            Json::Object(members) => members
                .iter()
                .find(|(each, _)| each == name)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    pub(super) fn at(&self, index: usize) -> &Json {
        match self {
            Json::Array(items) => &items[index],
            _ => panic!("not an array: {self:?}"),
        }
    }

    pub(super) fn items(&self) -> &[Json] {
        match self {
            Json::Array(items) => items,
            _ => panic!("not an array: {self:?}"),
        }
    }

    pub(super) fn text(&self) -> &str {
        match self {
            Json::Text(text) => text,
            _ => panic!("not a string: {self:?}"),
        }
    }

    pub(super) fn number(&self) -> f64 {
        match self {
            Json::Number(text) => text.parse().unwrap(),
            _ => panic!("not a number: {self:?}"),
        }
    }

    pub(super) fn single(&self) -> f32 {
        match self {
            Json::Number(text) => text.parse().unwrap(),
            _ => panic!("not a number: {self:?}"),
        }
    }

    pub(super) fn index(&self) -> usize {
        let number = self.number();
        assert!(number >= 0.0 && number.fract() == 0.0, "{number}");
        number as usize
    }
}

struct Parser<'a> {
    text: &'a [u8],
    at: usize,
}

impl Parser<'_> {
    fn skip_space(&mut self) {
        while self.at < self.text.len() && self.text[self.at].is_ascii_whitespace() {
            self.at += 1;
        }
    }

    fn expect(&mut self, byte: u8) {
        self.skip_space();
        assert_eq!(self.text[self.at], byte, "at byte {}", self.at);
        self.at += 1;
    }

    fn value(&mut self) -> Json {
        self.skip_space();
        match self.text[self.at] {
            b'{' => {
                self.at += 1;
                let mut members = Vec::new();
                self.skip_space();
                if self.text[self.at] == b'}' {
                    self.at += 1;
                    return Json::Object(members);
                }
                loop {
                    self.skip_space();
                    let name = self.string();
                    self.expect(b':');
                    members.push((name, self.value()));
                    self.skip_space();
                    match self.text[self.at] {
                        b',' => self.at += 1,
                        b'}' => {
                            self.at += 1;
                            return Json::Object(members);
                        }
                        other => panic!("`{}` in an object at {}", other as char, self.at),
                    }
                }
            }
            b'[' => {
                self.at += 1;
                let mut items = Vec::new();
                self.skip_space();
                if self.text[self.at] == b']' {
                    self.at += 1;
                    return Json::Array(items);
                }
                loop {
                    items.push(self.value());
                    self.skip_space();
                    match self.text[self.at] {
                        b',' => self.at += 1,
                        b']' => {
                            self.at += 1;
                            return Json::Array(items);
                        }
                        other => panic!("`{}` in an array at {}", other as char, self.at),
                    }
                }
            }
            b'"' => Json::Text(self.string()),
            b't' => self.word("true", Json::Bool(true)),
            b'f' => self.word("false", Json::Bool(false)),
            b'n' => self.word("null", Json::Null),
            _ => self.number(),
        }
    }

    fn word(&mut self, word: &str, value: Json) -> Json {
        assert!(
            self.text[self.at..].starts_with(word.as_bytes()),
            "at byte {}",
            self.at
        );
        self.at += word.len();
        value
    }

    fn number(&mut self) -> Json {
        let start = self.at;
        while self.at < self.text.len()
            && (self.text[self.at].is_ascii_digit() || b"+-.eE".contains(&self.text[self.at]))
        {
            self.at += 1;
        }
        let text = std::str::from_utf8(&self.text[start..self.at]).unwrap();
        // The grammar of JSON: an integer part with no leading zero, then a fraction and exponent.
        let digits = text.trim_start_matches('-');
        assert!(
            !digits.is_empty() && digits.as_bytes()[0].is_ascii_digit(),
            "`{text}` at {start}"
        );
        assert!(
            digits == "0" || !digits.starts_with('0') || digits.starts_with("0."),
            "`{text}`"
        );
        let parsed: f64 = text
            .parse()
            .unwrap_or_else(|_| panic!("`{text}` at {start}"));
        assert!(parsed.is_finite());
        Json::Number(text.to_owned())
    }

    fn string(&mut self) -> String {
        assert_eq!(self.text[self.at], b'"', "at byte {}", self.at);
        self.at += 1;
        let mut bytes = Vec::new();
        loop {
            let byte = self.text[self.at];
            self.at += 1;
            match byte {
                b'"' => return String::from_utf8(bytes).unwrap(),
                b'\\' => {
                    let escaped = self.text[self.at];
                    self.at += 1;
                    match escaped {
                        b'"' | b'\\' | b'/' => bytes.push(escaped),
                        b'b' => bytes.push(8),
                        b'f' => bytes.push(12),
                        b'n' => bytes.push(b'\n'),
                        b'r' => bytes.push(b'\r'),
                        b't' => bytes.push(b'\t'),
                        b'u' => {
                            let digits =
                                std::str::from_utf8(&self.text[self.at..self.at + 4]).unwrap();
                            self.at += 4;
                            let character =
                                char::from_u32(u32::from_str_radix(digits, 16).unwrap()).unwrap();
                            bytes.extend_from_slice(character.to_string().as_bytes());
                        }
                        other => panic!("\\{} in a string", other as char),
                    }
                }
                control if control < 0x20 => panic!("an unescaped control character"),
                other => bytes.push(other),
            }
        }
    }
}

/// Parses `text` as one JSON value and nothing else.
pub(super) fn parse(text: &str) -> Json {
    let mut parser = Parser {
        text: text.as_bytes(),
        at: 0,
    };
    let value = parser.value();
    parser.skip_space();
    assert_eq!(parser.at, text.len(), "text after the value");
    value
}

/// A file read apart.
pub(super) struct Glb {
    pub(super) version: u32,
    /// The length the header says.
    pub(super) declared_length: u32,
    pub(super) json_text: String,
    /// The JSON chunk's length and the binary chunk's, with their padding.
    pub(super) json_chunk_length: usize,
    pub(super) binary_chunk_length: usize,
    pub(super) json: Json,
    pub(super) binary: Vec<u8>,
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

pub(super) fn read(bytes: &[u8]) -> Glb {
    assert_eq!(word(bytes, 0), 0x4654_6C67, "the magic `glTF`");
    let declared_length = word(bytes, 8);
    let json_chunk_length = word(bytes, 12) as usize;
    assert_eq!(word(bytes, 16), 0x4E4F_534A, "the first chunk is JSON");
    let json_text = String::from_utf8(bytes[20..20 + json_chunk_length].to_vec()).unwrap();
    let after = 20 + json_chunk_length;
    let (binary_chunk_length, binary) = if after < bytes.len() {
        let length = word(bytes, after) as usize;
        assert_eq!(
            word(bytes, after + 4),
            0x004E_4942,
            "the second chunk is BIN"
        );
        (length, bytes[after + 8..after + 8 + length].to_vec())
    } else {
        (0, Vec::new())
    };
    Glb {
        version: word(bytes, 4),
        declared_length,
        json: parse(&json_text),
        json_text,
        json_chunk_length,
        binary_chunk_length,
        binary,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parser_reads_what_the_writer_writes() {
        let json = parse(" {\"a\":[1,-2.5,true,null,\"x\\n\\u0041\"],\"b\":{}} ");
        assert_eq!(json.get("a").at(1).number(), -2.5);
        assert_eq!(json.get("a").at(4).text(), "x\nA");
        assert_eq!(json.get("a").at(2), &Json::Bool(true));
        assert_eq!(json.get("b"), &Json::Object(Vec::new()));
        assert!(json.find("c").is_none());
    }

    #[test]
    #[should_panic]
    fn the_parser_refuses_a_number_that_json_has_no_name_for() {
        parse("[NaN]");
    }
}
