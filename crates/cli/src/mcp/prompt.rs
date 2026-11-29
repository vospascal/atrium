//! The bundled prompt `atrium-listening`, and its text as a resource.
//!
//! The text is `skills/atrium-listening/SKILL.md`, embedded when the crate is
//! built: the same file a person reads and a skill loads, with no second copy
//! to drift from it.

/// The skill's Markdown, frontmatter included.
pub(super) const LISTENING: &str = include_str!("../../../../skills/atrium-listening/SKILL.md");

/// The prompt's name, and the name in the skill's frontmatter.
pub(super) const NAME: &str = "atrium-listening";

/// Where the text is a resource.
pub(super) const URI: &str = "atrium://skills/atrium-listening/SKILL.md";

/// The skill's `description:` from its frontmatter, which is the prompt's.
pub(super) fn description() -> &'static str {
    LISTENING
        .lines()
        .find_map(|line| line.strip_prefix("description: "))
        .unwrap_or("How an agent works with Atrium")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The frontmatter names this prompt and describes it, and the body
    /// carries what the server promises: the roots and measuring first.
    #[test]
    fn the_skill_names_itself_and_says_the_rules() {
        assert!(LISTENING.starts_with("---\nname: atrium-listening\n"));
        assert!(description().len() > 40);
        for needed in ["automation-read-root", "dB SPL", "measure"] {
            assert!(LISTENING.contains(needed), "{needed}");
        }
    }
}
