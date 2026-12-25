//! `krypta import <file>`: a markdown form file becomes a form on the signed-in
//! account, as the web app's import does. The file is read and parsed here,
//! and only the create request carries what it holds: the title,
//! description, questions, theme, quiz answer key and the other settings
//! (such as the confirmation message) encrypted, and the close date, the
//! response limit and whether the form accepts responses, allows editing and
//! notifies on each response, as the plaintext settings the server holds for
//! every form, as the web's create sends them. Nothing printed quotes it
//! beyond the title in the success sentence and the values a problem message
//! names.

use std::cell::Cell;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::{AmbiguousOffset, TimeZone};
use krypta_forms_core::{
    FORM_MARKDOWN_MAX_BYTES, ParseContext, new_form_request, parse_form_markdown,
};
use serde_json::json;

use super::{SignedIn, report, signed_in};
use crate::api::{ApiClient, ApiError};
use crate::forms::sanitize;
use crate::import_messages::{limit_reached, problem_line};
use crate::store::SecretStore;

const NOT_BUILT: &str = "The form could not be prepared from this file.";
const NO_TIME_ZONE: &str = "The system time zone could not be read, so the closing date in this file cannot be placed. Set the TZ environment variable and try again.";
/// After `Could not reach {server}.`: a create whose reply was lost may still
/// have made the form, and a second run would make another.
const MAYBE_CREATED: &str = "If the server received the request before the connection failed, the form may already exist: check krypta forms list before trying again.";

pub fn import(
    path: &Path,
    store: &dyn SecretStore,
    config_dir: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let Some(SignedIn {
        server,
        account,
        session,
        account_key,
    }) = signed_in(store, config_dir, err)
    else {
        return 1;
    };

    // Everything that can be refused without the server is refused before
    // the first request, as the web refuses an oversized file before it
    // fetches the catalogue.
    let source = match read_source(path) {
        Ok(source) => source,
        Err(Unreadable::Io) => {
            let _ = writeln!(
                err,
                "Could not read {}.",
                sanitize(&path.display().to_string())
            );
            return 1;
        }
        Err(Unreadable::Problem(code)) => {
            let _ = writeln!(err, "{}", problem_line(&json!({ "line": 0, "code": code })));
            return 1;
        }
    };

    let client = ApiClient::new(&server, Some(session.session_token.clone()));
    // A catalogue that cannot be had is not fatal: only a file with font or
    // style lines is refused, by the parser, with its own message.
    let fonts = client.font_catalog().ok().flatten();
    // Not `TimeZone::system()`, which falls back to a UTC-like zone when the
    // system's cannot be read and would place a close date hours off.
    let system_zone = TimeZone::try_system().ok();
    let needed_zone = Cell::new(false);
    let local_to_utc = |local: &str| match &system_zone {
        Some(zone) => local_to_utc_in(zone, local),
        None => {
            needed_zone.set(true);
            None
        }
    };
    let result = parse_form_markdown(
        &source,
        ParseContext {
            fonts: fonts.as_deref(),
            new_id: &mut new_question_id,
            local_to_utc: &local_to_utc,
        },
    );
    if needed_zone.get() {
        // The parser read the close date as a problem; the cause is the zone.
        let _ = writeln!(err, "{NO_TIME_ZONE}");
        return 1;
    }
    if result["ok"] != true {
        let problems = result["problems"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        for problem in problems {
            let _ = writeln!(err, "{}", problem_line(problem));
        }
        return 1;
    }

    let form = &result["form"];
    let title = form["title"].as_str().unwrap_or_default();
    let Ok(request) = new_form_request(form, &account_key) else {
        let _ = writeln!(err, "{NOT_BUILT}");
        return 1;
    };
    match client.create_form(&request.body) {
        Ok(id) => {
            let _ = writeln!(
                out,
                "Created \"{}\". Open it at {server}/dashboard/{}",
                sanitize(title),
                sanitize(&id)
            );
            0
        }
        Err(ApiError::Unauthorized) => {
            // A token the server no longer honours is a credential that does
            // nothing, beside an account key that is still worth stealing.
            let _ = store.delete(&server, &account);
            report(&ApiError::Unauthorized, &server, err);
            1
        }
        Err(ApiError::RateLimited) => {
            let _ = writeln!(err, "{}", limit_reached());
            1
        }
        Err(ApiError::Network) => {
            report(&ApiError::Network, &server, err);
            let _ = writeln!(err, "{MAYBE_CREATED}");
            1
        }
        Err(e) => {
            report(&e, &server, err);
            1
        }
    }
}

enum Unreadable {
    Io,
    Problem(&'static str),
}

/// The file as text, read no further than one byte past the limit. Bytes that
/// are not UTF-8 are `notText`, and one leading byte order mark is dropped, as
/// the browser's `Blob.text()` does before the parser sees the text.
fn read_source(path: &Path) -> Result<String, Unreadable> {
    let file = File::open(path).map_err(|_| Unreadable::Io)?;
    let mut bytes = Vec::new();
    file.take(FORM_MARKDOWN_MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Unreadable::Io)?;
    if bytes.len() > FORM_MARKDOWN_MAX_BYTES {
        return Err(Unreadable::Problem("tooLarge"));
    }
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    String::from_utf8(bytes.to_vec()).map_err(|_| Unreadable::Problem("notText"))
}

/// A random (version 4) UUID, as `crypto.randomUUID()` gives the web.
fn new_question_id() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("the system random source is unavailable");
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// `localToUtc` in `apps/web/lib/form-markdown.ts`: the local `YYYY-MM-DDTHH:MM`
/// in `zone` as the instant `Date.prototype.toISOString` would print, or
/// `None` when the web's round trip would refuse it. That is a date the
/// calendar does not have, or a time the clock skips. A time the clock shows
/// twice is the first of the two, which is what `new Date()` picks.
fn local_to_utc_in(zone: &TimeZone, local: &str) -> Option<String> {
    let civil: DateTime = local.parse().ok()?;
    let offset = match zone.to_ambiguous_timestamp(civil).offset() {
        AmbiguousOffset::Unambiguous { offset } => offset,
        AmbiguousOffset::Fold { before, .. } => before,
        AmbiguousOffset::Gap { .. } => return None,
    };
    Some(iso_string(offset.to_timestamp(civil).ok()?))
}

/// `toISOString`: milliseconds always shown, and a year outside 0 to 9999
/// written with a sign and six digits.
fn iso_string(instant: Timestamp) -> String {
    let utc = TimeZone::UTC.to_datetime(instant);
    let year = match utc.year() {
        year @ 0..=9999 => format!("{year:04}"),
        year if year < 0 => format!("-{:06}", -i32::from(year)),
        year => format!("+{year:06}"),
    };
    format!(
        "{year}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        utc.month(),
        utc.day(),
        utc.hour(),
        utc.minute(),
        utc.second(),
        utc.millisecond()
    )
}

#[cfg(test)]
mod tests {
    use jiff::tz::TimeZone;

    use super::{local_to_utc_in, new_question_id};

    fn new_york() -> TimeZone {
        TimeZone::get("America/New_York").unwrap()
    }

    #[test]
    fn an_ordinary_local_time_is_its_utc_instant() {
        assert_eq!(
            local_to_utc_in(&new_york(), "2030-12-31T17:00").as_deref(),
            Some("2030-12-31T22:00:00.000Z")
        );
        assert_eq!(
            local_to_utc_in(&new_york(), "2030-07-01T23:59").as_deref(),
            Some("2030-07-02T03:59:00.000Z")
        );
    }

    #[test]
    fn a_skipped_time_is_refused() {
        assert_eq!(local_to_utc_in(&new_york(), "2030-03-10T02:30"), None);
        assert_eq!(local_to_utc_in(&new_york(), "2030-03-10T02:00"), None);
        assert!(local_to_utc_in(&new_york(), "2030-03-10T03:00").is_some());
    }

    #[test]
    fn a_repeated_time_is_the_first_of_the_two() {
        assert_eq!(
            local_to_utc_in(&new_york(), "2030-11-03T01:30").as_deref(),
            Some("2030-11-03T05:30:00.000Z")
        );
    }

    #[test]
    fn a_date_the_calendar_does_not_have_is_refused() {
        for local in ["2030-02-30T17:00", "2030-13-01T00:00", "2030-12-31T24:00"] {
            assert_eq!(local_to_utc_in(&new_york(), local), None, "{local}");
        }
    }

    #[test]
    fn question_ids_are_version_4_uuids() {
        let id = new_question_id();
        let parts: Vec<&str> = id.split('-').collect();
        assert_eq!(
            parts.iter().map(|p| p.len()).collect::<Vec<_>>(),
            [8, 4, 4, 4, 12]
        );
        assert!(id.chars().all(|c| c == '-' || c.is_ascii_hexdigit()));
        assert!(parts[2].starts_with('4'));
        assert!(matches!(parts[3].as_bytes()[0], b'8' | b'9' | b'a' | b'b'));
        assert_ne!(id, new_question_id());
    }
}
