//! UTC calendar decomposition and Date time-value arithmetic (21.4.1).
//!
//! These operations use the proleptic Gregorian calendar, an epoch at the start
//! of 1970, and exactly 86,400 seconds per day. Interchange string syntax records
//! local or explicit zones; zone resolution and JavaScript intrinsics
//! are separate implementation steps.

mod calendar;
pub use calendar::{
    MAX_TIME_VALUE, MS_PER_DAY, UtcDateTime, format_iso_date_time, make_date, make_full_year,
    make_time, time_clip,
};
mod make_day;
pub use make_day::make_day;
mod local;
pub use local::LocalTimeZoneError;
mod local_string;
pub use local_string::{
    format_date_string, format_local_date_string, format_local_time_string, parse_local_date_string,
};
mod parse;
pub use parse::{DateTimeString, DateTimeZone, parse_date_time_string};
mod posix;
pub use posix::{PosixDaylightTime, PosixTimeZone, parse_posix_time_zone};
mod recurring;
pub use recurring::{RecurringTimeZone, RecurringTimeZoneError};
mod transition;
pub use transition::{TransitionClock, TransitionDay, TransitionRule};
mod tzif;
pub use tzif::{TzifTimeZone, TzifTimeZoneError};
mod utc_string;
pub use utc_string::{format_utc_date_string, parse_utc_date_string};

#[cfg(test)]
mod tests;
