//! When each chord comes, how long it holds and how it swells: decided ahead,
//! from the recipe and a seed. The same seed gives the same piece; a new seed
//! a new performance of it.
//!
//! A chord's `hold` is the time from its arrival to the next chord's: the
//! next begins to swell in when this one begins to swell out, so the two
//! overlap for as long as the fades last and the change has no edge. The
//! first chord is already sounding (no swell in): the piece begins in the
//! middle of itself, and its level from the first second is its level.
//!
//! A recipe with sections plays one at a time: its chords change by the
//! section's own table, and once the section's drawn `lasts` is over, the
//! next time a chord it may leave after has had its turn, the next chord is
//! the next section's first. A recipe without sections draws exactly as it
//! always did.
//!
//! A chord that nothing but itself can follow (the only chord, or one whose
//! chances lead only back to it) holds for good once it arrives: its turn's
//! hold is unbounded and no turn follows it. Planned as turns of the same
//! chord, it would swell out and in again over itself every `hold`.

use crate::api::{Change, Recipe};
use crate::random::Random;
use crate::sections::Sections;
use crate::span::Span;

/// One chord's turn.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct ChordEvent {
    /// Which chord, as an index into [`Recipe::chords`].
    pub chord: usize,
    /// When it begins to swell in (s from the start).
    pub at: f64,
    /// Until the next chord arrives (s); this one then swells out. Infinite
    /// for a chord that holds for good: no next chord arrives.
    pub hold: f64,
    pub swell_in: f64,
    pub swell_out: f64,
    /// The section this turn belongs to, as an index into the recipe's
    /// sections; none for a recipe without them. A section begins with its
    /// first chord's turn.
    pub section: Option<usize>,
}

/// Decides the chords' turns one after another. Allocation-free after
/// [`Planner::new`], so an audio thread may ask it for the next turn.
#[derive(Clone, Debug)]
pub struct Planner {
    change: Change,
    /// The sections of a recipe that has them, and which plays.
    sections: Option<Sections>,
    section: usize,
    /// When the section playing may be left (s from the start): its first
    /// chord's turn plus its drawn `lasts`.
    section_ends: f64,
    hold: Vec<Span>,
    /// For each chord, whether it holds for good once it arrives.
    holds: Vec<bool>,
    swell_in: Span,
    swell_out: Span,
    start: usize,
    seed: u64,
    random: Random,
    chord: usize,
    at: f64,
    first: bool,
    /// A chord that holds for good has been given: there is no next turn.
    held: bool,
}

impl Planner {
    pub fn new(recipe: &Recipe, seed: u64) -> Self {
        let mut planner = Self {
            change: recipe.change.clone(),
            sections: recipe.sections.clone(),
            section: 0,
            section_ends: 0.0,
            hold: recipe.hold.clone(),
            // A chord that holds for good is the lone chord of a recipe without
            // sections; a section's chord is always followed by something.
            holds: (0..recipe.chords.len())
                .map(|chord| {
                    recipe.sections.is_none()
                        && recipe.change.leads_only_back(chord, recipe.chords.len())
                })
                .collect(),
            swell_in: recipe.swell_in,
            swell_out: recipe.swell_out,
            start: recipe.start,
            seed,
            random: Random::new(seed),
            chord: recipe.start,
            at: 0.0,
            first: true,
            held: false,
        };
        planner.begin_first_section();
        planner
    }

    /// Back to the start of the same performance.
    pub fn restart(&mut self) {
        self.random = Random::new(self.seed);
        self.chord = self.start;
        self.at = 0.0;
        self.first = true;
        self.held = false;
        self.begin_first_section();
    }

    /// The section the piece starts in, and how long it lasts: the first
    /// draw of a recipe that has sections.
    fn begin_first_section(&mut self) {
        if let Some(sections) = &self.sections {
            self.section = sections.start;
            self.section_ends = sections.list[self.section].lasts.draw(&mut self.random);
        }
    }

    /// The chord after `chord`, whose turn has just ended at `self.at`.
    fn following(&mut self, chord: usize) -> usize {
        if let Some(sections) = &self.sections {
            let section = &sections.list[self.section];
            if self.at >= self.section_ends && section.ends_after[chord] {
                let next = match &sections.change {
                    Change::InOrder => (self.section + 1) % sections.list.len(),
                    Change::Table(rows) => {
                        draw_next(&rows[self.section], self.section, &mut self.random)
                    }
                };
                self.section = next;
                let lasts = sections.list[next].lasts.draw(&mut self.random);
                self.section_ends = self.at + lasts;
                return sections.list[next].begins;
            }
            return draw_next(&section.rows[chord], chord, &mut self.random);
        }
        match &self.change {
            Change::InOrder => (chord + 1) % self.hold.len(),
            Change::Table(rows) => draw_next(&rows[chord], chord, &mut self.random),
        }
    }
}

/// One draw from a row of running chances: the chord it lands on, or `chord`
/// itself for a row with none.
fn draw_next(row: &[(usize, f64)], chord: usize, random: &mut Random) -> usize {
    let draw = random.unit();
    row.iter()
        .find(|(_, running)| draw < *running)
        .or(row.last())
        .map_or(chord, |(next, _)| *next)
}

impl Iterator for Planner {
    type Item = ChordEvent;

    /// The next chord's turn. It never ends, unless a chord that holds for
    /// good arrives: that turn is the last, its hold infinite, and nothing
    /// follows it. A held chord draws no hold and no swell out, which it
    /// never uses.
    fn next(&mut self) -> Option<ChordEvent> {
        if self.held {
            return None;
        }
        let chord = self.chord;
        let holds = self.holds[chord];
        let hold = if holds {
            f64::INFINITY
        } else {
            self.hold[chord].draw(&mut self.random)
        };
        let swell_in = if self.first {
            0.0
        } else {
            self.swell_in.draw(&mut self.random).min(hold)
        };
        let swell_out = if holds {
            0.0
        } else {
            self.swell_out.draw(&mut self.random)
        };
        let event = ChordEvent {
            chord,
            at: self.at,
            hold,
            swell_in,
            swell_out,
            section: self.sections.as_ref().map(|_| self.section),
        };
        self.first = false;
        if holds {
            self.held = true;
            return Some(event);
        }
        self.at += hold;
        self.chord = self.following(chord);
        Some(event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::RecipeDef;

    fn recipe(yaml: &str) -> Recipe {
        serde_yaml::from_str::<RecipeDef>(yaml)
            .expect("parses")
            .resolve()
            .expect("valid")
    }

    const ROCKING: &str = "
chords:
  - { name: D, notes: [D3] }
  - { name: C, notes: [C3] }
change: alternate
hold: 12..16 s
swell: { in: 0.5..6 s, out: 5..24 s }
";

    #[test]
    fn alternate_rocks_and_every_turn_follows_the_last() {
        let turns: Vec<ChordEvent> = Planner::new(&recipe(ROCKING), 1).take(20).collect();
        for (index, turn) in turns.iter().enumerate() {
            assert_eq!(turn.chord, index % 2);
            assert!((12.0..=16.0).contains(&turn.hold), "{turn:?}");
            assert!((5.0..=24.0).contains(&turn.swell_out), "{turn:?}");
            if index > 0 {
                let before = &turns[index - 1];
                assert!((turn.at - (before.at + before.hold)).abs() < 1e-9);
                assert!((0.5..=6.0).contains(&turn.swell_in), "{turn:?}");
            }
        }
        assert_eq!(turns[0].at, 0.0);
        assert_eq!(turns[0].swell_in, 0.0, "the piece begins already sounding");
    }

    #[test]
    fn the_same_seed_is_the_same_piece_and_a_restart_replays_it() {
        let rocking = recipe(ROCKING);
        let first: Vec<ChordEvent> = Planner::new(&rocking, 5).take(10).collect();
        let again: Vec<ChordEvent> = Planner::new(&rocking, 5).take(10).collect();
        assert_eq!(first, again);
        let other: Vec<ChordEvent> = Planner::new(&rocking, 6).take(10).collect();
        assert_ne!(first, other);
        let mut planner = Planner::new(&rocking, 5);
        planner.by_ref().take(7).for_each(drop);
        planner.restart();
        assert_eq!(planner.take(10).collect::<Vec<_>>(), first);
    }

    /// From D, C 80 % and Am7 20 %; Am7 always back to D; C always to D. Over
    /// 5000 turns from D the share going to C is 0.8 within 0.02.
    #[test]
    fn a_table_of_chances_is_followed() {
        let table = recipe(
            "
chords:
  - { name: D, notes: [D3] }
  - { name: C, notes: [C3] }
  - { name: Am7, notes: [A2] }
change: { D: { C: 0.8, Am7: 0.2 }, C: { D: 1 }, Am7: { D: 1 } }
",
        );
        let turns: Vec<usize> = Planner::new(&table, 9)
            .take(10_000)
            .map(|turn| turn.chord)
            .collect();
        let (mut from_d, mut to_c) = (0, 0);
        for pair in turns.windows(2) {
            assert!(
                pair[0] == 0 || pair[1] == 0,
                "C and Am7 always go back to D"
            );
            if pair[0] == 0 {
                from_d += 1;
                if pair[1] == 1 {
                    to_c += 1;
                }
            }
        }
        let share = to_c as f64 / from_d as f64;
        assert!((share - 0.8).abs() < 0.02, "{share}");
    }

    #[test]
    fn a_swell_in_never_outlasts_its_hold() {
        let long = recipe(
            "
chords: [{ name: D, notes: [D3] }, { name: C, notes: [C3] }]
hold: 2 s
swell: { in: 10 s, out: 1 s }
",
        );
        for turn in Planner::new(&long, 2).take(10).skip(1) {
            assert_eq!(turn.swell_in, 2.0);
        }
    }

    /// One chord, with no `change`: one turn from time 0, already sounding,
    /// its hold infinite, and nothing after it; a restart gives it again.
    /// Before, the planner gave the same chord a new turn every `hold`
    /// (14 s by default), each swelling in over the last.
    #[test]
    fn one_chord_holds_for_good() {
        let one = recipe(
            "chords: [{ name: E, notes: [E3, F#3] }]\nhold: 6 s\nswell: { in: 2 s, out: 4 s }",
        );
        let mut planner = Planner::new(&one, 3);
        let turns: Vec<ChordEvent> = planner.by_ref().take(5).collect();
        assert_eq!(turns.len(), 1, "{turns:?}");
        let turn = turns[0];
        assert_eq!((turn.chord, turn.at, turn.swell_in), (0, 0.0, 0.0));
        assert!(turn.hold.is_infinite() && turn.hold > 0.0, "{turn:?}");
        assert_eq!(planner.next(), None);
        planner.restart();
        assert_eq!(planner.take(5).collect::<Vec<_>>(), turns);
        // A table naming only the chord itself holds as well.
        let table = recipe("chords: [{ name: E, notes: [E3] }]\nchange: { E: { E: 1 } }");
        assert_eq!(Planner::new(&table, 1).take(5).count(), 1);
    }

    /// From D, C always (and E never: a chance of 0); C leads only back to
    /// itself. D's turn (hold 6 s), then C's at 6 s, swelling in, holding for
    /// good; nothing after. A chord that can still move on keeps turning.
    #[test]
    fn a_chord_whose_chances_lead_only_back_holds_once_it_arrives() {
        let leading = recipe(
            "
chords: [{ name: D, notes: [D3] }, { name: C, notes: [C3] }, { name: E, notes: [E3] }]
change: { D: { C: 1, E: 0 }, C: { C: 1 }, E: { D: 1 } }
hold: 6 s
swell: { in: 2 s, out: 3 s }
",
        );
        let turns: Vec<ChordEvent> = Planner::new(&leading, 4).take(5).collect();
        assert_eq!(turns.len(), 2, "{turns:?}");
        assert_eq!((turns[0].chord, turns[0].hold), (0, 6.0));
        assert_eq!(
            (turns[1].chord, turns[1].at, turns[1].swell_in),
            (1, 6.0, 2.0)
        );
        assert!(turns[1].hold.is_infinite());
        let moving = recipe(
            "
chords: [{ name: D, notes: [D3] }, { name: C, notes: [C3] }]
change: { D: { D: 0.5, C: 0.5 }, C: { D: 1 } }
",
        );
        assert_eq!(Planner::new(&moving, 4).take(50).count(), 50);
    }

    /// What a recipe without sections drew before sections existed, recorded
    /// from the planner of that day: Calm 2's chords (a table whose every
    /// chance is 1) from seed 1, and a table with real chances from seed 7.
    /// Each turn is (chord, at, hold, swell in, swell out), compared exactly:
    /// sections must not move one draw of a recipe that has none, or every
    /// preset and golden would change with them.
    #[test]
    fn a_recipe_without_sections_draws_what_it_always_drew() {
        #[rustfmt::skip]
        const CALM_2: [(usize, f64, f64, f64, f64); 50] = [
            (0, 0.0, 12.0, 0.0, 6.003026593811656),
            (1, 12.0, 13.314634711482498, 3.959841616024182, 15.750365438627364),
            (2, 25.314634711482498, 11.667182956008466, 3.6140133869250275, 15.081831493192475),
            (1, 36.981817667490965, 12.001295650695683, 4.945651815128977, 7.880979717335395),
            (2, 48.983113318186646, 10.150399783577809, 3.323271773145403, 7.748170039578943),
            (1, 59.13351310176446, 13.709384801822242, 2.9469548616174204, 16.836667374438193),
            (2, 72.8428979035867, 11.430624089297812, 2.9678984463600413, 17.751050612822397),
            (1, 84.27352199288451, 13.03606003546723, 5.543558972827261, 5.192200418160429),
            (2, 97.30958202835174, 10.947959075390807, 4.1350881089517895, 19.963917737349373),
            (1, 108.25754110374255, 13.811792736031588, 4.125277922096078, 7.160385117548721),
            (2, 122.06933383977415, 11.0257499851794, 2.2969525454262074, 7.718862707102226),
            (1, 133.09508382495355, 12.966496379967168, 5.6204184329707845, 7.122145674206097),
            (2, 146.06158020492072, 11.106831618280369, 5.921825602757211, 22.536382313288136),
            (1, 157.1684118232011, 13.530572695158858, 3.1534340336904902, 15.803066171193365),
            (2, 170.69898451835996, 11.330829648258353, 5.409645554829382, 7.5963792975083875),
            (1, 182.0298141666183, 12.37144379983988, 4.393578968529767, 8.213366084341606),
            (2, 194.4012579664582, 11.220020432486528, 2.34710523674802, 23.135550877885606),
            (1, 205.62127839894472, 12.2563008277642, 4.227306021480455, 15.655242283709669),
            (2, 217.87757922670892, 11.046151025957599, 5.18174768299966, 6.95650180460338),
            (1, 228.92373025266653, 13.414838871664132, 2.520568696800482, 15.584895567082322),
            (2, 242.33856912433066, 10.50094685273038, 2.5436773013739065, 21.285972367754596),
            (1, 252.83951597706104, 12.278342882803093, 5.959229199119067, 22.829778426199084),
            (2, 265.11785885986416, 10.616740931755697, 5.3305449722290525, 7.597543935891515),
            (1, 275.73459979161987, 12.94227906768913, 2.070210475413476, 8.70177440806458),
            (2, 288.676878859309, 11.951024581976009, 3.7248906876797387, 13.946738103419646),
            (1, 300.627903441285, 12.95760114596519, 2.2381357897518077, 8.081181984671924),
            (2, 313.5855045872502, 11.322542141724158, 2.1413589537958084, 12.660358954561659),
            (1, 324.9080467289744, 12.153777565052433, 4.2366460197609435, 11.080058105631835),
            (2, 337.06182429402685, 10.033278724701969, 5.320706138325415, 6.9975803226202204),
            (1, 347.0951030187288, 12.923923443518133, 2.625012242515731, 11.538512517795283),
            (2, 360.0190264622469, 11.399056339665558, 3.2418396664091382, 22.635687248667672),
            (1, 371.4180828019125, 13.197485036389352, 2.7722526946383317, 14.493637931595936),
            (2, 384.61556783830184, 10.28894187321082, 4.585130383749112, 15.157248527705944),
            (1, 394.9045097115127, 12.936948912869841, 3.6313250868759077, 23.226156275860912),
            (2, 407.84145862438254, 11.098689807807965, 2.141209634445569, 5.318292038442616),
            (1, 418.9401484321905, 13.508172977379937, 2.720526238839991, 9.884486358524299),
            (2, 432.44832140957044, 11.330017200984331, 4.5067540634062215, 11.404761398137326),
            (1, 443.7783386105548, 12.498066717202171, 5.884075647797825, 18.619782660468434),
            (2, 456.27640532775695, 10.205434721985842, 2.627016874372781, 23.1028155471176),
            (1, 466.4818400497428, 13.107552471849532, 4.780491551843529, 15.037008170879089),
            (2, 479.58939252159234, 11.393597349712229, 3.037207946239175, 15.690778911541594),
            (1, 490.9829898713046, 12.510573292608145, 5.539638302992188, 21.28074382311808),
            (2, 503.49356316391277, 10.931936646989719, 4.1976243133593645, 9.083604974318156),
            (1, 514.4254998109025, 12.111236178581294, 5.265680275046474, 17.6217772948151),
            (2, 526.5367359894838, 11.436873170007553, 4.418977742038894, 11.551981102059816),
            (1, 537.9736091594913, 13.034923729692887, 3.157587400654423, 5.891089205119302),
            (2, 551.0085328891842, 10.453802160660313, 4.117511593797815, 12.960167922653106),
            (1, 561.4623350498445, 12.014078732504808, 5.134671947541252, 18.98446601265788),
            (2, 573.4764137823493, 10.705493104260638, 5.161928589888733, 16.60813204630113),
            (1, 584.1819068866099, 12.136661815289914, 3.9748801029618237, 5.71533020088451),
        ];
        let calm_2 = recipe(
            "
chords:
  - { name: Am7, colour_level: -10, notes: [A2, E3, G3, C4], colour: [C5, D5] }
  - { name: D, colour_level: -20, notes: [D2, A2, D3, A3, D4], colour: [E4, F4, D5, E5] }
  - { name: C, colour_level: -6, notes: [G2, C3, G3, C4], colour: [D4, F4, C5, G5] }
start: Am7
change: { Am7: { D: 1 }, D: { C: 1 }, C: { D: 1 } }
hold: { Am7: 12 s, D: 12..14 s, C: 10..12 s }
swell: { in: 2..6 s, out: 5..24 s, stagger: 0..3 s }
",
        );
        let turns: Vec<_> = Planner::new(&calm_2, 1)
            .take(CALM_2.len())
            .map(|turn| {
                (
                    turn.chord,
                    turn.at,
                    turn.hold,
                    turn.swell_in,
                    turn.swell_out,
                )
            })
            .collect();
        assert_eq!(turns, CALM_2);

        #[rustfmt::skip]
        const CHANCES: [(usize, f64, f64, f64, f64); 40] = [
            (0, 0.0, 9.611258415424937, 0.0, 6.029206279939817),
            (1, 9.611258415424937, 8.255497546104046, 2.5264506079448084, 7.566177474522394),
            (0, 17.86675596152898, 8.182024288452764, 2.8869829757779133, 8.775211964007198),
            (1, 26.048780249981746, 9.623006975079143, 2.251846700539036, 5.1169868945821),
            (0, 35.67178722506089, 9.660593800706227, 1.2350299256349753, 8.39654105605345),
            (1, 45.33238102576712, 11.940110237620072, 1.8366832451478712, 8.751165019075017),
            (0, 57.272491263387195, 10.852835048265224, 2.6120089046459842, 7.745233377163861),
            (1, 68.12532631165242, 10.79505944086419, 2.9914531096729435, 7.9540337774783065),
            (0, 78.92038575251661, 9.179474700492085, 1.4680856070458974, 8.420448185017865),
            (1, 88.09986045300869, 10.217812835850152, 1.8475753670528379, 5.583941433991087),
            (0, 98.31767328885884, 11.356275706096303, 2.1891275835393786, 6.834441153168084),
            (2, 109.67394899495514, 8.869223240124633, 1.009686982489801, 7.2433886693262926),
            (0, 118.54317223507977, 11.498983272352925, 1.6434394442764262, 7.25049985534877),
            (2, 130.04215550743268, 10.157228365471777, 2.4229333831540747, 4.080312341600746),
            (0, 140.19938387290446, 8.970984221339481, 2.701956191252393, 4.667593417765318),
            (1, 149.17036809424394, 10.735383478055839, 1.6003189883379378, 7.637424843664932),
            (0, 159.90575157229978, 10.708248080585264, 1.3395242227092303, 6.875961572535531),
            (2, 170.61399965288504, 9.223004149183716, 2.7284791115007883, 7.753161649140262),
            (0, 179.83700380206875, 9.498489902013457, 1.6589384574219743, 5.706757500609943),
            (2, 189.3354937040822, 9.17798171245947, 1.9448426939793624, 8.389702088892626),
            (0, 198.51347541654167, 11.420924365194134, 1.0983913992529684, 5.443496035096703),
            (1, 209.9343997817358, 8.27114793383021, 2.9039117253890296, 6.54467345020228),
            (0, 218.205547715566, 11.788181879622936, 1.0943240453634948, 7.530089407837173),
            (1, 229.99372959518894, 11.2229277315413, 2.151498477931712, 8.306385924303552),
            (0, 241.21665732673023, 11.357163162134572, 1.547661275265775, 7.880427154273452),
            (2, 252.5738204888648, 10.460767044378272, 2.9365469742034116, 8.711058408753214),
            (0, 263.0345875332431, 8.289274706761145, 1.0628640447812105, 7.890075550693141),
            (2, 271.32386224000425, 11.896413836989218, 2.9277057135617675, 6.441169325121837),
            (0, 283.22027607699346, 11.890406772615009, 1.9061726375451458, 6.999480335285609),
            (2, 295.11068284960845, 10.847597387903834, 2.9032456334944996, 5.865909731534345),
            (0, 305.95828023751227, 10.361206591030557, 1.0425069318941773, 7.229118110829795),
            (2, 316.31948682854284, 10.066198567426202, 1.766618136481734, 8.81821502790628),
            (0, 326.38568539596906, 11.424018502160168, 2.982450261522512, 5.775112879820091),
            (2, 337.8097038981292, 11.3733207269618, 1.9177518713946007, 4.755772504126363),
            (0, 349.18302462509104, 8.762722575325938, 1.8425491498698614, 6.325867561939099),
            (1, 357.945747200417, 8.037277757833216, 2.2985393720286993, 6.323949198583581),
            (0, 365.9830249582502, 11.46237980360553, 1.2477099102945186, 5.720592142162098),
            (2, 377.44540476185574, 10.515166908039012, 1.0812841335628378, 7.1106751451046115),
            (0, 387.96057166989476, 8.081740362462286, 1.7095914622000972, 5.021929037619631),
            (1, 396.0423120323571, 8.127518769164645, 2.414150413504731, 6.110089422312029),
        ];
        let chances = recipe(
            "
chords:
  - { name: D, notes: [D3] }
  - { name: C, notes: [C3] }
  - { name: Am7, notes: [A2] }
change: { D: { C: 0.6, Am7: 0.4 }, C: { D: 1 }, Am7: { D: 1 } }
hold: 8..12 s
swell: { in: 1..3 s, out: 4..9 s }
",
        );
        let turns: Vec<_> = Planner::new(&chances, 7)
            .take(CHANCES.len())
            .map(|turn| {
                (
                    turn.chord,
                    turn.at,
                    turn.hold,
                    turn.swell_in,
                    turn.swell_out,
                )
            })
            .collect();
        assert_eq!(turns, CHANCES);
    }

    /// Calm 3's chords and sections (sources/recipes/calm-3.yaml), with Calm
    /// 2's holds and F's.
    const SECTIONED: &str = "
chords:
  - { name: Am7, notes: [A2, E3, G3, C4], colour: [C5, D5] }
  - { name: D, notes: [D2, A2, D3, A3, D4], colour: [E4, F4, D5, E5] }
  - { name: C, notes: [G2, C3, G3, C4], colour: [D4, F4, C5, G5] }
  - { name: F, notes: [F2, C3, F3, C4, F4], colour: [D4], level: 2.5 }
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
hold: { Am7: 12 s, D: 12..14 s, C: 10..12 s, F: 10..15 s }
swell: { in: 2..6 s, out: 5..24 s }
";

    /// The turns of `recipe` from `seed` that begin within `seconds`, with
    /// the chords' names.
    fn hour(recipe: &Recipe, seed: u64, seconds: f64) -> Vec<(&str, ChordEvent)> {
        Planner::new(recipe, seed)
            .take_while(|turn| turn.at < seconds)
            .map(|turn| (recipe.chords()[turn.chord].name(), turn))
            .collect()
    }

    /// Where each section begins in an hour of Calm 3, by the chords: the D
    /// section on the Am7 that follows an F, the F section on the F that
    /// follows a C that follows a D. Its time and its name.
    fn section_starts(turns: &[(&str, ChordEvent)]) -> Vec<(f64, &'static str)> {
        let mut starts = vec![(0.0, "D")];
        for index in 1..turns.len() {
            let before = turns[index - 1].0;
            let name = turns[index].0;
            let two_before = index.checked_sub(2).map(|before| turns[before].0);
            if name == "Am7" && before == "F" {
                starts.push((turns[index].1.at, "D"));
            }
            if name == "F" && before == "C" && two_before == Some("D") {
                starts.push((turns[index].1.at, "F"));
            }
        }
        starts
    }

    /// Over an hour of Calm 3 the sections come in turn, D then F then D and
    /// so on, and every chord change is one the sections allow: D never goes
    /// straight to F, and C does not go to Am7.
    #[test]
    fn sections_come_in_turn() {
        let calm = recipe(SECTIONED);
        let turns = hour(&calm, 1, 3600.0);
        assert_eq!(
            (turns[0].0, turns[0].1.at, turns[0].1.swell_in),
            ("Am7", 0.0, 0.0)
        );
        let starts = section_starts(&turns);
        assert!(starts.len() >= 20, "{} sections in an hour", starts.len());
        for (index, (_, name)) in starts.iter().enumerate() {
            assert_eq!(*name, if index % 2 == 0 { "D" } else { "F" }, "{starts:?}");
        }
        let allowed = [
            ("Am7", "D"),
            ("D", "C"),
            ("D", "Am7"),
            ("C", "D"),
            ("C", "F"),
            ("F", "C"),
            ("F", "Am7"),
        ];
        for pair in turns.windows(2) {
            assert!(allowed.contains(&(pair[0].0, pair[1].0)), "{pair:?}");
        }
    }

    /// Each turn says the section it belongs to: Am7 and D are always the D
    /// section's (index 0), F the F section's (1), and the C they share
    /// whichever it is played in; a recipe without sections says none.
    #[test]
    fn a_turn_says_its_section() {
        let calm = recipe(SECTIONED);
        let turns = hour(&calm, 1, 3600.0);
        for (name, turn) in &turns {
            match *name {
                "Am7" | "D" => assert_eq!(turn.section, Some(0), "{name} at {}", turn.at),
                "F" => assert_eq!(turn.section, Some(1), "{name} at {}", turn.at),
                _ => assert!(turn.section.is_some(), "{name} at {}", turn.at),
            }
        }
        assert!(turns.iter().any(|(_, turn)| turn.section == Some(1)));
        let rocking: Vec<ChordEvent> = Planner::new(&recipe(ROCKING), 1).take(10).collect();
        assert!(rocking.iter().all(|turn| turn.section.is_none()));
    }

    /// A section lasts at least its drawn time, from its first chord's turn
    /// to the next section's first: D 130 to 170 s and F 60 to 100 s, then
    /// until a chord it may leave after has had its turn (D's C, F's F), so
    /// a little over: for F the C and F after the last that ended in time;
    /// for D a C that may take a few turns of Am7 and D to come.
    #[test]
    fn each_section_lasts_its_time_and_then_until_its_door() {
        let calm = recipe(SECTIONED);
        let turns = hour(&calm, 1, 3600.0);
        let starts = section_starts(&turns);
        for pair in starts.windows(2) {
            let (low, high, most_over) = match pair[0].1 {
                "D" => (130.0, 170.0, 6.0 * 14.0),
                _ => (60.0, 100.0, 12.0 + 15.0),
            };
            let lasted = pair[1].0 - pair[0].0;
            assert!(lasted >= low, "{pair:?} lasted {lasted}");
            assert!(lasted <= high + most_over, "{pair:?} lasted {lasted}");
        }
    }

    /// Between D's section and F's it always goes D, C, F (the C both share is
    /// the door), and back always F, Am7, D (one Am7 between).
    #[test]
    fn the_joins_are_chord_changes_through_c_and_am7() {
        let calm = recipe(SECTIONED);
        let names: Vec<&str> = hour(&calm, 3, 7200.0).iter().map(|turn| turn.0).collect();
        let (mut into_f, mut out_of_f) = (0, 0);
        for window in names.windows(3) {
            if window[2] == "F" && window[1] != "F" && window[1] != "C" {
                panic!("F follows only C or F: {window:?}");
            }
            if window[1] == "C" && window[2] == "F" && window[0] == "D" {
                into_f += 1;
            }
            if window[0] == "F" && window[1] == "Am7" {
                assert_eq!(window[2], "D", "{window:?}");
                out_of_f += 1;
            }
        }
        assert!(
            into_f >= 20 && out_of_f >= 20,
            "{into_f} joins in, {out_of_f} out"
        );
        // The F section's C is not D's door: a C whose neighbours are F.
        for window in names.windows(3) {
            if window[1] == "C" {
                assert!(
                    (window[0] == "D" && matches!(window[2], "D" | "F"))
                        || (window[0] == "F" && window[2] == "F"),
                    "{window:?}"
                );
            }
        }
    }

    #[test]
    fn the_same_seed_is_the_same_hour_and_sections_restart_with_it() {
        let calm = recipe(SECTIONED);
        let first: Vec<ChordEvent> = hour(&calm, 5, 3600.0).iter().map(|turn| turn.1).collect();
        let again: Vec<ChordEvent> = hour(&calm, 5, 3600.0).iter().map(|turn| turn.1).collect();
        assert_eq!(first, again);
        let other: Vec<ChordEvent> = hour(&calm, 6, 3600.0).iter().map(|turn| turn.1).collect();
        assert_ne!(first, other);
        let mut planner = Planner::new(&calm, 5);
        planner.by_ref().take(40).for_each(drop);
        planner.restart();
        assert_eq!(planner.take(first.len()).collect::<Vec<_>>(), first);
    }

    /// One section that never ends (an hour of seconds) with D going to C 60 %
    /// and to Am7 40 %: over 1000 turns from D the share going to C is 0.6
    /// within 0.05.
    #[test]
    fn a_row_of_chances_inside_a_section_is_followed() {
        let one = recipe(
            "
chords:
  - { name: D, notes: [D3] }
  - { name: C, notes: [C3] }
  - { name: Am7, notes: [A2] }
sections:
  - name: only
    begins: D
    change: { D: { C: 0.6, Am7: 0.4 }, C: { D: 1 }, Am7: { D: 1 } }
    lasts: 1000000 s
",
        );
        let turns: Vec<usize> = Planner::new(&one, 11)
            .take(1000)
            .map(|turn| turn.chord)
            .collect();
        let (mut from_d, mut to_c) = (0, 0);
        for pair in turns.windows(2) {
            if pair[0] == 0 {
                from_d += 1;
                if pair[1] == 1 {
                    to_c += 1;
                }
            }
        }
        let share = to_c as f64 / from_d as f64;
        assert!((share - 0.6).abs() < 0.05, "{share} of {from_d}");
    }

    /// A section may leave after any of its chords when `ends_after` is left
    /// out, so it overshoots by less than one chord's hold; with `start`
    /// naming the second section the piece begins on its first chord, and
    /// `section_change: alternate` takes the sections in the order written.
    #[test]
    fn any_chord_ends_a_section_when_none_is_named_and_alternate_takes_them_in_order() {
        let rocking = recipe(
            "
chords:
  - { name: A, notes: [A3] }
  - { name: B, notes: [B3] }
  - { name: X, notes: [E3] }
  - { name: Y, notes: [F3] }
  - { name: Z, notes: [G3] }
sections:
  - { name: low, begins: A, change: { A: { B: 1 }, B: { A: 1 } }, lasts: 30..50 s }
  - { name: high, begins: X, change: { X: { Y: 1 }, Y: { Z: 1 }, Z: { X: 1 } }, lasts: 40 s }
section_change: alternate
start: high
hold: 10..12 s
swell: { in: 1 s, out: 2 s }
",
        );
        let turns = hour(&rocking, 2, 3600.0);
        assert_eq!((turns[0].0, turns[0].1.at), ("X", 0.0));
        // A section begins at its first chord, after a chord of the other.
        let mut begins = vec![(0.0, "high")];
        for pair in turns.windows(2) {
            let (first_of_low, first_of_high) = (pair[1].0 == "A", pair[1].0 == "X");
            let came_from_other = if first_of_low {
                matches!(pair[0].0, "X" | "Y" | "Z")
            } else {
                matches!(pair[0].0, "A" | "B")
            };
            if (first_of_low || first_of_high) && came_from_other {
                begins.push((pair[1].1.at, if first_of_low { "low" } else { "high" }));
            }
        }
        assert!(begins.len() >= 40, "{begins:?}");
        for (index, (_, name)) in begins.iter().enumerate() {
            assert_eq!(*name, if index % 2 == 0 { "high" } else { "low" });
        }
        for pair in begins.windows(2) {
            let (low, high) = if pair[0].1 == "low" {
                (30.0, 50.0)
            } else {
                (40.0, 40.0)
            };
            let lasted = pair[1].0 - pair[0].0;
            assert!(lasted >= low, "{pair:?} {lasted}");
            assert!(
                lasted < high + 12.0,
                "{pair:?} {lasted}: over by more than a hold"
            );
        }
    }

    /// A section of one chord that leads back to itself is not a chord that
    /// holds for good: its turns go on, and it is left when its time is up.
    #[test]
    fn a_section_of_one_chord_keeps_turning_and_is_left() {
        let lone = recipe(
            "
chords: [{ name: A, notes: [A3] }, { name: B, notes: [B3] }]
sections:
  - { name: a, begins: A, change: { A: { A: 1 } }, lasts: 30 s }
  - { name: b, begins: B, change: { B: { B: 1 } }, lasts: 30 s }
hold: 10 s
",
        );
        let names: Vec<&str> = hour(&lone, 1, 200.0).iter().map(|turn| turn.0).collect();
        assert_eq!(names.len(), 20, "{names:?}");
        // 30 s is over at the end of the third turn (10, 20, 30 s).
        assert_eq!(&names[..8], ["A", "A", "A", "B", "B", "B", "A", "A"]);
    }

    /// `ends_after` may name several chords: the section leaves after the
    /// first of them to have its turn once its time is up.
    #[test]
    fn a_section_may_leave_after_any_of_several_chords() {
        let several = recipe(
            "
chords:
  - { name: A, notes: [A3] }
  - { name: B, notes: [B3] }
  - { name: C, notes: [C3] }
  - { name: X, notes: [E3] }
sections:
  - { name: one, begins: A, change: { A: { B: 1 }, B: { C: 1 }, C: { A: 1 } }, lasts: 20 s, ends_after: [B, C] }
  - { name: two, begins: X, change: { X: { X: 1 } }, lasts: 1000000 s }
start: one
hold: 10 s
",
        );
        let names: Vec<&str> = hour(&several, 1, 100.0).iter().map(|turn| turn.0).collect();
        // A at 0, B at 10 (20 s not over at A's end at 10, and B's turn ends
        // at 20: over, and B is a door).
        assert_eq!(names[..4], ["A", "B", "X", "X"]);
    }
}
