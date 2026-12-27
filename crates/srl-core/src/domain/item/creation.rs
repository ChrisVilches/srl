//! When an item was created: its `created` entry (see `docs/items.md`,
//! "Header entries"), a date or a time with its offset.

use jiff::civil::{Date, DateTime};

use crate::config::Schedule;

/// An item's `created`, kept as written, so that writing it again gives
/// the same text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Creation {
    text: String,
    when: When,
}

/// What a `created` says: a study day, or a moment in its own offset.
#[derive(Debug, Clone, PartialEq, Eq)]
enum When {
    Day(Date),
    Time(DateTime),
}

impl Creation {
    /// Reads `text`: a date, `2026-12-27`, or a time with its offset, read
    /// as a log event's `t` is (see [`local_time`]). Errors are plain
    /// reasons.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let when = if is_date(text) {
            text.parse::<Date>().ok().map(When::Day)
        } else {
            local_time(text).ok().map(When::Time)
        };
        let when = when.ok_or_else(|| {
            format!(
                "the value of `created` must be a date, such as `2026-12-27`, or a time with \
                 its offset, such as `2026-12-27T14:03:00+09:00`, not `{text}`"
            )
        })?;
        Ok(Self {
            text: text.to_owned(),
            when,
        })
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.text
    }

    /// The study day the item was created on: a date's own, or that of a
    /// time in its own offset, as for a log event.
    pub(crate) fn study_day(&self, schedule: &Schedule) -> Date {
        match self.when {
            When::Day(day) => day,
            When::Time(time) => schedule.study_day(time),
        }
    }
}

/// Whether `text` is written as a date alone: `YYYY-MM-DD`.
fn is_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 10
        && bytes.iter().enumerate().all(|(i, byte)| match i {
            4 | 7 => *byte == b'-',
            _ => byte.is_ascii_digit(),
        })
}

/// The local date and time of `t`, ISO 8601 with an offset, as written (in
/// its own offset): how a log event's time and an item's `created` are
/// read. Errors are plain reasons.
pub(crate) fn local_time(t: &str) -> Result<DateTime, String> {
    t.parse::<jiff::Timestamp>()
        .map_err(|error| format!("`{t}` is not ISO 8601 with an offset ({error})"))?;
    t.parse::<DateTime>()
        .map_err(|error| format!("`{t}` is not ISO 8601 ({error})"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_times_with_offsets_are_read_as_written() {
        let schedule = Schedule::default();
        for (text, day) in [
            ("2026-12-27", "2026-12-27"),
            ("2026-12-27T14:03:00+09:00", "2026-12-27"),
            ("2026-12-27T14:03:00+00:00", "2026-12-27"),
            // Before `day_starts_at`, the day before.
            ("2026-12-27T02:00:00-05:00", "2026-12-26"),
        ] {
            let creation = Creation::parse(text).unwrap();
            assert_eq!(creation.as_str(), text);
            assert_eq!(creation.study_day(&schedule).to_string(), day);
        }
    }

    #[test]
    fn anything_else_is_refused() {
        for text in [
            "",
            "2026-13-01",
            "2026-02-30",
            "20261227",
            "2026-12-27 ",
            "2026-12-27T14:03:00",
            // UTC has no local time, as in the log.
            "2026-12-27T14:03:00Z",
            "yesterday",
        ] {
            assert!(Creation::parse(text).is_err(), "accepted {text:?}");
        }
    }
}
