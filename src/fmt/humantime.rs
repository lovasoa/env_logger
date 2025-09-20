use std::fmt;
use std::time::SystemTime;
use core::ffi::c_long;

use crate::fmt::{Formatter, TimestampPrecision, TimestampTimeZone};

impl Formatter {
    /// Get a [`Timestamp`] for the current date and time in UTC.
    ///
    /// # Examples
    ///
    /// Include the current timestamp with the log record:
    ///
    /// ```
    /// use std::io::Write;
    ///
    /// let mut builder = env_logger::Builder::new();
    ///
    /// builder.format(|buf, record| {
    ///     let ts = buf.timestamp();
    ///
    ///     writeln!(buf, "{}: {}: {}", ts, record.level(), record.args())
    /// });
    /// ```
    pub fn timestamp(&self) -> Timestamp {
        Timestamp {
            time: SystemTime::now(),
            precision: TimestampPrecision::Seconds,
            tz: TimestampTimeZone::Utc,
        }
    }

    /// Get a [`Timestamp`] for the current date and time in UTC with full
    /// second precision.
    pub fn timestamp_seconds(&self) -> Timestamp {
        Timestamp {
            time: SystemTime::now(),
            precision: TimestampPrecision::Seconds,
            tz: TimestampTimeZone::Utc,
        }
    }

    /// Get a [`Timestamp`] for the current date and time in UTC with
    /// millisecond precision.
    pub fn timestamp_millis(&self) -> Timestamp {
        Timestamp {
            time: SystemTime::now(),
            precision: TimestampPrecision::Millis,
            tz: TimestampTimeZone::Utc,
        }
    }

    /// Get a [`Timestamp`] for the current date and time in UTC with
    /// microsecond precision.
    pub fn timestamp_micros(&self) -> Timestamp {
        Timestamp {
            time: SystemTime::now(),
            precision: TimestampPrecision::Micros,
            tz: TimestampTimeZone::Utc,
        }
    }

    /// Get a [`Timestamp`] for the current date and time in UTC with
    /// nanosecond precision.
    pub fn timestamp_nanos(&self) -> Timestamp {
        Timestamp {
            time: SystemTime::now(),
            precision: TimestampPrecision::Nanos,
            tz: TimestampTimeZone::Utc,
        }
    }

    /// Get a [`Timestamp`] for the current date and time with full
    /// second precision using the specified timezone.
    pub fn timestamp_seconds_with_timezone(&self, tz: TimestampTimeZone) -> Timestamp {
        Timestamp {
            time: SystemTime::now(),
            precision: TimestampPrecision::Seconds,
            tz,
        }
    }

    /// Get a [`Timestamp`] for the current date and time with
    /// millisecond precision using the specified timezone.
    pub fn timestamp_millis_with_timezone(&self, tz: TimestampTimeZone) -> Timestamp {
        Timestamp {
            time: SystemTime::now(),
            precision: TimestampPrecision::Millis,
            tz,
        }
    }

    /// Get a [`Timestamp`] for the current date and time with
    /// microsecond precision using the specified timezone.
    pub fn timestamp_micros_with_timezone(&self, tz: TimestampTimeZone) -> Timestamp {
        Timestamp {
            time: SystemTime::now(),
            precision: TimestampPrecision::Micros,
            tz,
        }
    }

    /// Get a [`Timestamp`] for the current date and time with
    /// nanosecond precision using the specified timezone.
    pub fn timestamp_nanos_with_timezone(&self, tz: TimestampTimeZone) -> Timestamp {
        Timestamp {
            time: SystemTime::now(),
            precision: TimestampPrecision::Nanos,
            tz,
        }
    }
}

/// An [RFC3339] formatted timestamp.
///
/// The timestamp implements [`Display`] and can be written to a [`Formatter`].
///
/// [RFC3339]: https://www.ietf.org/rfc/rfc3339.txt
/// [`Display`]: std::fmt::Display
pub struct Timestamp {
    time: SystemTime,
    precision: TimestampPrecision,
    tz: TimestampTimeZone,
}

impl fmt::Debug for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        /// A `Debug` wrapper for `Timestamp` that uses the `Display` implementation.
        struct TimestampValue<'a>(&'a Timestamp);

        impl fmt::Debug for TimestampValue<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, f)
            }
        }

        f.debug_tuple("Timestamp")
            .field(&TimestampValue(self))
            .finish()
    }
}

impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Ok(ts) = jiff::Timestamp::try_from(self.time) else {
            return Err(fmt::Error);
        };

        // Helper to write the timestamp using jiff's RFC3339 formatter into a string
        // with the desired fractional precision.
        let write_ts = |t: jiff::Timestamp| -> Result<String, fmt::Error> {
            let s = match self.precision {
                TimestampPrecision::Seconds => format!("{t:.0}"),
                TimestampPrecision::Millis => format!("{t:.3}"),
                TimestampPrecision::Micros => format!("{t:.6}"),
                TimestampPrecision::Nanos => format!("{t:.9}"),
            };
            Ok(s)
        };

        match self.tz {
            TimestampTimeZone::Utc => {
                let s = write_ts(ts)?;
                f.write_str(&s)
            }
            TimestampTimeZone::FixedOffsetSeconds(offset) => {
                // Shift the instant by the fixed offset and label it with that offset.
                let abs = offset.unsigned_abs();
                let shifted_time = if offset >= 0 {
                    self.time
                        .checked_add(std::time::Duration::from_secs(abs as u64))
                } else {
                    self.time
                        .checked_sub(std::time::Duration::from_secs(abs as u64))
                }
                .ok_or(fmt::Error)?;
                let shifted = jiff::Timestamp::try_from(shifted_time).map_err(|_| fmt::Error)?;

                let mut s = write_ts(shifted)?;
                // Replace trailing 'Z' with the offset or append offset if not present.
                let sign = if offset >= 0 { '+' } else { '-' };
                let hours = abs / 3600;
                let minutes = (abs % 3600) / 60;
                let suffix = format!("{sign}{hours:02}:{minutes:02}");
                if s.ends_with('Z') {
                    s.pop();
                    s.push_str(&suffix);
                } else {
                    s.push_str(&suffix);
                }
                f.write_str(&s)
            }
            TimestampTimeZone::Local => {
                // Attempt to get the local timezone offset at the given instant using jiff.
                // If that fails, fall back to UTC.
                let offset_seconds = local_offset_seconds(self.time).unwrap_or_default();

                let abs = offset_seconds.unsigned_abs();
                let shifted_time = if offset_seconds >= 0 {
                    self.time
                        .checked_add(std::time::Duration::from_secs(abs as u64))
                } else {
                    self.time
                        .checked_sub(std::time::Duration::from_secs(abs as u64))
                }
                .ok_or(fmt::Error)?;
                let shifted = jiff::Timestamp::try_from(shifted_time).map_err(|_| fmt::Error)?;

                let mut s = write_ts(shifted)?;
                let sign = if offset_seconds >= 0 { '+' } else { '-' };
                let hours = abs / 3600;
                let minutes = (abs % 3600) / 60;
                let suffix = format!("{sign}{hours:02}:{minutes:02}");
                if s.ends_with('Z') {
                    s.pop();
                    s.push_str(&suffix);
                } else {
                    s.push_str(&suffix);
                }
                f.write_str(&s)
            }
        }
    }
}

/// Determine the local timezone offset in seconds east of UTC for the given instant.
#[cfg(feature = "humantime")]
fn local_offset_seconds(time: SystemTime) -> Option<i32> {
    #[cfg(target_family = "unix")]
    unsafe {
        use core::ffi::c_char;

        #[repr(C)]
        struct tm {
            tm_sec: i32,
            tm_min: i32,
            tm_hour: i32,
            tm_mday: i32,
            tm_mon: i32,
            tm_year: i32,
            tm_wday: i32,
            tm_yday: i32,
            tm_isdst: i32,
            tm_gmtoff: c_long,
            tm_zone: *const c_char,
        }

        extern "C" {
            fn localtime_r(timep: *const i64, result: *mut tm) -> *mut tm;
        }

        let epoch: i64 = match time.duration_since(std::time::UNIX_EPOCH) {
            Ok(d) => d.as_secs() as i64,
            Err(e) => -(e.duration().as_secs() as i64),
        };

        let mut out_tm = tm {
            tm_sec: 0,
            tm_min: 0,
            tm_hour: 0,
            tm_mday: 0,
            tm_mon: 0,
            tm_year: 0,
            tm_wday: 0,
            tm_yday: 0,
            tm_isdst: 0,
            tm_gmtoff: 0,
            tm_zone: core::ptr::null(),
        };
        let r = localtime_r(&epoch as *const i64, &mut out_tm as *mut tm);
        if r.is_null() {
            return None;
        }

        let off = out_tm.tm_gmtoff;
        if off > i32::MAX as i64 || off < i32::MIN as i64 {
            None
        } else {
            Some(off as i32)
        }
    }

    #[cfg(not(target_family = "unix"))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::Timestamp;
    use crate::fmt::Formatter;
    use crate::fmt::TimestampTimeZone;
    use crate::TimestampPrecision;

    #[test]
    fn test_display_timestamp() {
        let mut ts = Timestamp {
            time: std::time::SystemTime::UNIX_EPOCH,
            precision: TimestampPrecision::Nanos,
            tz: TimestampTimeZone::Utc,
        };

        assert_eq!("1970-01-01T00:00:00.000000000Z", format!("{ts}"));

        ts.precision = TimestampPrecision::Micros;
        assert_eq!("1970-01-01T00:00:00.000000Z", format!("{ts}"));

        ts.precision = TimestampPrecision::Millis;
        assert_eq!("1970-01-01T00:00:00.000Z", format!("{ts}"));

        ts.precision = TimestampPrecision::Seconds;
        assert_eq!("1970-01-01T00:00:00Z", format!("{ts}"));
    }

    #[test]
    fn test_display_timestamp_fixed_positive_offset() {
        let ts = Timestamp {
            time: std::time::SystemTime::UNIX_EPOCH,
            precision: TimestampPrecision::Seconds,
            tz: TimestampTimeZone::FixedOffsetSeconds(2 * 3600 + 30 * 60),
        };

        assert_eq!("1970-01-01T02:30:00+02:30", format!("{ts}"));
    }

    #[test]
    fn test_display_timestamp_fixed_negative_offset() {
        let ts = Timestamp {
            time: std::time::SystemTime::UNIX_EPOCH,
            precision: TimestampPrecision::Millis,
            tz: TimestampTimeZone::FixedOffsetSeconds(-8 * 3600),
        };

        assert_eq!("1969-12-31T16:00:00.000-08:00", format!("{ts}"));
    }

    fn make_formatter() -> Formatter {
        let writer = crate::writer::Builder::new()
            .write_style(crate::fmt::WriteStyle::Never)
            .build();
        Formatter::new(&writer)
    }

    #[test]
    fn test_timestamp_seconds_with_timezone_suffix() {
        let f = make_formatter();
        let ts = f.timestamp_seconds_with_timezone(TimestampTimeZone::FixedOffsetSeconds(5 * 3600));
        let s = ts.to_string();
        assert!(s.ends_with("+05:00"), "{s}");
    }

    #[test]
    fn test_timestamp_millis_with_timezone_suffix() {
        let f = make_formatter();
        let ts = f.timestamp_millis_with_timezone(TimestampTimeZone::FixedOffsetSeconds(-2 * 3600));
        let s = ts.to_string();
        assert!(s.ends_with("-02:00"), "{s}");
        // Ensure we have millisecond precision (3 fractional digits when fractional exists)
        assert!(s.contains('.'));
        let frac = s.split('T').nth(1).unwrap();
        let frac = &frac[..frac.find('+').or_else(|| frac.find('-')).unwrap()];
        let dot = frac.find('.').unwrap();
        assert_eq!(3, frac[dot + 1..].len());
    }

    #[test]
    fn test_timestamp_micros_with_timezone_suffix() {
        let f = make_formatter();
        let ts = f.timestamp_micros_with_timezone(TimestampTimeZone::FixedOffsetSeconds(0));
        let s = ts.to_string();
        assert!(s.ends_with("+00:00"), "{s}");
        let frac = s.split('T').nth(1).unwrap();
        let frac = &frac[..frac.find('+').or_else(|| frac.find('-')).unwrap()];
        let dot = frac.find('.').unwrap();
        assert_eq!(6, frac[dot + 1..].len());
    }

    #[test]
    fn test_timestamp_nanos_with_timezone_suffix() {
        let f = make_formatter();
        let ts = f.timestamp_nanos_with_timezone(TimestampTimeZone::FixedOffsetSeconds(30 * 60));
        let s = ts.to_string();
        assert!(s.ends_with("+00:30"), "{s}");
        let frac = s.split('T').nth(1).unwrap();
        let frac = &frac[..frac.find('+').or_else(|| frac.find('-')).unwrap()];
        let dot = frac.find('.').unwrap();
        assert_eq!(9, frac[dot + 1..].len());
    }
}
