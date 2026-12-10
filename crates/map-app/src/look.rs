//! The look of the living water as numbers a person or an agent can change without a build: `water.look`,
//! plain `key = value` lines beside the shader. These are the choices of the eye (how bright a mark is, how
//! wide the shallows, what colour the foam), not physics: the physics is in Rust with its tests (`waves.rs`).
//!
//! **There is one source: the file.** The compiled-in defaults are the file itself (`include_str!`), its
//! keys, the number of values each has and the range written in the comment above each (`# range: a to b`) are
//! the schema, and a text that is read later (the bench reads the file from the source folder when it is
//! saved, a tool sets one key) is checked against the compiled-in schema, so an edit cannot widen a range or
//! add a key. A text that is refused changes nothing: the last good look stays, and the reason names the line.
//!
//! The look reaches the shader as a uniform (`WaterWorld.look` in `water.wgsl`), one `vec4` for each key, and
//! the shader reads each through a function made from the key's name (`look_shallow_amount()`,
//! `look_shallow_colour()`), written in front of the shader (`water_shader::constants`) from this schema. A
//! changed look is a few hundred bytes written over the old one: no pipeline and no shader changes with it.

use std::fmt::Write;
use std::sync::{Arc, OnceLock};

use serde_json::{json, Map, Value};

/// The file as the program was built with it.
pub const FILE_NAME: &str = "water.look";
pub const COMPILED_IN: &str = include_str!("water.look");

/// Keys whose values must keep an order, because a shader's `smoothstep` between them is undefined the other
/// way round: the first is less than the second.
const ORDERED: [(&str, &str); 2] = [
    ("foam_full_by", "foam_gone_by"),
    ("river_from", "river_full"),
];

/// One key of the file: what it is called, how many numbers it has (1, or 3 for a colour) and the range each
/// number may be in.
#[derive(Debug, Clone, PartialEq)]
pub struct Key {
    pub name: String,
    pub width: usize,
    pub min: f32,
    pub max: f32,
}

/// The keys of the file as the program was built with it, in the order of the file.
pub fn schema() -> &'static [Key] {
    static SCHEMA: OnceLock<Vec<Key>> = OnceLock::new();
    SCHEMA.get_or_init(|| {
        read_schema(COMPILED_IN).expect("the compiled-in water.look has a sound schema")
    })
}

/// The keys of a text with their ranges, which come from the comment above each: `# range: 0 to 1`.
fn read_schema(text: &str) -> Result<Vec<Key>, String> {
    let mut keys: Vec<Key> = Vec::new();
    let mut range: Option<(f32, f32)> = None;
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        let number = index + 1;
        if let Some(rest) = line.strip_prefix('#') {
            if let Some(found) = rest.trim().strip_prefix("range:") {
                let (min, max) = found
                    .split_once(" to ")
                    .and_then(|(min, max)| {
                        Some((
                            min.trim().parse::<f32>().ok()?,
                            max.trim().parse::<f32>().ok()?,
                        ))
                    })
                    .filter(|(min, max)| min < max)
                    .ok_or_else(|| {
                        format!(
                            "{FILE_NAME} line {number}: a range is `# range: <least> to <most>`"
                        )
                    })?;
                range = Some((min, max));
            }
            continue;
        }
        if line.is_empty() {
            continue;
        }
        let (name, values) = split(line, number)?;
        let (min, max) = range.take().ok_or_else(|| {
            format!("{FILE_NAME} line {number}: `{name}` has no `# range:` comment above it")
        })?;
        if keys.iter().any(|key| key.name == name) {
            return Err(format!("{FILE_NAME} line {number}: `{name}` twice"));
        }
        keys.push(Key {
            name: name.to_owned(),
            width: values.len(),
            min,
            max,
        });
    }
    Ok(keys)
}

/// `key = a b c` as the key and its words, or why not.
fn split(line: &str, number: usize) -> Result<(&str, Vec<&str>), String> {
    let (name, values) = line.split_once('=').ok_or_else(|| {
        format!("{FILE_NAME} line {number}: a line is `key = value` (or a comment starting with #)")
    })?;
    let name = name.trim();
    let values: Vec<&str> = values.split_whitespace().collect();
    if name.is_empty()
        || !name
            .chars()
            .all(|letter| letter.is_ascii_lowercase() || letter == '_')
    {
        return Err(format!(
            "{FILE_NAME} line {number}: `{name}` is not a key (lower case letters and _)"
        ));
    }
    Ok((name, values))
}

/// The values of every key, in the schema's order; a scalar's value is in `[0]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    values: Vec<[f32; 3]>,
}

impl Look {
    /// The compiled-in look: the file as the program was built with it.
    pub fn defaults() -> Arc<Look> {
        static DEFAULTS: OnceLock<Arc<Look>> = OnceLock::new();
        DEFAULTS
            .get_or_init(|| {
                Arc::new(
                    Look::parse(COMPILED_IN)
                        .expect("the compiled-in water.look is within its own ranges"),
                )
            })
            .clone()
    }

    /// A text of the file, checked against the schema: every key once, the right number of values, each in its
    /// range, and the keys that must keep an order keeping it. The error names the line.
    pub fn parse(text: &str) -> Result<Look, String> {
        let keys = schema();
        let mut values: Vec<Option<[f32; 3]>> = vec![None; keys.len()];
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let number = index + 1;
            let (name, words) = split(line, number)?;
            let at = keys.iter().position(|key| key.name == name).ok_or_else(|| {
                format!("{FILE_NAME} line {number}: `{name}` is not a key of the look (the keys are in the compiled-in file)")
            })?;
            if values[at].is_some() {
                return Err(format!("{FILE_NAME} line {number}: `{name}` twice"));
            }
            let value = checked(&keys[at], &words)
                .map_err(|why| format!("{FILE_NAME} line {number}: {why}"))?;
            values[at] = Some(value);
        }
        let values = keys
            .iter()
            .zip(values)
            .map(|(key, value)| {
                value.ok_or_else(|| format!("{FILE_NAME} has no line for `{}`", key.name))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let look = Look { values };
        look.check_orders()?;
        Ok(look)
    }

    fn check_orders(&self) -> Result<(), String> {
        for (first, second) in ORDERED {
            let (a, b) = (self.scalar(first), self.scalar(second));
            if a >= b {
                return Err(format!(
                    "`{first}` ({a}) has to be less than `{second}` ({b})"
                ));
            }
        }
        Ok(())
    }

    fn position(name: &str) -> Option<usize> {
        schema().iter().position(|key| key.name == name)
    }

    /// The first (or only) number of a key. Panics for a key that is not in the schema: callers are the
    /// program's own names, and the tests read each.
    pub fn scalar(&self, name: &str) -> f32 {
        self.values
            [Look::position(name).unwrap_or_else(|| panic!("`{name}` is not a key of the look"))][0]
    }

    /// Sets keys from a JSON object (`{"shallow_amount": 0.3, "mark_colour": [0.9, 0.9, 0.9]}`), each checked as a
    /// line of the file is, and returns the new look: nothing changes if any is refused.
    pub fn with_changes(&self, changes: &Map<String, Value>) -> Result<Look, String> {
        let mut look = self.clone();
        for (name, value) in changes {
            let at = Look::position(name).ok_or_else(|| {
                let names: Vec<&str> = schema().iter().map(|key| key.name.as_str()).collect();
                format!(
                    "`{name}` is not a key of the look; the keys are {}",
                    names.join(", ")
                )
            })?;
            let words: Vec<String> = match value {
                Value::Number(number) => vec![number.to_string()],
                Value::Array(items) => items.iter().map(Value::to_string).collect(),
                other => {
                    return Err(format!(
                        "`{name}` is a number, or three for a colour, not {other}"
                    ))
                }
            };
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            look.values[at] =
                checked(&schema()[at], &words).map_err(|why| format!("`{name}`: {why}"))?;
        }
        look.check_orders()?;
        Ok(look)
    }

    /// Every key with its value, as the `world` tool says them: a number, or `[r, g, b]` for a colour.
    pub fn to_json(&self) -> Value {
        let mut object = Map::new();
        for (key, value) in schema().iter().zip(&self.values) {
            object.insert(
                key.name.clone(),
                if key.width == 1 {
                    number(value[0])
                } else {
                    Value::Array(value.iter().map(|part| number(*part)).collect())
                },
            );
        }
        Value::Object(object)
    }

    /// The uniform: one `vec4` for each key, in the schema's order.
    pub fn words(&self) -> Vec<[f32; 4]> {
        self.values
            .iter()
            .map(|value| [value[0], value[1], value[2], 0.0])
            .collect()
    }
}

/// A value as the shortest decimal it reads as (0.55, not 0.550000011920929).
fn number(value: f32) -> Value {
    json!(value
        .to_string()
        .parse::<f64>()
        .expect("a float prints as a number"))
}

/// A key's words as numbers in its range, or why not.
fn checked(key: &Key, words: &[&str]) -> Result<[f32; 3], String> {
    if words.len() != key.width {
        return Err(format!(
            "`{}` has {} number{}, not {}",
            key.name,
            key.width,
            if key.width == 1 { "" } else { "s" },
            words.len()
        ));
    }
    let mut value = [0.0; 3];
    for (slot, word) in value.iter_mut().zip(words) {
        let number: f32 = word
            .parse()
            .ok()
            .filter(|number: &f32| number.is_finite())
            .ok_or_else(|| format!("`{}` is `{word}`, which is not a number", key.name))?;
        if !(key.min..=key.max).contains(&number) {
            return Err(format!(
                "`{}` is {number}, out of its range {} to {}",
                key.name, key.min, key.max
            ));
        }
        *slot = number;
    }
    Ok(value)
}

/// The WGSL that reads the look: how many `vec4`s it has, and a function for each key that returns its value.
pub fn wgsl() -> String {
    let keys = schema();
    let mut text = String::new();
    let _ = writeln!(text, "const LOOK_VECS: i32 = {};", keys.len());
    for (index, key) in keys.iter().enumerate() {
        if key.width == 1 {
            let _ = writeln!(
                text,
                "fn look_{}() -> f32 {{ return world.look[{index}].x; }}",
                key.name
            );
        } else {
            let _ = writeln!(
                text,
                "fn look_{}() -> vec3<f32> {{ return world.look[{index}].xyz; }}",
                key.name
            );
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The compiled-in file with `old` replaced by `new`, which must be in it.
    fn with(old: &str, new: &str) -> String {
        assert!(COMPILED_IN.contains(old), "{old}");
        COMPILED_IN.replacen(old, new, 1)
    }

    #[test]
    fn the_file_parses_and_is_what_the_app_uses() {
        let parsed = Look::parse(COMPILED_IN).unwrap();
        assert_eq!(&parsed, &*Look::defaults(), "the defaults are the file");
        // the numbers are the ones the shader had before they moved here
        assert_eq!(parsed.scalar("shallow_amount"), 0.55);
        assert_eq!(parsed.scalar("river_full"), 0.4);
        assert_eq!(parsed.scalar("foam_strength"), 0.92);
        assert_eq!(
            parsed.to_json()["shallow_colour"],
            json!([0.70, 0.80, 0.74])
        );
    }

    #[test]
    fn every_key_has_a_comment_and_a_range_and_sits_in_its_range() {
        let keys = schema();
        assert!(keys.len() >= 35, "{}", keys.len());
        let look = Look::defaults();
        for (key, value) in keys.iter().zip(&look.values) {
            assert!(key.min < key.max, "{}", key.name);
            for number in &value[..key.width] {
                assert!(
                    (key.min..=key.max).contains(number),
                    "{}: {number}",
                    key.name
                );
            }
        }
        // a comment line of words sits above each range line
        let lines: Vec<&str> = COMPILED_IN.lines().collect();
        for (at, line) in lines.iter().enumerate() {
            if line.starts_with("# range:") {
                assert!(
                    lines[at - 1].starts_with("# ") && !lines[at - 1].starts_with("# range:"),
                    "line {} has no comment of words above its range",
                    at + 1
                );
            }
        }
    }

    #[test]
    fn a_value_out_of_range_an_unknown_key_a_twice_and_a_missing_key_are_refused_with_the_line() {
        let line_of = |text: &str, key: &str| {
            text.lines().position(|line| line.starts_with(key)).unwrap() + 1
        };
        let high = with("shallow_amount = 0.55", "shallow_amount = 3");
        let error = Look::parse(&high).unwrap_err();
        assert!(
            error.contains(&format!("line {}", line_of(&high, "shallow_amount")))
                && error.contains("out of its range 0 to 1"),
            "{error}"
        );
        let unknown = format!("{COMPILED_IN}\nsparkle = 1\n");
        let error = Look::parse(&unknown).unwrap_err();
        assert!(error.contains("`sparkle` is not a key"), "{error}");
        assert!(error.contains(&format!(
            "line {}",
            unknown
                .lines()
                .position(|line| line == "sparkle = 1")
                .unwrap()
                + 1
        )));
        assert!(
            Look::parse(&format!("{COMPILED_IN}\nmark_strength = 0.2\n"))
                .unwrap_err()
                .contains("twice")
        );
        let missing = with("deep_from = 0.6\n", "");
        assert!(Look::parse(&missing)
            .unwrap_err()
            .contains("no line for `deep_from`"));
        assert!(
            Look::parse(&with("shallow_amount = 0.55", "shallow_amount = lots"))
                .unwrap_err()
                .contains("not a number")
        );
        assert!(
            Look::parse(&with("shallow_amount = 0.55", "shallow_amount = 0.5 0.5"))
                .unwrap_err()
                .contains("1 number, not 2")
        );
        assert!(
            Look::parse(&with("foam_colour = 0.97 0.98 0.96", "foam_colour = 0.97"))
                .unwrap_err()
                .contains("3 numbers, not 1")
        );
        assert!(Look::parse(&with("swash_mix = 0.5", "swash_mix 0.5"))
            .unwrap_err()
            .contains("`key = value`"));
        assert!(Look::parse(&with(
            "foam_colour = 0.97 0.98 0.96",
            "foam_colour = 0.97 1.5 0.96"
        ))
        .unwrap_err()
        .contains("out of its range"));
    }

    #[test]
    fn a_range_cannot_be_widened_from_outside_and_keys_that_keep_an_order_keep_it() {
        // the comment of a text that is read later does not change the range: the compiled-in one rules
        let widened = with(
            "# range: 0 to 1\nshallow_amount",
            "# range: 0 to 9\nshallow_amount",
        )
        .replace("shallow_amount = 0.55", "shallow_amount = 5");
        assert!(Look::parse(&widened)
            .unwrap_err()
            .contains("out of its range 0 to 1"));
        let crossed = with("foam_gone_by = 0.24", "foam_gone_by = 0.1").replacen(
            "foam_full_by = 0.07",
            "foam_full_by = 0.3",
            1,
        );
        assert!(Look::parse(&crossed)
            .unwrap_err()
            .contains("`foam_full_by` (0.3) has to be less than `foam_gone_by` (0.1)"));
    }

    #[test]
    fn comments_and_blank_lines_and_the_order_of_keys_do_not_matter() {
        let mut lines: Vec<&str> = COMPILED_IN
            .lines()
            .filter(|line| line.contains(" = "))
            .collect();
        lines.reverse();
        let reversed = format!("# only the lines\n\n{}\n", lines.join("\n\n"));
        assert_eq!(Look::parse(&reversed).unwrap(), *Look::defaults());
    }

    #[test]
    fn a_change_by_name_is_checked_like_a_line_and_is_all_or_nothing() {
        let look = Look::defaults();
        let changes = |value: Value| value.as_object().unwrap().clone();
        let changed = look
            .with_changes(&changes(
                json!({"shallow_amount": 0.2, "foam_colour": [1.0, 1.0, 1.0]}),
            ))
            .unwrap();
        assert_eq!(changed.scalar("shallow_amount"), 0.2);
        assert_eq!(changed.to_json()["foam_colour"], json!([1.0, 1.0, 1.0]));
        assert_eq!(
            look.scalar("shallow_amount"),
            0.55,
            "the look it was made from is as it was"
        );
        assert!(look
            .with_changes(&changes(json!({"shallow_amount": 0.2, "sparkle": 1})))
            .unwrap_err()
            .contains("not a key"));
        assert!(look
            .with_changes(&changes(json!({"shallow_amount": 7})))
            .unwrap_err()
            .contains("out of its range"));
        assert!(look
            .with_changes(&changes(json!({"shallow_amount": "lots"})))
            .unwrap_err()
            .contains("is a number"));
        assert!(look
            .with_changes(&changes(json!({"foam_colour": 0.5})))
            .unwrap_err()
            .contains("3 numbers, not 1"));
    }

    #[test]
    fn the_uniform_has_a_vec4_for_each_key_and_the_shader_reads_each() {
        let look = Look::defaults();
        let words = look.words();
        assert_eq!(words.len(), schema().len());
        let at = Look::position("shallow_colour").unwrap();
        assert_eq!(words[at], [0.70, 0.80, 0.74, 0.0]);
        let text = wgsl();
        for (index, key) in schema().iter().enumerate() {
            assert!(
                text.contains(&format!("fn look_{}()", key.name)),
                "{}",
                key.name
            );
            assert!(text.contains(&format!("world.look[{index}]")));
        }
    }
}
