//! The requests by the day on which they ended, in the time of this computer.
//! They keep the order of the record, the newest first, so a day can come again
//! if a clock was changed.
use gpui_kit::SharedString;
use jiff::{Timestamp, civil::Date, tz::TimeZone};
use observation::{Request, RequestFields};
use std::sync::Arc;

/// Requests that follow each other on one day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Day {
    /// None if the record has no time that can be read.
    pub(super) date: Option<Date>,
    /// The position of its first request.
    pub(super) first: usize,
}

fn moment(row: &RequestFields) -> Option<Timestamp> {
    row.time.as_deref()?.parse().ok()
}

/// The part of a time as the gateway writes it that names the minute, such as
/// `2026-11-23T10:15`. Every time zone in use differs by whole minutes. None
/// if the seconds after it are written in another way or cannot be read.
fn minute(row: &RequestFields) -> Option<&str> {
    let time = row.time.as_deref()?.strip_suffix('Z')?;
    let (minute, seconds) = time.split_at_checked(16)?;
    let mut seconds = seconds.strip_prefix(':')?.splitn(2, '.');
    let (whole, fraction) = (seconds.next()?, seconds.next());
    let digits = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    let read = whole.len() == 2
        && digits(whole)
        && whole < "60"
        && fraction.is_none_or(|part| (1..=9).contains(&part.len()) && digits(part));
    read.then_some(minute)
}

pub(super) fn days<'a>(rows: impl Iterator<Item = &'a Arc<Request>>, zone: &TimeZone) -> Vec<Day> {
    let mut days: Vec<Day> = Vec::new();
    let mut last = None;
    for (first, row) in rows.enumerate() {
        let row = row.fields();
        let this = minute(row);
        // Most requests share the minute of the last one, and need no reading
        // of the whole time.
        if this.is_some() && this == last {
            continue;
        }
        let date = moment(row).map(|at| zone.to_datetime(at).date());
        last = this.filter(|_| date.is_some());
        if days.last().is_none_or(|day| day.date != date) {
            days.push(Day { date, first });
        }
    }
    days
}

pub(super) fn name(date: Option<Date>, today: Option<Date>) -> SharedString {
    let Some(date) = date else {
        return "Unknown day".into();
    };
    if today == Some(date) {
        return "Today".into();
    }
    if today.and_then(|today| today.yesterday().ok()) == Some(date) {
        return "Yesterday".into();
    }
    date.strftime("%-d %B %Y").to_string().into()
}

/// Such as 9:58:04.
pub(super) fn clock(row: &RequestFields, zone: &TimeZone) -> String {
    let at = moment(row).map(|at| zone.to_datetime(at));
    at.map_or_else(|| "—".into(), |at| at.strftime("%-H:%M:%S").to_string())
}

/// Such as 23 November 2026, 9:58:04.
pub(super) fn full(row: &RequestFields, zone: &TimeZone) -> Option<String> {
    let at = zone.to_datetime(moment(row)?);
    Some(at.strftime("%-d %B %Y, %-H:%M:%S").to_string())
}
