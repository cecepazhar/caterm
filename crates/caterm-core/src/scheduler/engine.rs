//! Engine scheduling loop & schedule evaluation (REQ-38).

use jiff::civil::{DateTime, Time};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

/// Parse schedule expression to calculate next run time.
/// Supports:
/// 1. "every Nh" -> every N hours (e.g. "every 6h", "every 1h")
/// 2. "every Nm" -> every N minutes (e.g. "every 30m", "every 5m")
/// 3. "every Nd" -> every N days (e.g. "every 1d")
/// 4. "at HH:MM" -> daily at specific 24h time (e.g. "at 02:00")
/// 5. Cron syntax: "min hour day_of_month month day_of_week" (e.g. "0 2 * * *")
pub fn calculate_next_run(
    schedule_expr: &str,
    after: Option<Timestamp>,
) -> Result<Timestamp, crate::error::CatermError> {
    let now = after.unwrap_or_else(Timestamp::now);
    let expr = schedule_expr.trim();

    if expr.is_empty() {
        return Err(crate::error::ValidationError::Generic(
            "Schedule expression cannot be empty".to_string(),
        )
        .into());
    }

    // 1. Interval: "every <N><unit>"
    if let Some(rest) = expr.strip_prefix("every ") {
        let trimmed = rest.trim();
        if let Some(num_str) = trimmed.strip_suffix('h') {
            let hours: i64 = num_str.trim().parse().map_err(|_| {
                crate::error::ValidationError::Generic(format!(
                    "Invalid hours in schedule: '{expr}'"
                ))
            })?;
            if hours <= 0 {
                return Err(crate::error::ValidationError::Generic(
                    "Interval hours must be > 0".to_string(),
                )
                .into());
            }
            return add_interval(now, SignedDuration::try_from_hours(hours), expr);
        } else if let Some(num_str) = trimmed.strip_suffix('m') {
            let minutes: i64 = num_str.trim().parse().map_err(|_| {
                crate::error::ValidationError::Generic(format!(
                    "Invalid minutes in schedule: '{expr}'"
                ))
            })?;
            if minutes <= 0 {
                return Err(crate::error::ValidationError::Generic(
                    "Interval minutes must be > 0".to_string(),
                )
                .into());
            }
            return add_interval(now, SignedDuration::try_from_mins(minutes), expr);
        } else if let Some(num_str) = trimmed.strip_suffix('d') {
            let days: i64 = num_str.trim().parse().map_err(|_| {
                crate::error::ValidationError::Generic(format!(
                    "Invalid days in schedule: '{expr}'"
                ))
            })?;
            if days <= 0 {
                return Err(crate::error::ValidationError::Generic(
                    "Interval days must be > 0".to_string(),
                )
                .into());
            }
            let interval = days
                .checked_mul(24)
                .and_then(SignedDuration::try_from_hours);
            return add_interval(now, interval, expr);
        }
    }

    // 2. Specific daily time: "at HH:MM"
    if let Some(time_str) = expr.strip_prefix("at ") {
        let time = parse_time_of_day(time_str.trim()).ok_or_else(|| {
            crate::error::ValidationError::Generic(format!(
                "Invalid time format in schedule (expected HH:MM): '{expr}'"
            ))
        })?;

        let local = TimeZone::system();
        let target_local_date = local.to_datetime(Timestamp::now()).date();
        let target_utc = local_to_timestamp(&local, target_local_date.to_datetime(time))?;
        if target_utc <= now {
            // Schedule for next day
            let next_date = target_local_date.tomorrow().map_err(|_| {
                crate::error::ValidationError::Generic(format!(
                    "Schedule is out of range: '{expr}'"
                ))
            })?;
            return local_to_timestamp(&local, next_date.to_datetime(time));
        } else {
            return Ok(target_utc);
        }
    }

    // 3. 5-part cron syntax: "min hour dom month dow"
    // e.g. "0 2 * * *"
    if let Ok(next) = parse_cron_5_part(expr, now) {
        return Ok(next);
    }

    Err(crate::error::ValidationError::Generic(format!(
        "Unsupported schedule expression format: '{expr}'"
    ))
    .into())
}

/// `now + interval`, or a validation error when the interval or the result is out of range.
fn add_interval(
    now: Timestamp,
    interval: Option<SignedDuration>,
    expr: &str,
) -> Result<Timestamp, crate::error::CatermError> {
    interval
        .and_then(|d| now.checked_add(d).ok())
        .ok_or_else(|| {
            crate::error::ValidationError::Generic(format!("Interval is too large: '{expr}'"))
                .into()
        })
}

/// The instant at which local wall-clock time `dt` occurs; an error when `dt` falls in a DST
/// gap or fold, where it names no instant or two.
fn local_to_timestamp(
    local: &TimeZone,
    dt: DateTime,
) -> Result<Timestamp, crate::error::CatermError> {
    local.to_ambiguous_timestamp(dt).unambiguous().map_err(|_| {
        crate::error::ValidationError::Generic("Ambiguous or invalid local time".to_string()).into()
    })
}

/// `HH:MM`, `HH:MM:SS` or `HH:MM:SS.fff`, read the way chrono's `NaiveTime::from_str` read it,
/// so "at" schedules saved before the move to jiff keep working: one or two digits per field,
/// whitespace allowed around the colons and at the end, any number of fraction digits (the
/// first nine count), and second 60 (a leap second) allowed.
fn parse_time_of_day(s: &str) -> Option<Time> {
    /// One or two ASCII digits after optional whitespace, and what follows them.
    fn number(s: &str) -> Option<(i8, &str)> {
        let s = s.trim_start();
        let len = s.bytes().take(2).take_while(u8::is_ascii_digit).count();
        if len == 0 {
            return None;
        }
        let (digits, rest) = s.split_at(len);
        Some((digits.parse().ok()?, rest))
    }
    fn colon(s: &str) -> Option<&str> {
        s.trim_start().strip_prefix(':')
    }

    let (hour, rest) = number(s)?;
    let (minute, rest) = number(colon(rest)?)?;
    let (second, rest) = match colon(rest).and_then(number) {
        Some((second, rest)) => (Some(second), rest),
        None => (None, rest),
    };
    let (fraction, rest) = match rest.strip_prefix('.') {
        Some(after_dot) if after_dot.starts_with(|c: char| c.is_ascii_digit()) => {
            let len = after_dot.bytes().take_while(u8::is_ascii_digit).count();
            let (digits, rest) = after_dot.split_at(len);
            let digits = digits.get(..9).unwrap_or(digits);
            (Some(format!("{digits:0<9}").parse::<i32>().ok()?), rest)
        }
        _ => (None, rest),
    };
    if !rest.trim_start().is_empty() {
        return None;
    }
    let nanos = match (second, fraction) {
        (_, None) => 0,
        (Some(_), Some(nanos)) => nanos,
        // A fraction needs seconds.
        (None, Some(_)) => return None,
    };
    let (second, nanos) = match second.unwrap_or(0) {
        // chrono kept a leap second as 59 s + 1e9 ns; jiff has no leap seconds, so take the
        // last nanosecond of :59.
        60 => (59, 999_999_999),
        second => (second, nanos),
    };
    Time::new(hour, minute, second, nanos).ok()
}

/// A lightweight 5-part cron evaluator for standard expressions like "0 2 * * *"
fn parse_cron_5_part(expr: &str, now: Timestamp) -> Result<Timestamp, String> {
    let parts: Vec<&str> = expr.split_whitespace().collect();
    if parts.len() != 5 {
        return Err("Cron must have 5 fields (min hour dom month dow)".to_string());
    }

    let min_part = parts.first().copied().unwrap_or("*");
    let hour_part = parts.get(1).copied().unwrap_or("*");
    let _dom_part = parts.get(2).copied().unwrap_or("*");
    let _mon_part = parts.get(3).copied().unwrap_or("*");
    let _dow_part = parts.get(4).copied().unwrap_or("*");

    // Simple matching for common forms:
    // e.g. "0 2 * * *" (Every day at 02:00 UTC/Local)
    let min: u32 = if min_part == "*" {
        0
    } else {
        min_part
            .parse()
            .map_err(|_| "Invalid cron minute".to_string())?
    };

    let hour: u32 = if hour_part == "*" {
        0
    } else {
        hour_part
            .parse()
            .map_err(|_| "Invalid cron hour".to_string())?
    };

    if min >= 60 || hour >= 24 {
        return Err("Cron time out of range".to_string());
    }

    let invalid_time = |_| "Invalid time in cron".to_string();
    let target_time = Time::new(
        i8::try_from(hour).map_err(invalid_time)?,
        i8::try_from(min).map_err(invalid_time)?,
        0,
        0,
    )
    .map_err(|_| "Invalid time in cron".to_string())?;

    // Look for the next occurrence starting from `now`
    let out_of_range = |_| "Cron time out of range".to_string();
    let mut candidate_date = TimeZone::UTC.to_datetime(now).date();
    let mut candidate_utc = TimeZone::UTC
        .to_timestamp(candidate_date.to_datetime(target_time))
        .map_err(out_of_range)?;

    if candidate_utc <= now {
        candidate_date = candidate_date.tomorrow().map_err(out_of_range)?;
        candidate_utc = TimeZone::UTC
            .to_timestamp(candidate_date.to_datetime(target_time))
            .map_err(out_of_range)?;
    }

    Ok(candidate_utc)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn time(h: i8, m: i8, s: i8, ns: i32) -> Option<Time> {
        Some(Time::new(h, m, s, ns).unwrap())
    }

    // Each case was checked against chrono 0.4.45 `NaiveTime::from_str`.
    #[test]
    fn time_of_day_accepts_what_chrono_accepted() {
        assert_eq!(parse_time_of_day("02:00"), time(2, 0, 0, 0));
        assert_eq!(parse_time_of_day("2:00"), time(2, 0, 0, 0));
        assert_eq!(parse_time_of_day("2:5"), time(2, 5, 0, 0));
        assert_eq!(parse_time_of_day("23:59"), time(23, 59, 0, 0));
        assert_eq!(parse_time_of_day("02:00:30"), time(2, 0, 30, 0));
        assert_eq!(parse_time_of_day("02:00:30.5"), time(2, 0, 30, 500_000_000));
        assert_eq!(
            parse_time_of_day("02:00:30.1234567890"),
            time(2, 0, 30, 123_456_789)
        );
        assert_eq!(parse_time_of_day(" 02 : 05 "), time(2, 5, 0, 0));
        assert_eq!(parse_time_of_day("02:00: 30"), time(2, 0, 30, 0));
        assert_eq!(parse_time_of_day("02:00:60"), time(2, 0, 59, 999_999_999));
    }

    #[test]
    fn time_of_day_rejects_what_chrono_rejected() {
        for bad in [
            "",
            "2",
            "24:00",
            "12:60",
            "123:00",
            "002:00",
            "02:000",
            "-1:00",
            "+1:00",
            "aa:bb",
            "0x2:00",
            "02:00:00:00",
            "02:00:",
            "02:00.5",
            "02:00:30.",
            "02:00:30.x",
            "02:00:30 .5",
            "02:00:30. 5",
        ] {
            assert_eq!(parse_time_of_day(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn local_time_in_a_dst_gap_or_fold_is_an_error() {
        let new_york = TimeZone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
        // 2026-03-08 02:30 is skipped (clocks go 02:00 -> 03:00).
        let gap = jiff::civil::date(2026, 3, 8).at(2, 30, 0, 0);
        assert!(local_to_timestamp(&new_york, gap).is_err());
        // 2026-11-01 01:30 happens twice (clocks go 02:00 -> 01:00).
        let fold = jiff::civil::date(2026, 11, 1).at(1, 30, 0, 0);
        assert!(local_to_timestamp(&new_york, fold).is_err());
        let normal = jiff::civil::date(2026, 7, 1).at(2, 0, 0, 0);
        assert_eq!(
            local_to_timestamp(&new_york, normal).unwrap(),
            "2026-07-01T06:00:00Z".parse::<Timestamp>().unwrap()
        );
    }

    #[test]
    fn huge_intervals_are_errors_not_panics() {
        let now: Timestamp = "2026-10-06T12:00:00Z".parse().unwrap();
        assert!(calculate_next_run("every 9223372036854775807h", Some(now)).is_err());
        assert!(calculate_next_run("every 9223372036854775807d", Some(now)).is_err());
        assert!(calculate_next_run("every 100000000h", Some(now)).is_err());
    }
}
