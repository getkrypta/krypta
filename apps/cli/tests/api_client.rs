use std::net::TcpListener;

use krypta_cli::api::{ApiClient, ApiError, LoginOutcome};

mod common;
use common::{http, mock};

#[test]
fn login_returns_session_token_from_set_cookie() {
    let body =
        r#"{"success":true,"data":{"user_id":"u","wrapped_account_key":"wrapped"},"error":null}"#;
    // Look-alike names come first: only the exact `__Host-session` counts.
    let cookies = "Set-Cookie: other=1; Path=/\r\nSet-Cookie: x__Host-session=evil\r\nSet-Cookie: __Host-session-old=evil\r\nSet-Cookie: __Host-session=abc123; Path=/; HttpOnly; Secure\r\n";
    let (origin, rx) = mock(http("200 OK", cookies, body));
    let client = ApiClient::new(&origin, None);
    match client.login("a@b.example", "ver").unwrap() {
        LoginOutcome::SignedIn {
            session_token,
            wrapped_account_key,
            ..
        } => {
            assert_eq!(session_token, "abc123");
            assert_eq!(wrapped_account_key, "wrapped");
        }
        LoginOutcome::TotpRequired { .. } => panic!("expected sign-in"),
    }
    let request = rx.recv().unwrap();
    assert!(request.starts_with("POST /api/v1/auth/login "));
    let sent: serde_json::Value =
        serde_json::from_str(request.split("\r\n\r\n").nth(1).unwrap()).unwrap();
    assert_eq!(sent["verifier"], "ver");
    assert_eq!(sent["email"], "a@b.example");
}

#[test]
fn login_reports_totp_required() {
    let body =
        r#"{"success":true,"data":{"totp_required":true,"pending_token":"pend"},"error":null}"#;
    let (origin, _rx) = mock(http("200 OK", "", body));
    match ApiClient::new(&origin, None)
        .login("a@b.example", "ver")
        .unwrap()
    {
        LoginOutcome::TotpRequired { pending_token } => assert_eq!(pending_token, "pend"),
        LoginOutcome::SignedIn { .. } => panic!("expected totp"),
    }
}

#[test]
fn verify_totp_returns_session() {
    let body = r#"{"success":true,"data":{"user_id":"u","wrapped_account_key":"w2"},"error":null}"#;
    let cookies = "Set-Cookie: __Host-session=s2; Path=/\r\n";
    let (origin, rx) = mock(http("200 OK", cookies, body));
    match ApiClient::new(&origin, None)
        .verify_totp("pend", "123456")
        .unwrap()
    {
        LoginOutcome::SignedIn {
            session_token,
            wrapped_account_key,
            ..
        } => {
            assert_eq!(session_token, "s2");
            assert_eq!(wrapped_account_key, "w2");
        }
        LoginOutcome::TotpRequired { .. } => panic!("expected sign-in"),
    }
    assert!(
        rx.recv()
            .unwrap()
            .starts_with("POST /api/v1/auth/2fa/verify ")
    );
}

#[test]
fn list_forms_sends_the_session_cookie_and_parses_rows() {
    let body = r#"{"success":true,"data":{"forms":[
      {"id":"f1","role":"owner","membership_state":"active","title_ciphertext":"t","key_scheme":"master_wrap_v1","encrypted_form_data_key":"dk","encrypted_form_private_key":"pk","key_pin":null,"created_at":"2026-01-01T00:00:00Z","archived_at":null,"version":3},
      {"id":"f2","role":"editor","membership_state":"awaiting_keys","title_ciphertext":null,"key_scheme":null,"encrypted_form_data_key":null,"encrypted_form_private_key":null,"key_pin":null,"created_at":"2026-01-02T00:00:00Z","archived_at":"2026-02-01T00:00:00Z","version":null}
    ]},"error":null}"#;
    let (origin, rx) = mock(http("200 OK", "", body));
    let forms = ApiClient::new(&origin, Some("tok9".into()))
        .list_forms()
        .unwrap();
    assert_eq!(forms.len(), 2);
    assert_eq!(forms[0].id, "f1");
    assert_eq!(forms[0].role, "owner");
    assert_eq!(forms[0].title_ciphertext.as_deref(), Some("t"));
    assert_eq!(forms[0].grant.key_scheme.as_deref(), Some("master_wrap_v1"));
    assert_eq!(
        forms[0].grant.encrypted_form_data_key.as_deref(),
        Some("dk")
    );
    assert!(forms[0].archived_at.is_none());
    assert_eq!(forms[1].grant.membership_state, "awaiting_keys");
    assert!(forms[1].title_ciphertext.is_none());
    assert!(forms[1].grant.encrypted_form_data_key.is_none());
    assert_eq!(
        forms[1].archived_at.as_deref(),
        Some("2026-02-01T00:00:00Z")
    );
    let request = rx.recv().unwrap();
    assert!(request.starts_with("GET /api/v1/forms "));
    assert!(
        request
            .to_ascii_lowercase()
            .contains("cookie: __host-session=tok9")
    );
}

#[test]
fn sharing_key_404_is_none() {
    let body =
        r#"{"success":false,"data":null,"error":{"code":"not_found","message":"Not found"}}"#;
    let (origin, _rx) = mock(http("404 Not Found", "", body));
    assert!(
        ApiClient::new(&origin, Some("t".into()))
            .sharing_key()
            .unwrap()
            .is_none()
    );
}

#[test]
fn sharing_key_reads_the_record_and_treats_null_fields_as_none() {
    let body = r#"{"success":true,"data":{"user_id":"u","sharing_public_key":"pub","wrapped_sharing_private_key":"wrap","sharing_key_version":1},"error":null}"#;
    let (origin, _rx) = mock(http("200 OK", "", body));
    let record = ApiClient::new(&origin, Some("t".into()))
        .sharing_key()
        .unwrap()
        .unwrap();
    assert_eq!(record.sharing_public_key, "pub");
    assert_eq!(record.wrapped_sharing_private_key, "wrap");
    assert_eq!(record.version, 1);

    let body = r#"{"success":true,"data":{"user_id":"u","sharing_public_key":null,"wrapped_sharing_private_key":null,"sharing_key_version":null},"error":null}"#;
    let (origin, _rx) = mock(http("200 OK", "", body));
    assert!(
        ApiClient::new(&origin, Some("t".into()))
            .sharing_key()
            .unwrap()
            .is_none()
    );
}

#[test]
fn logout_posts_with_the_cookie() {
    let (origin, rx) = mock(http(
        "200 OK",
        "",
        r#"{"success":true,"data":{},"error":null}"#,
    ));
    ApiClient::new(&origin, Some("tk".into())).logout().unwrap();
    let request = rx.recv().unwrap();
    assert!(request.starts_with("POST /api/v1/auth/logout "));
    assert!(
        request
            .to_ascii_lowercase()
            .contains("cookie: __host-session=tk")
    );
}

#[test]
fn status_401_429_500_map_to_their_errors() {
    for (status, expected) in [
        ("401 Unauthorized", 401),
        ("429 Too Many Requests", 429),
        ("500 Internal Server Error", 500),
    ] {
        let (origin, _rx) = mock(http(
            status,
            "",
            r#"{"success":false,"data":null,"error":{"code":"x","message":"x"}}"#,
        ));
        let error = ApiClient::new(&origin, Some("t".into()))
            .list_forms()
            .err()
            .unwrap();
        match (expected, error) {
            (401, ApiError::Unauthorized)
            | (429, ApiError::RateLimited)
            | (500, ApiError::Server) => {}
            _ => panic!("status {expected} mapped wrongly"),
        }
    }
}

#[test]
fn unreachable_server_is_network_error() {
    let port = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let error = ApiClient::new(&format!("http://127.0.0.1:{port}"), None)
        .login("a@b.example", "v")
        .err()
        .unwrap();
    assert!(matches!(error, ApiError::Network));
}

#[test]
fn a_blank_session_cookie_is_no_cookie() {
    let body =
        r#"{"success":true,"data":{"user_id":"u","wrapped_account_key":"wrapped"},"error":null}"#;
    let (origin, _rx) = mock(http(
        "200 OK",
        "Set-Cookie: __Host-session=   ; Path=/\r\n",
        body,
    ));
    let error = ApiClient::new(&origin, None)
        .login("a@b.example", "ver")
        .err()
        .unwrap();
    assert!(matches!(error, ApiError::Server));
}
