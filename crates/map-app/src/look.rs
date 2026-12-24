//! The look as numbers a person or an agent can change without a build: `water.look` for the living water and
//! `frame.look` for the passes over the frame (depth of field, ambient occlusion), plain `key = value` lines
//! beside the shader; one parser and one set of rules for both (`Sheet`). These are the choices of the eye (how bright a mark is, how
//! wide the shallows, what colour the foam), not physics: the physics is in Rust with its tests (`waves.rs`).
//!
//! **There is one source: the file.** The compiled-in defaults are the file itself (`include_str!`), its
//! keys, the number of values each has and the range written in the comment above each (`# range: a to b`) are
//! the schema, and a text that is read later (the bench reads the file from the source folder when it is
//! saved, a tool sets one key) is checked against the compiled-in schema, so an edit cannot widen a range or
//! add a key. A text that is refused changes nothing: the last good look stays, and the reason names the line.
//!
//! The look reaches the shader as a uniform (`WaterWorld.look` in `water.wgsl`, `Params.look` in `passes.wgsl`), one
//! `vec4` for each key, and the shader reads each through a function made from the key's name
//! (`look_shallow_amount()`, `frame_ao_radius()`), written in front of the shader from this schema. A
//! changed look is a few hundred bytes written over the old one: no pipeline and no shader changes with it.

use std::fmt::Write;
use std::sync::{Arc, OnceLock};

use serde_json::{json, Map, Value};

/// A file of looks: `water.look` for the living water, `frame.look` for the passes over the frame. Each has the
/// same parser and the same rules; what differs is the file, the keys that must keep an order and the uniform the
/// shader reads it from.
pub struct Sheet {
    pub file_name: &'static str,
    pub compiled_in: &'static str,
    /// Keys whose values must keep an order, because a shader's `smoothstep` between them is undefined the other
    /// way round: the first is less than the second.
    orders: &'static [(&'static str, &'static str)],
    /// How the shader reads a key: `<uniform>[index]`, in a function `<prefix><name>()`, with the number of
    /// `vec4`s in a constant of this name.
    uniform: &'static str,
    prefix: &'static str,
    count_constant: &'static str,
    schema: OnceLock<Vec<Key>>,
    defaults: OnceLock<Arc<Look>>,
}

/// The look of the living water.
pub static WATER: Sheet = Sheet::new(
    "water.look",
    include_str!("water.look"),
    &[
        ("foam_full_by", "foam_gone_by"),
        ("river_from", "river_full"),
        ("rock_shade_below", "rock_lit_from"),
    ],
    "world.look",
    "look_",
    "LOOK_VECS",
);

/// The look of the passes over the frame: depth of field and ambient occlusion.
pub static FRAME: Sheet = Sheet::new(
    "frame.look",
    include_str!("frame.look"),
    &[],
    "params.look",
    "frame_",
    "FRAME_LOOK_VECS",
);

/// One key of the file: what it is called, how many numbers it has (1, or 3 for a colour) and the range each
/// number may be in.
#[derive(Debug, Clone, PartialEq)]
pub struct Key {
    pub name: String,
    pub width: usize,
    pub min: f32,
    pub max: f32,
}

impl Sheet {
    const fn new(
        file_name: &'static str,
        compiled_in: &'static str,
        orders: &'static [(&'static str, &'static str)],
        uniform: &'static str,
        prefix: &'static str,
        count_constant: &'static str,
    ) -> Sheet {
        Sheet {
            file_name,
            compiled_in,
            orders,
            uniform,
            prefix,
            count_constant,
            schema: OnceLock::new(),
            defaults: OnceLock::new(),
        }
    }

    /// The keys of the file as the program was built with it, in the order of the file.
    pub fn schema(&'static self) -> &'static [Key] {
        self.schema.get_or_init(|| {
            self.read_schema(self.compiled_in).unwrap_or_else(|why| {
                panic!(
                    "the compiled-in {} has a sound schema: {why}",
                    self.file_name
                )
            })
        })
    }

    /// The compiled-in look: the file as the program was built with it.
    pub fn defaults(&'static self) -> Arc<Look> {
        self.defaults
            .get_or_init(|| {
                Arc::new(self.parse(self.compiled_in).unwrap_or_else(|why| {
                    panic!(
                        "the compiled-in {} is within its own ranges: {why}",
                        self.file_name
                    )
                }))
            })
            .clone()
    }

    /// The keys of a text with their ranges, which come from the comment above each: `# range: 0 to 1`.
    fn read_schema(&self, text: &str) -> Result<Vec<Key>, String> {
        let file_name = self.file_name;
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
                                "{file_name} line {number}: a range is `# range: <least> to <most>`"
                            )
                        })?;
                    range = Some((min, max));
                }
                continue;
            }
            if line.is_empty() {
                continue;
            }
            let (name, values) = split(file_name, line, number)?;
            let (min, max) = range.take().ok_or_else(|| {
                format!("{file_name} line {number}: `{name}` has no `# range:` comment above it")
            })?;
            if keys.iter().any(|key| key.name == name) {
                return Err(format!("{file_name} line {number}: `{name}` twice"));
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

    /// A text of the file, checked against the schema: every key once, the right number of values, each in its
    /// range, and the keys that must keep an order keeping it. The error names the line.
    pub fn parse(&'static self, text: &str) -> Result<Look, String> {
        let keys = self.schema();
        let file_name = self.file_name;
        let mut values: Vec<Option<[f32; 3]>> = vec![None; keys.len()];
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let number = index + 1;
            let (name, words) = split(file_name, line, number)?;
            let at = keys.iter().position(|key| key.name == name).ok_or_else(|| {
                format!("{file_name} line {number}: `{name}` is not a key of the look (the keys are in the compiled-in file)")
            })?;
            if values[at].is_some() {
                return Err(format!("{file_name} line {number}: `{name}` twice"));
            }
            let value = checked(&keys[at], &words)
                .map_err(|why| format!("{file_name} line {number}: {why}"))?;
            values[at] = Some(value);
        }
        let values = keys
            .iter()
            .zip(values)
            .map(|(key, value)| {
                value.ok_or_else(|| format!("{file_name} has no line for `{}`", key.name))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let look = Look {
            sheet: self,
            values,
        };
        look.check_orders()?;
        Ok(look)
    }

    /// The WGSL that reads the look: how many `vec4`s it has, and a function for each key that returns its value.
    pub fn wgsl(&'static self) -> String {
        let keys = self.schema();
        let mut text = String::new();
        let _ = writeln!(text, "const {}: i32 = {};", self.count_constant, keys.len());
        for (index, key) in keys.iter().enumerate() {
            let (kind, swizzle) = if key.width == 1 {
                ("f32", "x")
            } else {
                ("vec3<f32>", "xyz")
            };
            let _ = writeln!(
                text,
                "fn {}{}() -> {kind} {{ return {}[{index}].{swizzle}; }}",
                self.prefix, key.name, self.uniform
            );
        }
        text
    }

    /// The sheet that has a key of this name, if one does.
    fn of_key(name: &str) -> Option<&'static Sheet> {
        [&WATER, &FRAME]
            .into_iter()
            .find(|sheet| sheet.schema().iter().any(|key| key.name == name))
    }
}

/// `key = a b c` as the key and its words, or why not.
fn split<'a>(
    file_name: &str,
    line: &'a str,
    number: usize,
) -> Result<(&'a str, Vec<&'a str>), String> {
    let (name, values) = line.split_once('=').ok_or_else(|| {
        format!("{file_name} line {number}: a line is `key = value` (or a comment starting with #)")
    })?;
    let name = name.trim();
    let values: Vec<&str> = values.split_whitespace().collect();
    if name.is_empty()
        || !name
            .chars()
            .all(|letter| letter.is_ascii_lowercase() || letter == '_')
    {
        return Err(format!(
            "{file_name} line {number}: `{name}` is not a key (lower case letters and _)"
        ));
    }
    Ok((name, values))
}

/// The values of every key of one sheet, in the schema's order; a scalar's value is in `[0]`.
#[derive(Clone)]
pub struct Look {
    sheet: &'static Sheet,
    values: Vec<[f32; 3]>,
}

impl PartialEq for Look {
    fn eq(&self, other: &Look) -> bool {
        std::ptr::eq(self.sheet, other.sheet) && self.values == other.values
    }
}

impl std::fmt::Debug for Look {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Look")
            .field("sheet", &self.sheet.file_name)
            .field("values", &self.values)
            .finish()
    }
}

impl Look {
    fn check_orders(&self) -> Result<(), String> {
        for (first, second) in self.sheet.orders {
            let (a, b) = (self.scalar(first), self.scalar(second));
            if a >= b {
                return Err(format!(
                    "`{first}` ({a}) has to be less than `{second}` ({b})"
                ));
            }
        }
        Ok(())
    }

    fn position(&self, name: &str) -> Option<usize> {
        self.sheet.schema().iter().position(|key| key.name == name)
    }

    /// The first (or only) number of a key. Panics for a key that is not in the schema: callers are the
    /// program's own names, and the tests read each.
    pub fn scalar(&self, name: &str) -> f32 {
        self.values[self
            .position(name)
            .unwrap_or_else(|| panic!("`{name}` is not a key of the look"))][0]
    }

    /// The three numbers of a colour key. Panics for a key that is not in the schema, as `scalar` does.
    pub fn colour(&self, name: &str) -> [f32; 3] {
        let values = &self.values[self
            .position(name)
            .unwrap_or_else(|| panic!("`{name}` is not a key of the look"))];
        [values[0], values[1], values[2]]
    }

    /// Sets keys from a JSON object (`{"shallow_amount": 0.3, "mark_colour": [0.9, 0.9, 0.9]}`), each checked as a
    /// line of the file is, and returns the new look: nothing changes if any is refused.
    pub fn with_changes(&self, changes: &Map<String, Value>) -> Result<Look, String> {
        let mut look = self.clone();
        let schema = self.sheet.schema();
        for (name, value) in changes {
            let at = self.position(name).ok_or_else(|| {
                let names: Vec<&str> = schema.iter().map(|key| key.name.as_str()).collect();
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
                checked(&schema[at], &words).map_err(|why| format!("`{name}`: {why}"))?;
        }
        look.check_orders()?;
        Ok(look)
    }

    /// Every key with its value, as the `world` tool says them: a number, or `[r, g, b]` for a colour.
    pub fn to_json(&self) -> Value {
        let mut object = Map::new();
        for (key, value) in self.sheet.schema().iter().zip(&self.values) {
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

/// Keys of a look with their values, as a call gives them.
type Keys = Map<String, Value>;

/// A look's keys split by the file each belongs to, as `world {"look": {...}}` is given them: the water's, and the
/// frame's. A key in neither is refused, with the keys of both.
pub fn split_changes(changes: &Map<String, Value>) -> Result<(Keys, Keys), String> {
    let (mut water, mut frame) = (Map::new(), Map::new());
    for (name, value) in changes {
        match Sheet::of_key(name) {
            Some(sheet) if std::ptr::eq(sheet, &WATER) => water.insert(name.clone(), value.clone()),
            Some(_) => frame.insert(name.clone(), value.clone()),
            None => {
                let names: Vec<&str> = [&WATER, &FRAME]
                    .into_iter()
                    .flat_map(|sheet| sheet.schema().iter().map(|key| key.name.as_str()))
                    .collect();
                return Err(format!(
                    "`{name}` is not a key of the look; the keys are {}",
                    names.join(", ")
                ));
            }
        };
    }
    Ok((water, frame))
}

/// The two looks with `changes` applied, each key to the look of its file, or why not (nothing changes then).
pub fn with_split_changes(
    water: &Look,
    frame: &Look,
    changes: &Map<String, Value>,
) -> Result<(Look, Look), String> {
    let (for_water, for_frame) = split_changes(changes)?;
    Ok((
        water.with_changes(&for_water)?,
        frame.with_changes(&for_frame)?,
    ))
}

/// Every key of both looks with its value, as `world` answers them.
pub fn merged_json(water: &Look, frame: &Look) -> Value {
    let mut object = Map::new();
    for look in [water, frame] {
        if let Value::Object(keys) = look.to_json() {
            object.extend(keys);
        }
    }
    Value::Object(object)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The compiled-in file with `old` replaced by `new`, which must be in it.
    fn with(old: &str, new: &str) -> String {
        assert!(WATER.compiled_in.contains(old), "{old}");
        WATER.compiled_in.replacen(old, new, 1)
    }

    #[test]
    fn the_file_parses_and_is_what_the_app_uses() {
        let parsed = WATER.parse(WATER.compiled_in).unwrap();
        assert_eq!(&parsed, &*WATER.defaults(), "the defaults are the file");
        // the numbers are the ones the shader had before they moved here
        assert_eq!(parsed.scalar("shallow_amount"), 0.55);
        assert_eq!(parsed.scalar("river_full"), 0.4);
        assert_eq!(parsed.scalar("foam_strength"), 0.92);
        assert_eq!(
            parsed.to_json()["shallow_colour"],
            json!([0.61, 0.64, 0.56])
        );
    }

    #[test]
    fn every_key_has_a_comment_and_a_range_and_sits_in_its_range() {
        let keys = WATER.schema();
        assert!(keys.len() >= 35, "{}", keys.len());
        let look = WATER.defaults();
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
        let lines: Vec<&str> = WATER.compiled_in.lines().collect();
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
        let error = WATER.parse(&high).unwrap_err();
        assert!(
            error.contains(&format!("line {}", line_of(&high, "shallow_amount")))
                && error.contains("out of its range 0 to 1"),
            "{error}"
        );
        let unknown = format!("{}\nsparkle = 1\n", WATER.compiled_in);
        let error = WATER.parse(&unknown).unwrap_err();
        assert!(error.contains("`sparkle` is not a key"), "{error}");
        assert!(error.contains(&format!(
            "line {}",
            unknown
                .lines()
                .position(|line| line == "sparkle = 1")
                .unwrap()
                + 1
        )));
        assert!(WATER
            .parse(&format!("{}\nmark_strength = 0.2\n", WATER.compiled_in))
            .unwrap_err()
            .contains("twice"));
        let missing = with("deep_from = 0.6\n", "");
        assert!(WATER
            .parse(&missing)
            .unwrap_err()
            .contains("no line for `deep_from`"));
        assert!(WATER
            .parse(&with("shallow_amount = 0.55", "shallow_amount = lots"))
            .unwrap_err()
            .contains("not a number"));
        assert!(WATER
            .parse(&with("shallow_amount = 0.55", "shallow_amount = 0.5 0.5"))
            .unwrap_err()
            .contains("1 number, not 2"));
        assert!(WATER
            .parse(&with("foam_colour = 0.93 0.94 0.90", "foam_colour = 0.97"))
            .unwrap_err()
            .contains("3 numbers, not 1"));
        assert!(WATER
            .parse(&with("swash_mix = 0.5", "swash_mix 0.5"))
            .unwrap_err()
            .contains("`key = value`"));
        assert!(WATER
            .parse(&with(
                "foam_colour = 0.93 0.94 0.90",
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
        assert!(WATER
            .parse(&widened)
            .unwrap_err()
            .contains("out of its range 0 to 1"));
        let crossed = with("foam_gone_by = 0.28", "foam_gone_by = 0.1").replacen(
            "foam_full_by = 0.11",
            "foam_full_by = 0.3",
            1,
        );
        assert!(WATER
            .parse(&crossed)
            .unwrap_err()
            .contains("`foam_full_by` (0.3) has to be less than `foam_gone_by` (0.1)"));
    }

    #[test]
    fn comments_and_blank_lines_and_the_order_of_keys_do_not_matter() {
        let mut lines: Vec<&str> = WATER
            .compiled_in
            .lines()
            .filter(|line| line.contains(" = "))
            .collect();
        lines.reverse();
        let reversed = format!("# only the lines\n\n{}\n", lines.join("\n\n"));
        assert_eq!(WATER.parse(&reversed).unwrap(), *WATER.defaults());
    }

    #[test]
    fn a_change_by_name_is_checked_like_a_line_and_is_all_or_nothing() {
        let look = WATER.defaults();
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
        let look = WATER.defaults();
        let words = look.words();
        assert_eq!(words.len(), WATER.schema().len());
        let at = look.position("shallow_colour").unwrap();
        assert_eq!(words[at], [0.61, 0.64, 0.56, 0.0]);
        let text = WATER.wgsl();
        for (index, key) in WATER.schema().iter().enumerate() {
            assert!(
                text.contains(&format!("fn look_{}()", key.name)),
                "{}",
                key.name
            );
            assert!(text.contains(&format!("world.look[{index}]")));
        }
    }

    #[test]
    fn the_frame_look_is_a_file_of_its_own_with_the_same_rules() {
        let parsed = FRAME.parse(FRAME.compiled_in).unwrap();
        assert_eq!(&parsed, &*FRAME.defaults());
        assert_eq!(parsed.scalar("dof_mild_blur"), 3.5);
        // each line is read as in the water's: a number out of its range names the line, a key is not another file's
        let wide = FRAME.compiled_in.replace("ao_radius = 4", "ao_radius = 99");
        let why = FRAME.parse(&wide).unwrap_err();
        assert!(
            why.contains("frame.look") && why.contains("out of its range"),
            "{why}"
        );
        let unknown = format!("{}\nshallow_amount = 0.5\n", FRAME.compiled_in);
        assert!(
            FRAME.parse(&unknown).is_err(),
            "a water key is not a frame key"
        );
        let missing: String = FRAME
            .compiled_in
            .lines()
            .filter(|line| !line.starts_with("ao_gain"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(FRAME
            .parse(&missing)
            .unwrap_err()
            .contains("no line for `ao_gain`"));
        // its words are read in the shader as `frame_*`, the water's as `look_*`
        assert!(FRAME.wgsl().contains("fn frame_ao_radius()"));
        assert!(!WATER.wgsl().contains("frame_"));
    }

    #[test]
    fn a_change_goes_to_the_look_that_has_the_key_and_a_key_in_neither_is_refused() {
        let changes = |value: Value| value.as_object().unwrap().clone();
        let (water, frame) = with_split_changes(
            &WATER.defaults(),
            &FRAME.defaults(),
            &changes(json!({"shallow_amount": 0.2, "ao_strength": 0.3})),
        )
        .unwrap();
        assert_eq!(
            (water.scalar("shallow_amount"), frame.scalar("ao_strength")),
            (0.2, 0.3)
        );
        let why = with_split_changes(
            &WATER.defaults(),
            &FRAME.defaults(),
            &changes(json!({"sparkle": 1})),
        )
        .unwrap_err();
        assert!(
            why.contains("not a key")
                && why.contains("ao_strength")
                && why.contains("shallow_amount")
        );
        // a value out of the range of the frame's own key is refused as it is in the water's, and nothing changes
        assert!(with_split_changes(
            &WATER.defaults(),
            &FRAME.defaults(),
            &changes(json!({"shallow_amount": 0.2, "ao_strength": 7})),
        )
        .is_err());
        let merged = merged_json(&WATER.defaults(), &FRAME.defaults());
        assert!(merged["shallow_amount"].is_number() && merged["ao_strength"].is_number());
    }
}
