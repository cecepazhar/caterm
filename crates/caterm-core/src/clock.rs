//! Wall-clock time as text: the RFC 3339 form CATerm stores and sends to the UI.
//!
//! CATerm used `chrono` until it was declared unmaintained (RUSTSEC-2026-0543) and now uses
//! `jiff`. Timestamps already written to vaults (SQLite `TEXT` columns), JSON files and the
//! frontend were produced by chrono's `DateTime<Utc>::to_rfc3339()`, whose shape differs from
//! jiff's default `Display` (`+00:00` instead of `Z`; fractions of 0, 3, 6 or 9 digits instead of
//! the shortest form). [`rfc3339`] reproduces chrono's shape exactly, so new rows look like old
//! rows and text ordering on those columns keeps working. Parsing needs no help: jiff reads both
//! shapes.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use std::fmt::Write;

/// `ts` in UTC as RFC 3339, byte for byte what chrono's `DateTime<Utc>::to_rfc3339()` wrote:
/// `2026-12-20T13:45:12.123456700+00:00`. The fraction is left out when it is zero and is
/// otherwise 3, 6 or 9 digits, whichever is the shortest exact one.
///
/// # Infallible: every `Timestamp` has a text form, and writing to a `String` cannot fail.
pub fn rfc3339(ts: Timestamp) -> String {
    let dt = TimeZone::UTC.to_datetime(ts);
    let mut out = String::with_capacity(35);
    let year = dt.year();
    // `write!` to a `String` cannot fail.
    let _ = if (0..=9999).contains(&year) {
        write!(out, "{year:04}")
    } else {
        write!(out, "{year:+05}")
    };
    let _ = write!(
        out,
        "-{:02}-{:02}T{:02}:{:02}:{:02}",
        dt.month(),
        dt.day(),
        dt.hour(),
        dt.minute(),
        dt.second()
    );
    // From the civil time, so it is never negative (unlike `Timestamp::subsec_nanosecond` for
    // instants before 1970).
    let nanos = dt.subsec_nanosecond();
    let _ = if nanos == 0 {
        Ok(())
    } else if nanos % 1_000_000 == 0 {
        write!(out, ".{:03}", nanos / 1_000_000)
    } else if nanos % 1_000 == 0 {
        write!(out, ".{:06}", nanos / 1_000)
    } else {
        write!(out, ".{nanos:09}")
    };
    out.push_str("+00:00");
    out
}

/// The current time as [`rfc3339`].
///
/// # Infallible: reading the clock and formatting it cannot fail.
pub fn now_rfc3339() -> String {
    rfc3339(Timestamp::now())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts(second: i64, nanos: i32) -> Timestamp {
        Timestamp::new(second, nanos).unwrap()
    }

    // Expected strings are chrono 0.4.45 `Utc.timestamp_opt(s, n).unwrap().to_rfc3339()`.
    #[test]
    fn matches_chrono_to_rfc3339() {
        assert_eq!(rfc3339(ts(0, 0)), "1970-01-01T00:00:00+00:00");
        assert_eq!(rfc3339(ts(1_700_000_000, 0)), "2023-11-14T22:13:20+00:00");
        assert_eq!(
            rfc3339(ts(1_700_000_000, 120_000_000)),
            "2023-11-14T22:13:20.120+00:00"
        );
        assert_eq!(
            rfc3339(ts(1_700_000_000, 123_456_000)),
            "2023-11-14T22:13:20.123456+00:00"
        );
        // Windows clock resolution is 100 ns: chrono printed all nine digits.
        assert_eq!(
            rfc3339(ts(1_700_000_000, 123_456_700)),
            "2023-11-14T22:13:20.123456700+00:00"
        );
        assert_eq!(
            rfc3339(ts(1_700_000_000, 1)),
            "2023-11-14T22:13:20.000000001+00:00"
        );
        assert_eq!(
            rfc3339(ts(-1, 500_000_000)),
            "1969-12-31T23:59:59.500+00:00"
        );
        // The largest instant jiff represents.
        assert_eq!(
            rfc3339(Timestamp::MAX),
            "9999-12-30T22:00:00.999999999+00:00"
        );
    }

    #[test]
    fn output_parses_back_to_the_same_instant() {
        for t in [ts(0, 0), ts(1_766_236_512, 123_456_700), ts(-86_401, 1)] {
            assert_eq!(rfc3339(t).parse::<Timestamp>().unwrap(), t);
        }
    }

    #[test]
    fn reads_strings_chrono_wrote() {
        let t: Timestamp = "2026-12-20T13:45:12.123456700+00:00".parse().unwrap();
        assert_eq!(t, ts(1_797_774_312, 123_456_700));
    }
}
