//! Note names in scientific pitch with sharps (C4, C#4 … B4), against A4 =
//! 440 Hz: MIDI 60 is C4, 69 is A4. For the summaries, which name struck
//! notes and leading notes.

const NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// The MIDI note nearest `hertz`: 69 + 12·log2(hertz / 440), rounded.
pub(crate) fn nearest_midi(hertz: f64) -> i32 {
    (69.0 + 12.0 * (hertz / 440.0).log2()).round() as i32
}

/// The name of a pitch class: 0 is "C", 3 is "D#", 9 is "A".
pub(crate) fn pitch_class_name(class: usize) -> &'static str {
    NAMES[class % 12]
}

/// The name of MIDI note `midi`: 60 is "C4", 70 is "A#4".
pub(crate) fn note_name(midi: i32) -> String {
    let octave = midi.div_euclid(12) - 1;
    format!("{}{octave}", NAMES[midi.rem_euclid(12) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_are_named_in_scientific_pitch() {
        assert_eq!(note_name(nearest_midi(440.0)), "A4");
        assert_eq!(note_name(nearest_midi(261.63)), "C4");
        assert_eq!(note_name(nearest_midi(466.16)), "A#4");
        assert_eq!(note_name(60), "C4");
        assert_eq!(pitch_class_name(3), "D#");
        assert_eq!(pitch_class_name(70 % 12), "A#");
        assert_eq!(note_name(59), "B3");
        assert_eq!(note_name(36), "C2");
        assert_eq!(note_name(107), "B7");
        // 25 cents flat of A4 is still A4; 60 cents flat is G#4.
        assert_eq!(
            note_name(nearest_midi(440.0 * 2f64.powf(-0.25 / 12.0))),
            "A4"
        );
        assert_eq!(
            note_name(nearest_midi(440.0 * 2f64.powf(-0.6 / 12.0))),
            "G#4"
        );
    }
}
