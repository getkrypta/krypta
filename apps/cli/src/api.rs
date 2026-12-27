//! The blocking client for the krypta API. Every reply is the standard
//! envelope; this module reads `data` and maps the status to a small error
//! that carries nothing from the exchange, so no token or key can leak
//! through it.

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use krypta_core::AccountSharingKeyRecord;
use krypta_forms_core::{FontCatalogEntry, MemberGrant};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::json;
use ureq::Agent;
use ureq::http::Response;

use crate::server::use_environment_proxy;

const SESSION_COOKIE: &str = "__Host-session";

#[derive(Debug, PartialEq, Eq)]
pub enum ApiError {
    Unauthorized,
    RateLimited,
    Network,
    Server,
}

pub enum LoginOutcome {
    SignedIn {
        session_token: String,
        wrapped_account_key: String,
        /// Names a private account, which has no address to go by.
        user_id: Option<String>,
    },
    TotpRequired {
        pending_token: String,
    },
}

/// What has to be solved before an account can be made.
pub struct Puzzle {
    /// As the server wrote it, to be sent back.
    pub challenge: String,
    pub bytes: Vec<u8>,
    pub difficulty: u32,
    pub expires_in: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SignupError {
    /// The server makes no private accounts, or not any more.
    Closed,
    PuzzleRejected,
    /// The server refused, or was never asked to make the account.
    Failed(ApiError),
    /// The account may have been made.
    Unknown,
}

#[derive(Deserialize)]
struct PuzzleWire {
    challenge: String,
    difficulty: u32,
    expires_in_seconds: u64,
}

#[derive(Deserialize)]
struct Refusal {
    error: RefusalCode,
}

#[derive(Deserialize)]
struct RefusalCode {
    code: String,
}

/// One row of `GET /forms`. The grant is the part the core opens; the rest is
/// what the listing needs.
pub struct FormListItem {
    pub id: String,
    pub role: String,
    /// The text to show in the CREATED column: `YYYY-MM-DD`, or empty when the
    /// server's value could not be read.
    pub created_at: String,
    pub archived_at: Option<String>,
    pub title_ciphertext: Option<String>,
    pub grant: MemberGrant,
}

#[derive(Deserialize)]
struct Envelope<T> {
    data: T,
}

#[derive(Deserialize)]
struct LoginData {
    #[serde(default)]
    totp_required: bool,
    pending_token: Option<String>,
    wrapped_account_key: Option<String>,
    user_id: Option<String>,
}

#[derive(Deserialize)]
struct FormsData {
    forms: Vec<FormWire>,
}

#[derive(Deserialize)]
struct FormWire {
    id: String,
    role: String,
    membership_state: String,
    title_ciphertext: Option<String>,
    key_scheme: Option<String>,
    encrypted_form_data_key: Option<String>,
    encrypted_form_private_key: Option<String>,
    key_pin: Option<String>,
    /// Read as whatever the API sent; `display_date` makes the text.
    #[serde(default)]
    created_at: serde_json::Value,
    archived_at: Option<String>,
}

#[derive(Deserialize)]
struct CreatedData {
    id: String,
}

/// `FontCatalogPayload` in `apps/web/lib/fonts.ts`.
#[derive(Deserialize)]
struct FontCatalogPayload {
    fonts: Vec<FontCatalogEntry>,
}

#[derive(Deserialize)]
struct SharingKeyWire {
    sharing_public_key: Option<String>,
    wrapped_sharing_private_key: Option<String>,
    sharing_key_version: Option<u8>,
}

impl From<FormWire> for FormListItem {
    fn from(form: FormWire) -> Self {
        FormListItem {
            id: form.id,
            role: form.role,
            created_at: display_date(&form.created_at),
            archived_at: form.archived_at,
            title_ciphertext: form.title_ciphertext,
            grant: MemberGrant {
                membership_state: form.membership_state,
                key_scheme: form.key_scheme,
                encrypted_form_data_key: form.encrypted_form_data_key,
                encrypted_form_private_key: form.encrypted_form_private_key,
                key_pin: form.key_pin,
            },
        }
    }
}

/// The date a form was created, as the listing shows it.
///
/// The API puts a `time::OffsetDateTime` straight into its JSON, and with the
/// features it enables that is an array: `[year, ordinal_day, hour, minute,
/// second, nanosecond, offset_hours, offset_minutes, offset_seconds]`. An RFC
/// 3339 string is read too, in case the API ever formats it. Anything else is
/// an empty date, so one odd value costs a cell and not the whole list.
fn display_date(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Array(parts) => {
            let year = parts.first().and_then(serde_json::Value::as_i64);
            let ordinal = parts.get(1).and_then(serde_json::Value::as_i64);
            match (year, ordinal) {
                (Some(year), Some(ordinal)) => date_from_ordinal(year, ordinal).unwrap_or_default(),
                _ => String::new(),
            }
        }
        serde_json::Value::String(text) => text.chars().take(10).collect(),
        _ => String::new(),
    }
}

/// `YYYY-MM-DD` for the `ordinal`th day of `year`, counting from 1.
fn date_from_ordinal(year: i64, ordinal: i64) -> Option<String> {
    if !(0..=9999).contains(&year) {
        return None;
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let lengths = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if ordinal < 1 || ordinal > lengths.iter().sum::<i64>() {
        return None;
    }
    let mut day = ordinal;
    for (index, length) in lengths.iter().enumerate() {
        if day <= *length {
            return Some(format!("{year:04}-{:02}-{day:02}", index + 1));
        }
        day -= length;
    }
    None
}

pub struct ApiClient {
    origin: String,
    session_token: Option<String>,
    agent: Agent,
}

impl ApiClient {
    pub fn new(server: &str, session_token: Option<String>) -> Self {
        // Statuses are read by this module, redirects are never followed (a
        // redirect would carry the cookie somewhere unvetted) and no request
        // may hang indefinitely.
        let mut builder = Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(30)));
        // A proxy named in the environment must not see the plain http a
        // loopback server is allowed.
        if !use_environment_proxy(server) {
            builder = builder.proxy(None);
        }
        let agent: Agent = builder.build().into();
        ApiClient {
            origin: server.trim_end_matches('/').to_string(),
            session_token,
            agent,
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}/api/v1{path}", self.origin)
    }

    fn cookie(&self) -> Option<String> {
        self.session_token
            .as_ref()
            .map(|token| format!("{SESSION_COOKIE}={token}"))
    }

    fn get(&self, path: &str) -> Result<Response<ureq::Body>, ApiError> {
        let mut request = self.agent.get(self.url(path));
        if let Some(cookie) = self.cookie() {
            request = request.header("Cookie", cookie);
        }
        check(request.call())
    }

    fn post(
        &self,
        path: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<Response<ureq::Body>, ApiError> {
        check(self.send_post(path, body))
    }

    fn send_post(
        &self,
        path: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<Response<ureq::Body>, ureq::Error> {
        let mut request = self.agent.post(self.url(path));
        if let Some(cookie) = self.cookie() {
            request = request.header("Cookie", cookie);
        }
        match body {
            Some(body) => request.send_json(body),
            None => request.send_empty(),
        }
    }

    pub fn signup_puzzle(&self) -> Result<Puzzle, SignupError> {
        let response = self
            .send_post("/auth/code/challenge", None)
            .map_err(|_| SignupError::Failed(ApiError::Network))?;
        // An instance older than private accounts has no such route.
        if matches!(response.status().as_u16(), 403 | 404) {
            return Err(SignupError::Closed);
        }
        let wire: PuzzleWire = check(Ok(response))
            .and_then(read_data)
            .map_err(SignupError::Failed)?;
        let bytes = URL_SAFE_NO_PAD
            .decode(&wire.challenge)
            .map_err(|_| SignupError::Failed(ApiError::Server))?;
        Ok(Puzzle {
            challenge: wire.challenge,
            bytes,
            difficulty: wire.difficulty,
            expires_in: wire.expires_in_seconds,
        })
    }

    /// Makes a private account. Only a reply that certainly made none is a
    /// refusal; anything unclear is `Unknown`, so the caller keeps the code.
    pub fn register_code_account(
        &self,
        challenge: &str,
        answer: u64,
        code_verifier: &str,
        wrapped_account_key: &str,
    ) -> Result<LoginOutcome, SignupError> {
        let mut response = self
            .send_post(
                "/auth/code/register",
                Some(&json!({
                    "challenge": challenge,
                    "answer": answer,
                    "code_verifier": code_verifier,
                    "wrapped_account_key": wrapped_account_key,
                })),
            )
            .map_err(|_| SignupError::Unknown)?;
        match response.status().as_u16() {
            200..=299 => login_outcome(response).map_err(|_| SignupError::Unknown),
            400 => match response.body_mut().read_json::<Refusal>() {
                Ok(refusal) if refusal.error.code == "puzzle_rejected" => {
                    Err(SignupError::PuzzleRejected)
                }
                _ => Err(SignupError::Failed(ApiError::Server)),
            },
            403 => Err(SignupError::Closed),
            429 => Err(SignupError::Failed(ApiError::RateLimited)),
            _ => Err(SignupError::Unknown),
        }
    }

    pub fn login(&self, email: &str, verifier: &str) -> Result<LoginOutcome, ApiError> {
        let response = self.post(
            "/auth/login",
            Some(&json!({ "email": email, "verifier": verifier })),
        )?;
        login_outcome(response)
    }

    /// Signs in to a private account. The verifier both finds the account and
    /// proves it, so nothing else is sent.
    pub fn login_with_code(&self, code_verifier: &str) -> Result<LoginOutcome, ApiError> {
        let response = self.post(
            "/auth/code/login",
            Some(&json!({ "code_verifier": code_verifier })),
        )?;
        login_outcome(response)
    }

    pub fn verify_totp(&self, pending_token: &str, code: &str) -> Result<LoginOutcome, ApiError> {
        let response = self.post(
            "/auth/2fa/verify",
            Some(&json!({ "pending_token": pending_token, "code": code })),
        )?;
        login_outcome(response)
    }

    pub fn logout(&self) -> Result<(), ApiError> {
        self.post("/auth/logout", None).map(|_| ())
    }

    pub fn list_forms(&self) -> Result<Vec<FormListItem>, ApiError> {
        let data: FormsData = read_data(self.get("/forms")?)?;
        Ok(data.forms.into_iter().map(FormListItem::from).collect())
    }

    /// Creates a form from the body `new_form_request` built, and returns its
    /// id. The server refuses a create over the plan's form limit or the daily
    /// per-account cap with 429, which reads as `RateLimited` like every other
    /// 429; the caller words it for a create.
    pub fn create_form(&self, body: &serde_json::Value) -> Result<String, ApiError> {
        let data: CreatedData = read_data(self.post("/forms", Some(body))?)?;
        Ok(data.id)
    }

    /// The web app's font catalogue, a static file at `/fonts/catalog.json` on
    /// the same origin, so it is fetched outside `/api/v1` and without the
    /// session cookie. `None` when the server has no such file.
    pub fn font_catalog(&self) -> Result<Option<Vec<FontCatalogEntry>>, ApiError> {
        let response = self
            .agent
            .get(format!("{}/fonts/catalog.json", self.origin))
            .call();
        let response = check(response)?;
        if response.status().as_u16() == 404 {
            return Ok(None);
        }
        let mut response = response;
        let payload: FontCatalogPayload = response
            .body_mut()
            .read_json()
            .map_err(|_| ApiError::Server)?;
        Ok(Some(payload.fonts))
    }

    /// `None` when the account has no sharing key yet. The handler answers
    /// 200 with null fields in that case, so a 404 and an all-null record both
    /// read as absent.
    pub fn sharing_key(&self) -> Result<Option<AccountSharingKeyRecord>, ApiError> {
        let response = self.get("/account/sharing-key")?;
        if response.status().as_u16() == 404 {
            return Ok(None);
        }
        let wire: SharingKeyWire = read_data(response)?;
        match wire {
            SharingKeyWire {
                sharing_public_key: Some(sharing_public_key),
                wrapped_sharing_private_key: Some(wrapped_sharing_private_key),
                sharing_key_version: Some(version),
            } => Ok(Some(AccountSharingKeyRecord {
                sharing_public_key,
                wrapped_sharing_private_key,
                version,
            })),
            _ => Ok(None),
        }
    }
}

/// Maps the status to what callers can act on. 404 passes through because the
/// one caller that cares (`sharing_key`) reads it as "absent"; everywhere else
/// `read_data` turns it into `Server`.
fn check(
    result: Result<Response<ureq::Body>, ureq::Error>,
) -> Result<Response<ureq::Body>, ApiError> {
    let response = result.map_err(|_| ApiError::Network)?;
    match response.status().as_u16() {
        200..=299 | 404 => Ok(response),
        401 => Err(ApiError::Unauthorized),
        429 => Err(ApiError::RateLimited),
        _ => Err(ApiError::Server),
    }
}

fn read_data<T: DeserializeOwned>(mut response: Response<ureq::Body>) -> Result<T, ApiError> {
    if !response.status().is_success() {
        return Err(ApiError::Server);
    }
    let envelope: Envelope<T> = response
        .body_mut()
        .read_json()
        .map_err(|_| ApiError::Server)?;
    Ok(envelope.data)
}

/// The session token is the value of the `__Host-session` cookie, matched by
/// exact name so a similarly named cookie cannot be mistaken for it.
fn session_token(response: &Response<ureq::Body>) -> Option<String> {
    response
        .headers()
        .get_all("set-cookie")
        .iter()
        .find_map(|value| {
            let first = value.to_str().ok()?.split(';').next()?;
            let (name, token) = first.split_once('=')?;
            // Trimmed first, so a value of only spaces is no cookie at all.
            let token = token.trim();
            (name.trim() == SESSION_COOKIE && !token.is_empty()).then(|| token.to_string())
        })
}

fn login_outcome(response: Response<ureq::Body>) -> Result<LoginOutcome, ApiError> {
    let token = session_token(&response);
    let data: LoginData = read_data(response)?;
    if data.totp_required {
        return data
            .pending_token
            .map(|pending_token| LoginOutcome::TotpRequired { pending_token })
            .ok_or(ApiError::Server);
    }
    match (token, data.wrapped_account_key) {
        (Some(session_token), Some(wrapped_account_key)) => Ok(LoginOutcome::SignedIn {
            session_token,
            wrapped_account_key,
            user_id: data.user_id,
        }),
        _ => Err(ApiError::Server),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{date_from_ordinal, display_date};

    #[test]
    fn ordinal_days_become_calendar_dates() {
        let date = |year, ordinal| date_from_ordinal(year, ordinal).unwrap();
        assert_eq!(date(2026, 1), "2026-01-01");
        assert_eq!(date(2026, 59), "2026-02-28");
        assert_eq!(date(2026, 60), "2026-03-01");
        assert_eq!(date(2026, 365), "2026-12-31");
        assert_eq!(date(2024, 59), "2024-02-28");
        assert_eq!(date(2024, 60), "2024-02-29");
        assert_eq!(date(2024, 61), "2024-03-01");
        assert_eq!(date(2024, 366), "2024-12-31");
        assert_eq!(date(1900, 60), "1900-03-01");
        assert_eq!(date(2000, 60), "2000-02-29");
    }

    #[test]
    fn impossible_ordinals_and_years_are_refused() {
        assert!(date_from_ordinal(2026, 0).is_none());
        assert!(date_from_ordinal(2026, 366).is_none());
        assert!(date_from_ordinal(2024, 367).is_none());
        assert!(date_from_ordinal(-1, 5).is_none());
        assert!(date_from_ordinal(10000, 5).is_none());
    }

    #[test]
    fn the_apis_array_and_an_rfc_3339_string_both_read() {
        assert_eq!(
            display_date(&json!([2026, 63, 10, 0, 0, 123456789, 0, 0, 0])),
            "2026-03-04"
        );
        assert_eq!(display_date(&json!("2026-03-04T10:00:00Z")), "2026-03-04");
    }

    #[test]
    fn anything_else_is_an_empty_date() {
        for value in [
            json!(null),
            json!(7),
            json!({"year": 2026}),
            json!([]),
            json!([2026]),
            json!(["2026", "63"]),
            json!([2026, 400]),
        ] {
            assert_eq!(display_date(&value), "");
        }
    }
}
