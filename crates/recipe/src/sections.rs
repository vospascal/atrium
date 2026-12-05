//! Sections: parts of a piece that take turns, each a few of the recipe's
//! chords and how they change there. One plays for a while, then the next
//! begins (docs/living-recipes-plan.md, "The plan: sections").
//!
//! This is the sections as a preset writes them and as they resolve; the
//! [`Planner`](crate::Planner) plays them.

use serde::Deserialize;

use crate::api::{
    brightness, chance_rows, cutoff, refuse_unknown, resolve_change, Change, ChangeDef, Unknown,
    Voice,
};
use crate::events::{level, PingsDef};
use crate::span::{Span, SpanDef};
use crate::RecipeError;

/// One section as written.
///
/// ```yaml
/// name: D
/// begins: Am7                     # its first chord
/// change: { Am7: { D: 1 }, D: { C: 0.6, Am7: 0.4 }, C: { D: 1 } }
/// lasts: 130..170 s
/// ends_after: C                   # it leaves only once C has had its turn
/// pings: [{ range: [C6, C7] }]    # kinds of ping that sound only here
/// voice: { brightness: 0.4, cutoff: 600 Hz, level: -2 }   # how it sounds here
/// ```
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct SectionDef {
    name: String,
    /// The chord the section begins with.
    #[serde(default)]
    begins: Option<String>,
    /// How its chords follow one another: a table of chances. Its chords are
    /// the ones it has a row for.
    #[serde(default)]
    change: Option<ChangeDef>,
    /// How long it plays before it may leave (s).
    #[serde(default)]
    lasts: Option<SpanDef>,
    /// The chord, or chords, after whose turn it may leave; any when left out.
    #[serde(default)]
    ends_after: Option<NamesDef>,
    /// Kinds of ping that sound only while this section plays, as the
    /// recipe's own `pings` are written.
    #[serde(default)]
    pub(crate) pings: Vec<PingsDef>,
    /// What of the recipe's voice changes while this section plays.
    #[serde(default)]
    voice: Option<SectionVoiceDef>,
    #[serde(flatten)]
    unknown: Unknown,
}

/// The settings of the recipe's voice a place may change, as written; each
/// left out is the recipe's own. Not the voice's whole: the number of voices,
/// the detune and the drift belong to the instrument, not to a place in the
/// piece.
#[derive(Deserialize, Clone, Debug, PartialEq)]
struct SectionVoiceDef {
    /// 0 a soft, nearly pure tone; 1 a bright one.
    #[serde(default)]
    brightness: Option<f64>,
    /// The low-pass's corner (Hz).
    #[serde(default)]
    cutoff: Option<SpanDef>,
    /// Added to every chord's level (dB) while the section plays.
    #[serde(default)]
    level: Option<f64>,
    #[serde(flatten)]
    unknown: Unknown,
}

/// How a section sounds: the recipe's voice with what the section's `voice:`
/// sets over it. A chord that sounds from this section keeps these for as
/// long as it rings, through the next section's join.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct SectionVoice {
    /// 0 to 1, as the voice's.
    pub brightness: f64,
    /// The low-pass's corner (Hz), if it has one.
    pub cutoff_hertz: Option<f64>,
    /// Added to the chords' own levels (dB); 0 when the section sets none.
    pub level_db: f64,
}

/// One name, or a list of them.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(untagged)]
enum NamesDef {
    One(String),
    Many(Vec<String>),
}

/// A section, checked: chords by index into the recipe's.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Section {
    /// The chord it begins with.
    pub(crate) begins: usize,
    /// For each of the recipe's chords, what may follow it here and the
    /// running share of the chance; empty for a chord that is not the
    /// section's.
    pub(crate) rows: Vec<Vec<(usize, f64)>>,
    pub(crate) lasts: Span,
    /// For each of the recipe's chords, whether the section may leave after
    /// its turn.
    pub(crate) ends_after: Vec<bool>,
    pub(crate) voice: SectionVoice,
}

/// The sections of a recipe and how they follow one another.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Sections {
    pub(crate) list: Vec<Section>,
    /// Over the sections, as the recipe's `change` is over its chords.
    pub(crate) change: Change,
    pub(crate) start: usize,
}

impl Sections {
    /// The chord the piece begins with: the first section's first chord.
    pub(crate) fn first_chord(&self) -> usize {
        self.list[self.start].begins
    }
}

/// The sections as the recipe writes them, checked against its `chord_names`;
/// `start` names the section it begins with (the first when left out), and
/// each section's `voice` is laid over the recipe's own, `base`.
pub(crate) fn resolve(
    defs: &[SectionDef],
    section_change: Option<&ChangeDef>,
    start: Option<&str>,
    chord_names: &[&str],
    base: &Voice,
) -> Result<Sections, RecipeError> {
    let mut names: Vec<&str> = Vec::with_capacity(defs.len());
    for (index, def) in defs.iter().enumerate() {
        let field = format!("sections[{index}].name");
        let name = def.name.trim();
        if name.is_empty() {
            return Err(RecipeError::new(field, "is empty"));
        }
        if names.contains(&name) {
            return Err(RecipeError::new(field, format!("`{name}` is named twice")));
        }
        names.push(name);
    }
    let list = defs
        .iter()
        .enumerate()
        .map(|(index, def)| resolve_section(def, index, chord_names, base))
        .collect::<Result<Vec<_>, _>>()?;
    let start = match start {
        None => 0,
        Some(name) => names
            .iter()
            .position(|known| *known == name.trim())
            .ok_or_else(|| {
                RecipeError::new("start", format!("`{name}` is not one of the sections"))
            })?,
    };
    let change = resolve_change(section_change, "section_change", &names, "sections")?;
    Ok(Sections {
        list,
        change,
        start,
    })
}

fn resolve_section(
    def: &SectionDef,
    index: usize,
    chord_names: &[&str],
    base: &Voice,
) -> Result<Section, RecipeError> {
    let field = format!("sections[{index}]");
    refuse_unknown(&def.unknown, &field)?;
    let chord_index = |name: &str, field: &str| -> Result<usize, RecipeError> {
        chord_names
            .iter()
            .position(|known| *known == name.trim())
            .ok_or_else(|| RecipeError::new(field, format!("`{name}` is not one of the chords")))
    };

    let change_field = format!("{field}.change");
    let rows = match &def.change {
        Some(ChangeDef::Table(table)) => chance_rows(table, &change_field, chord_names, "chords")?,
        Some(ChangeDef::Word(_)) | None => {
            return Err(RecipeError::new(
                change_field,
                "is a table of chances: a section's chords are the ones its change has a row for",
            ))
        }
    };
    let in_section: Vec<bool> = rows.iter().map(|row| !row.is_empty()).collect();
    if !in_section.contains(&true) {
        return Err(RecipeError::new(change_field, "has no rows"));
    }
    // Every chord a row leads to is a chord of the section: it has its own
    // row, or the planner would find nothing to follow it with.
    for (from, row) in rows.iter().enumerate() {
        if let Some((to, _)) = row.iter().find(|(to, _)| !in_section[*to]) {
            return Err(RecipeError::new(
                format!("{change_field}.{}.{}", chord_names[from], chord_names[*to]),
                format!(
                    "`{}` is not one of this section's chords: its change has no row for it",
                    chord_names[*to]
                ),
            ));
        }
    }

    let begins_field = format!("{field}.begins");
    let begins = match &def.begins {
        Some(name) => chord_index(name, &begins_field)?,
        None => return Err(RecipeError::new(begins_field, "needs a first chord")),
    };
    if !in_section[begins] {
        return Err(RecipeError::new(
            begins_field,
            format!(
                "`{}` is not one of this section's chords: its change has no row for it",
                chord_names[begins]
            ),
        ));
    }

    let lasts_field = format!("{field}.lasts");
    let lasts = match &def.lasts {
        Some(span) => {
            let span = span.resolve(&lasts_field, "s", 0.0)?;
            if span.low() <= 0.0 {
                return Err(RecipeError::new(lasts_field, "must be longer than 0 s"));
            }
            span
        }
        None => return Err(RecipeError::new(lasts_field, "needs a length in s")),
    };

    let ends_field = format!("{field}.ends_after");
    let ends_after = match &def.ends_after {
        None => in_section.clone(),
        Some(named) => {
            let list: Vec<&String> = match named {
                NamesDef::One(name) => vec![name],
                NamesDef::Many(names) => names.iter().collect(),
            };
            if list.is_empty() {
                return Err(RecipeError::new(ends_field, "names no chord"));
            }
            let mut ends_after = vec![false; chord_names.len()];
            for (at, name) in list.iter().enumerate() {
                let item_field = match named {
                    NamesDef::One(_) => ends_field.clone(),
                    NamesDef::Many(_) => format!("{ends_field}[{at}]"),
                };
                let chord = chord_index(name, &item_field)?;
                if !in_section[chord] {
                    return Err(RecipeError::new(
                        item_field,
                        format!(
                            "`{}` is not one of this section's chords: its change has no row for it",
                            chord_names[chord]
                        ),
                    ));
                }
                ends_after[chord] = true;
            }
            ends_after
        }
    };
    if !reaches(&rows, begins, &ends_after) {
        return Err(RecipeError::new(
            ends_field,
            "cannot be reached from `begins` through the section's change, so the section would never end",
        ));
    }

    Ok(Section {
        begins,
        rows,
        lasts,
        ends_after,
        voice: resolve_voice(def.voice.as_ref(), &format!("{field}.voice"), base)?,
    })
}

/// A section's `voice`, its mistakes named under `field`, over `base`.
fn resolve_voice(
    def: Option<&SectionVoiceDef>,
    field: &str,
    base: &Voice,
) -> Result<SectionVoice, RecipeError> {
    let mut voice = SectionVoice {
        brightness: base.brightness,
        cutoff_hertz: base.cutoff_hertz,
        level_db: 0.0,
    };
    let Some(def) = def else {
        return Ok(voice);
    };
    refuse_unknown(&def.unknown, field)?;
    if let Some(value) = def.brightness {
        voice.brightness = brightness(value, &format!("{field}.brightness"))?;
    }
    if let Some(span) = &def.cutoff {
        voice.cutoff_hertz = Some(cutoff(span, &format!("{field}.cutoff"))?);
    }
    voice.level_db = level(def.level, &format!("{field}.level"), 0.0)?;
    Ok(voice)
}

/// Whether a chord marked in `goal` is `from` or can follow it, through
/// chances above 0.
fn reaches(rows: &[Vec<(usize, f64)>], from: usize, goal: &[bool]) -> bool {
    let mut seen = vec![false; rows.len()];
    let mut pending = vec![from];
    seen[from] = true;
    while let Some(chord) = pending.pop() {
        if goal[chord] {
            return true;
        }
        let mut before = 0.0;
        for &(next, running) in &rows[chord] {
            let chance = running - before;
            before = running;
            if chance > 0.0 && !seen[next] {
                seen[next] = true;
                pending.push(next);
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use crate::api::{Recipe, RecipeDef};
    use crate::{RecipeError, Voice};

    fn recipe(yaml: &str) -> Result<Recipe, RecipeError> {
        serde_yaml::from_str::<RecipeDef>(yaml)
            .expect("parses")
            .resolve()
    }

    const CHORDS: &str = "
chords:
  - { name: Am7, notes: [A2] }
  - { name: D, notes: [D3] }
  - { name: C, notes: [C3] }
  - { name: F, notes: [F3] }
";

    /// The chords and the two sections of Calm 3, with `edit` applied to
    /// the text first, to break one thing at a time.
    fn broken(edit: impl Fn(String) -> String) -> Result<Recipe, RecipeError> {
        let sections = "
sections:
  - name: D
    begins: Am7
    change: { Am7: { D: 1 }, D: { C: 0.6, Am7: 0.4 }, C: { D: 1 } }
    lasts: 130..170 s
    ends_after: C
  - name: F
    begins: F
    change: { F: { C: 1 }, C: { F: 1 } }
    lasts: 60..100 s
    ends_after: F
section_change: { D: { F: 1 }, F: { D: 1 } }
start: D
";
        recipe(&edit(format!("{CHORDS}{sections}")))
    }

    fn field(edit: impl Fn(String) -> String) -> String {
        broken(edit).unwrap_err().field
    }

    #[test]
    fn calms_sections_resolve() {
        let calm = broken(|text| text).expect("valid");
        let sections = calm.sections.as_ref().expect("sections");
        assert_eq!(sections.list.len(), 2);
        assert_eq!(sections.first_chord(), 0, "the piece begins on Am7");
        assert_eq!(calm.start, 0);
        assert_eq!(sections.list[1].begins, 3);
        assert_eq!(sections.list[1].ends_after, [false, false, false, true]);
        assert_eq!(sections.list[0].ends_after, [false, false, true, false]);
        assert!(recipe(CHORDS).unwrap().sections.is_none());
    }

    #[test]
    fn a_section_can_begin_the_piece_by_its_name_and_defaults_to_the_first() {
        let second = broken(|text| text.replace("start: D", "start: F")).unwrap();
        assert_eq!(second.start, 3);
        let first = broken(|text| text.replace("start: D\n", "")).unwrap();
        assert_eq!(first.start, 0);
    }

    #[test]
    fn a_mistake_in_a_section_is_named_by_its_field() {
        // Not both: the chords change by sections' tables.
        assert_eq!(field(|text| format!("{text}change: alternate\n")), "change");
        // `start` names a section, not a chord.
        assert_eq!(
            field(|text| text.replace("start: D", "start: Am7")),
            "start"
        );
        // `section_change` is for sections.
        assert_eq!(
            recipe(&format!("{CHORDS}section_change: alternate"))
                .unwrap_err()
                .field,
            "section_change"
        );
        // Section names: unique, and not empty.
        assert_eq!(
            field(|text| text.replace("name: F\n", "name: D\n")),
            "sections[1].name"
        );
        assert_eq!(
            field(|text| text.replace("name: F\n", "name: ' '\n")),
            "sections[1].name"
        );
        // `section_change` names sections that exist.
        assert_eq!(
            field(|text| text.replace(
                "{ D: { F: 1 }, F: { D: 1 } }",
                "{ D: { G: 1 }, F: { D: 1 } }"
            )),
            "section_change.D"
        );
        assert_eq!(
            field(|text| text.replace("{ D: { F: 1 }, F: { D: 1 } }", "{ D: { F: 1 } }")),
            "section_change"
        );
        // A section's chords exist ...
        assert_eq!(
            field(|text| text.replace("begins: F", "begins: G")),
            "sections[1].begins"
        );
        assert_eq!(
            field(|text| text.replace("F: { C: 1 }, C: { F: 1 }", "G: { C: 1 }, C: { F: 1 }")),
            "sections[1].change"
        );
        assert_eq!(
            field(|text| text.replace("F: { C: 1 }, C: { F: 1 }", "F: { G: 1 }, C: { F: 1 }")),
            "sections[1].change.F"
        );
        assert_eq!(
            field(|text| text.replace("ends_after: F", "ends_after: G")),
            "sections[1].ends_after"
        );
        // ... and its rows lead only to chords it has rows for.
        assert_eq!(
            field(|text| text.replace("Am7: { D: 1 }, D:", "Am7: { F: 1 }, D:")),
            "sections[0].change.Am7.F"
        );
        // `begins` and `ends_after` are its own.
        assert_eq!(
            field(|text| text.replace("begins: F", "begins: D")),
            "sections[1].begins"
        );
        assert_eq!(
            field(|text| text.replace("ends_after: F", "ends_after: D")),
            "sections[1].ends_after"
        );
        assert_eq!(
            field(|text| text.replace("ends_after: C", "ends_after: [C, F]")),
            "sections[0].ends_after[1]"
        );
        // It can end: `ends_after` is reached from `begins`.
        assert_eq!(
            field(|text| text.replace(
                "Am7: { D: 1 }, D: { C: 0.6, Am7: 0.4 }",
                "Am7: { D: 1 }, D: { C: 0, Am7: 1 }"
            )),
            "sections[0].ends_after"
        );
        // Missing and malformed parts.
        assert_eq!(
            field(|text| text.replace("    lasts: 60..100 s\n", "")),
            "sections[1].lasts"
        );
        assert_eq!(
            field(|text| text.replace("lasts: 60..100 s", "lasts: 0 s")),
            "sections[1].lasts"
        );
        assert_eq!(
            field(|text| text.replace("lasts: 60..100 s", "lasts: 60..100 dB")),
            "sections[1].lasts"
        );
        assert_eq!(
            field(|text| text.replace("    begins: F\n", "")),
            "sections[1].begins"
        );
        assert_eq!(
            field(|text| text.replace("change: { F: { C: 1 }, C: { F: 1 } }", "change: alternate")),
            "sections[1].change"
        );
        assert_eq!(
            field(|text| text.replace("ends_after: F", "ends_after: []")),
            "sections[1].ends_after"
        );
        // Fields a section does not have.
        assert_eq!(
            field(|text| text.replace("    ends_after: F\n", "    ends_after: F\n    hold: 12 s\n")),
            "sections[1].hold"
        );
    }

    /// The chord's own `level`: 0 dB when left out, and refused above +12.
    #[test]
    fn a_chord_has_its_own_level() {
        let calm =
            recipe("chords: [{ name: F, notes: [F2], level: 2.5 }, { name: C, notes: [C3] }]")
                .unwrap();
        assert_eq!(calm.chords()[0].level_db(), 2.5);
        assert_eq!(calm.chords()[1].level_db(), 0.0);
        assert_eq!(
            recipe("chords: [{ name: F, notes: [F2], level: 13 }]")
                .unwrap_err()
                .field,
            "chords[0].level"
        );
    }

    /// A section's pings are appended after the recipe's own, each knowing
    /// its section, and the recipe's own keep their places, so their seeds.
    #[test]
    fn a_sections_pings_follow_the_recipes_and_remember_their_section() {
        let with = broken(|text| {
            text.replace(
                "    lasts: 60..100 s\n",
                "    lasts: 60..100 s\n    pings: [{ range: [C6, C7] }, { range: [C3, C4] }]\n",
            ) + "pings: [{}]\n"
        })
        .expect("valid");
        let kinds: Vec<Option<usize>> = with.pings().iter().map(|pings| pings.section()).collect();
        assert_eq!(kinds, [None, Some(1), Some(1)]);
        let without = broken(|text| text + "pings: [{}]\n").expect("valid");
        assert_eq!(
            with.pings()[0],
            without.pings()[0],
            "the recipe's own kind is as it was"
        );
        let times = |recipe: &Recipe, kind: usize| -> Vec<f64> {
            crate::PingPlanner::new(&recipe.pings()[kind], 4)
                .take(20)
                .map(|event| event.at)
                .collect()
        };
        assert_eq!(times(&with, 0), times(&without, 0));
        assert_ne!(times(&with, 1), times(&with, 2), "each kind its own stream");
    }

    /// Calm 3's two sections over a recipe voice of brightness 0.3 and a
    /// 400 Hz cutoff, `first` and `second` the text of each section's
    /// `voice:` (none when empty).
    fn voiced(first: &str, second: &str) -> Result<Recipe, RecipeError> {
        let line = |text: &str| {
            if text.is_empty() {
                String::new()
            } else {
                format!("    voice: {text}\n")
            }
        };
        broken(|text| {
            text.replace(
                "    lasts: 130..170 s\n",
                &format!("    lasts: 130..170 s\n{}", line(first)),
            )
            .replace(
                "    lasts: 60..100 s\n",
                &format!("    lasts: 60..100 s\n{}", line(second)),
            ) + "voice: { brightness: 0.3, cutoff: 400 Hz }\n"
        })
    }

    /// A section sets what it names and inherits the rest: nothing set is
    /// the recipe's own voice at 0 dB; each of the three may be set alone.
    #[test]
    fn a_section_sets_its_own_brightness_cutoff_and_level() {
        let calm = voiced("", "{ brightness: 0.45, cutoff: 600 Hz, level: -2.5 }").unwrap();
        let voices: Vec<_> = calm.section_voices().copied().collect();
        assert_eq!(voices.len(), 2);
        assert_eq!(voices[0].brightness, 0.3);
        assert_eq!(voices[0].cutoff_hertz, Some(400.0));
        assert_eq!(voices[0].level_db, 0.0);
        assert_eq!(voices[1].brightness, 0.45);
        assert_eq!(voices[1].cutoff_hertz, Some(600.0));
        assert_eq!(voices[1].level_db, -2.5);

        let alone = voiced("{ brightness: 0.1 }", "{ level: 1.5 }").unwrap();
        let voices: Vec<_> = alone.section_voices().copied().collect();
        assert_eq!(
            (
                voices[0].brightness,
                voices[0].cutoff_hertz,
                voices[0].level_db
            ),
            (0.1, Some(400.0), 0.0)
        );
        assert_eq!(
            (
                voices[1].brightness,
                voices[1].cutoff_hertz,
                voices[1].level_db
            ),
            (0.3, Some(400.0), 1.5)
        );
        let cutoff = voiced("{ cutoff: 250 Hz }", "{}").unwrap();
        let first = cutoff.section_voices().next().unwrap();
        assert_eq!(first.cutoff_hertz, Some(250.0));
        assert_eq!(first.brightness, 0.3);
    }

    /// With no voice anywhere a section sounds as the default voice does,
    /// whose cutoff is none; a section's cutoff gives it one. A recipe
    /// without sections has none to list.
    #[test]
    fn a_section_inherits_the_default_voice_and_a_recipe_without_sections_has_none() {
        let calm = broken(|text| text).unwrap();
        let first = calm.section_voices().next().unwrap();
        assert_eq!(first.brightness, Voice::default().brightness);
        assert_eq!(first.cutoff_hertz, None);
        let cut = broken(|text| {
            text.replace(
                "    lasts: 60..100 s\n",
                "    lasts: 60..100 s\n    voice: { cutoff: 900 Hz }\n",
            )
        })
        .unwrap();
        let cutoffs: Vec<_> = cut
            .section_voices()
            .map(|voice| voice.cutoff_hertz)
            .collect();
        assert_eq!(cutoffs, [None, Some(900.0)]);
        assert_eq!(recipe(CHORDS).unwrap().section_voices().count(), 0);
    }

    #[test]
    fn a_sections_voice_mistakes_are_named_by_place() {
        let field = |first: &str, second: &str| voiced(first, second).unwrap_err().field;
        assert_eq!(field("", "{ cutoff: 10 Hz }"), "sections[1].voice.cutoff");
        assert_eq!(
            field("{ cutoff: 300..400 Hz }", ""),
            "sections[0].voice.cutoff"
        );
        assert_eq!(field("", "{ cutoff: 400 dB }"), "sections[1].voice.cutoff");
        assert_eq!(
            field("{ brightness: 1.5 }", ""),
            "sections[0].voice.brightness"
        );
        assert_eq!(
            field("", "{ brightness: -0.1 }"),
            "sections[1].voice.brightness"
        );
        assert_eq!(field("", "{ level: 13 }"), "sections[1].voice.level");
        // Not the instrument's own settings: those stay the recipe's.
        assert_eq!(field("", "{ voices: 3 }"), "sections[1].voice.voices");
        assert_eq!(
            field("", "{ detune: 10 cents }"),
            "sections[1].voice.detune"
        );
    }

    /// A section's voice is not a decision: the chords' turns are the same
    /// with it and without.
    #[test]
    fn a_sections_voice_does_not_move_the_plan() {
        let plain = voiced("", "").unwrap();
        let voiced = voiced("{ brightness: 0.1 }", "{ cutoff: 900 Hz, level: -3 }").unwrap();
        let turns =
            |recipe: &Recipe| -> Vec<_> { crate::Planner::new(recipe, 3).take(60).collect() };
        assert_eq!(turns(&plain), turns(&voiced));
    }

    #[test]
    fn a_sections_ping_mistakes_are_named_by_place() {
        let error = broken(|text| {
            text.replace(
                "    lasts: 130..170 s\n",
                "    lasts: 130..170 s\n    pings: [{}, { range: [C7, C6] }]\n",
            )
        })
        .unwrap_err();
        assert_eq!(error.field, "sections[0].pings[1].range");
        let error = broken(|text| {
            text.replace(
                "    lasts: 60..100 s\n",
                "    lasts: 60..100 s\n    pings: [{ ringg: 1 s }]\n",
            )
        })
        .unwrap_err();
        assert_eq!(error.field, "sections[1].pings[0].ringg");
    }
}
