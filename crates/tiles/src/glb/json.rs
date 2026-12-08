//! A small JSON writer: just what a glTF document needs.
//!
//! Strings are escaped, numbers are never NaN or infinite (JSON has no such
//! number), and a number that is an `f32` in the data is written as the
//! shortest text that reads back as that `f32`. Output is compact and in the
//! order it was built, so the same value is always the same bytes.

/// A JSON value.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Value {
    Bool(bool),
    Integer(i64),
    /// A number held as an `f32` in the data.
    Single(f32),
    Double(f64),
    Text(String),
    Array(Vec<Value>),
    /// Members in the order given.
    Object(Vec<(String, Value)>),
}

impl Value {
    pub(super) fn text(text: impl Into<String>) -> Value {
        Value::Text(text.into())
    }

    pub(super) fn integer(number: usize) -> Value {
        Value::Integer(number as i64)
    }

    pub(super) fn object<const COUNT: usize>(members: [(&str, Value); COUNT]) -> Value {
        Value::object_from(members.into())
    }

    /// An object whose members are only known at run time.
    pub(super) fn object_from(members: Vec<(&str, Value)>) -> Value {
        Value::Object(
            members
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value))
                .collect(),
        )
    }

    pub(super) fn singles(numbers: &[f32]) -> Value {
        Value::Array(
            numbers
                .iter()
                .map(|number| Value::Single(*number))
                .collect(),
        )
    }

    /// The compact text of the value.
    pub(super) fn write(&self) -> String {
        let mut text = String::new();
        self.write_into(&mut text);
        text
    }

    fn write_into(&self, text: &mut String) {
        match self {
            Value::Bool(value) => text.push_str(if *value { "true" } else { "false" }),
            Value::Integer(number) => text.push_str(&number.to_string()),
            // `Display` for a float is the shortest text that reads back as the
            // same float, and never uses an exponent.
            Value::Single(number) => {
                debug_assert!(number.is_finite(), "JSON has no {number}");
                text.push_str(&(if number.is_finite() { *number } else { 0.0 }).to_string());
            }
            Value::Double(number) => {
                debug_assert!(number.is_finite(), "JSON has no {number}");
                text.push_str(&(if number.is_finite() { *number } else { 0.0 }).to_string());
            }
            Value::Text(string) => write_string(string, text),
            Value::Array(items) => {
                text.push('[');
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        text.push(',');
                    }
                    item.write_into(text);
                }
                text.push(']');
            }
            Value::Object(members) => {
                text.push('{');
                for (index, (name, value)) in members.iter().enumerate() {
                    if index > 0 {
                        text.push(',');
                    }
                    write_string(name, text);
                    text.push(':');
                    value.write_into(text);
                }
                text.push('}');
            }
        }
    }
}

fn write_string(string: &str, text: &mut String) {
    text.push('"');
    for character in string.chars() {
        match character {
            '"' => text.push_str("\\\""),
            '\\' => text.push_str("\\\\"),
            '\n' => text.push_str("\\n"),
            '\r' => text.push_str("\\r"),
            '\t' => text.push_str("\\t"),
            '\u{8}' => text.push_str("\\b"),
            '\u{c}' => text.push_str("\\f"),
            control if (control as u32) < 0x20 => {
                text.push_str(&format!("\\u{:04x}", control as u32));
            }
            other => text.push(other),
        }
    }
    text.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_are_escaped_and_everything_else_is_compact() {
        let value = Value::object([
            ("name", Value::text("a \"b\" \\ c\n\t\u{1}é")),
            (
                "list",
                Value::Array(vec![Value::Integer(-3), Value::Bool(true)]),
            ),
        ]);
        assert_eq!(
            value.write(),
            "{\"name\":\"a \\\"b\\\" \\\\ c\\n\\t\\u0001é\",\"list\":[-3,true]}"
        );
        assert_eq!(Value::Array(Vec::new()).write(), "[]");
    }

    #[test]
    fn a_single_is_the_shortest_text_that_reads_back_as_it() {
        for number in [
            0.1f32,
            29.44,
            -0.02,
            1.0e-7,
            123456.79,
            3.0e10,
            f32::MIN_POSITIVE,
        ] {
            let text = Value::Single(number).write();
            assert_eq!(text.parse::<f32>().unwrap(), number, "{text}");
            assert!(!text.contains('e') && !text.contains('E'), "{text}");
        }
        assert_eq!(Value::Single(0.1).write(), "0.1");
        assert_eq!(Value::Single(2.0).write(), "2");
        assert_eq!(Value::Double(29.44).write(), "29.44");
    }
}
