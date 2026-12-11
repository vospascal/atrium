//! What the app holds in memory, by holder, for `--timings`: the line that says where the
//! memory is before anything is done about it.
//!
//! The holders are what the app made itself and knows the size of. Beside them stands what the
//! system says the program has (`footprint`, on a Mac), with its largest kinds: what the two
//! differ by is held by something that is not counted yet, or by the driver.

use std::fmt::Write;

/// The holders with what each holds, in megabytes, the largest first, and their sum.
pub fn holders(held: &[(&'static str, u64)]) -> String {
    let mut held: Vec<(&'static str, u64)> = held
        .iter()
        .copied()
        .filter(|(_, bytes)| *bytes > 0)
        .collect();
    held.sort_by_key(|(_, bytes)| std::cmp::Reverse(*bytes));
    let megabytes = |bytes: u64| bytes as f64 / 1e6;
    let mut line = String::new();
    for (name, bytes) in &held {
        write!(line, "{name} {:.0}, ", megabytes(*bytes)).expect("writing to a string");
    }
    let total: u64 = held.iter().map(|(_, bytes)| bytes).sum();
    write!(line, "{:.0} in all", megabytes(total)).expect("writing to a string");
    line
}

/// What the system says this program has: its footprint and the largest kinds of it, as the
/// `footprint` tool of a Mac writes them. `None` where there is no such tool.
pub fn of_the_system() -> Option<String> {
    let output = std::process::Command::new("footprint")
        .args(["-p", &std::process::id().to_string()])
        .output()
        .ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let footprint = text
        .lines()
        .find_map(|line| line.split_once("Footprint: "))?
        .1
        .split(" (")
        .next()?
        .to_owned();
    // the table's rows are "<dirty> <unit>  <clean> <unit>  <reclaimable> <unit>  <regions>  <kind>",
    // largest first
    let kinds: Vec<String> = text
        .lines()
        .skip_while(|line| !line.trim_start().starts_with("---"))
        .skip(1)
        .take(6)
        .filter_map(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            (words.len() >= 8)
                .then(|| format!("{} {} {}", words[7..].join(" "), words[0], words[1]))
        })
        .collect();
    Some(format!("{footprint} ({})", kinds.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_holders_are_listed_largest_first_with_their_sum_and_an_empty_one_is_left_out() {
        let line = holders(&[
            ("the meshes", 114_000_000),
            ("their sharper pictures", 0),
            ("the chunks' pictures", 389_400_000),
        ]);
        assert_eq!(line, "the chunks' pictures 389, the meshes 114, 503 in all");
        assert_eq!(holders(&[]), "0 in all");
    }
}
