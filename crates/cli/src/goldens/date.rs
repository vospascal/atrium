//! Today's date, for when a golden was blessed: from the system clock, in
//! UTC, with no date library (Howard Hinnant's `civil_from_days`).

use std::time::{SystemTime, UNIX_EPOCH};

/// Today in UTC, as `2026-11-29`.
pub(super) fn today() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    date_of_days_since_epoch((seconds / 86_400) as i64)
}

/// The proleptic Gregorian date `days` after 1970-01-01.
fn date_of_days_since_epoch(days: i64) -> String {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_become_dates() {
        assert_eq!(date_of_days_since_epoch(0), "1970-01-01");
        assert_eq!(date_of_days_since_epoch(11_016), "2000-02-29");
        assert_eq!(date_of_days_since_epoch(20_088), "2024-12-31");
        assert_eq!(date_of_days_since_epoch(20_786), "2026-11-29");
        assert_eq!(today().len(), 10);
    }
}
