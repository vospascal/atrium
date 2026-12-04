//! Sections: parts of a piece that take turns, each a few of the recipe's
//! chords and how they change there. One plays for a while, then the next
//! begins (docs/living-recipes-plan.md, "The plan: sections").
//!
//! This is the sections as a preset writes them and as they resolve; the
//! [`Planner`](crate::Planner) plays them.

use serde::Deserialize;

use crate::api::{chance_rows, refuse_unknown, resolve_change, Change, ChangeDef, Unknown};
use crate::events::PingsDef;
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
    #[serde(flatten)]
    unknown: Unknown,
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
/// `start` names the section it begins with (the first when left out).
pub(crate) fn resolve(
    defs: &[SectionDef],
    section_change: Option<&ChangeDef>,
    start: Option<&str>,
    chord_names: &[&str],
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
        .map(|(index, def)| resolve_section(def, index, chord_names))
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
    })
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
    use crate::RecipeError;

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
