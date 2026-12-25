//! Turning the forms listing into rows a person can read. The row rules mirror
//! `decryptFormList` in `apps/web/lib/dashboard-forms.ts`.

use krypta_core::{SecretKey, decrypt_with_key};
use krypta_forms_core::open_member_grant;

use crate::api::FormListItem;

const AWAITING_TITLE: &str = "Shared form: waiting for secure access";
const UNAVAILABLE_TITLE: &str = "Form unavailable";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowState {
    Ready,
    Awaiting,
    Unavailable,
}

pub struct Row {
    pub title: String,
    pub role: String,
    pub created: String,
    pub state: RowState,
}

/// Drops every control character, so text written by someone else cannot move
/// the cursor, recolour the terminal or start a new line. The bidirectional
/// override, embedding and isolate characters go too: they are not control
/// characters, but they reorder what is shown (a "Trojan source" title). The
/// plain direction marks Arabic text uses are kept.
pub fn sanitize(text: &str) -> String {
    text.chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .collect()
}

fn row(item: &FormListItem, title: &str, state: RowState) -> Row {
    Row {
        title: sanitize(title),
        role: sanitize(&item.role),
        created: sanitize(&item.created_at).chars().take(10).collect(),
        state,
    }
}

/// One row per item. A grant or title that does not open marks that row
/// unavailable and nothing else.
pub fn rows(
    items: &[FormListItem],
    account_key: &SecretKey,
    sharing_private_key: Option<&SecretKey>,
) -> Vec<Row> {
    items
        .iter()
        .map(|item| {
            let grant = &item.grant;
            let waiting = grant.membership_state != "active"
                || item.title_ciphertext.is_none()
                || grant.key_scheme.is_none()
                || grant.encrypted_form_data_key.is_none()
                || grant.encrypted_form_private_key.is_none();
            let Some(title_ciphertext) = item.title_ciphertext.as_deref().filter(|_| !waiting)
            else {
                return row(item, AWAITING_TITLE, RowState::Awaiting);
            };
            let title = open_member_grant(grant, account_key, sharing_private_key, &item.id)
                .and_then(|keys| decrypt_with_key(title_ciphertext, &keys.form_data_key));
            match title {
                Ok(title) => row(item, &title, RowState::Ready),
                Err(_) => row(item, UNAVAILABLE_TITLE, RowState::Unavailable),
            }
        })
        .collect()
}

/// A plain-text table with a header row. Columns are padded by character
/// count and titles are never cut, so a long or wide title stays whole (a
/// double-width character can still push later columns a cell out of line).
pub fn render(rows: &[Row]) -> String {
    let cells: Vec<[String; 3]> = rows
        .iter()
        .map(|r| [sanitize(&r.title), sanitize(&r.role), sanitize(&r.created)])
        .collect();
    let header = [
        "TITLE".to_string(),
        "ROLE".to_string(),
        "CREATED".to_string(),
    ];
    let width = |column: usize| {
        std::iter::once(&header)
            .chain(&cells)
            .map(|line| line[column].chars().count())
            .max()
            .unwrap_or(0)
    };
    let (title_width, role_width) = (width(0), width(1));
    let mut out = String::new();
    for line in std::iter::once(&header).chain(&cells) {
        let pad_title = " ".repeat(title_width - line[0].chars().count());
        let pad_role = " ".repeat(role_width - line[1].chars().count());
        let text = format!("{}{pad_title}  {}{pad_role}  {}", line[0], line[1], line[2]);
        out.push_str(text.trim_end());
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use krypta_core::{
        SecretKey, create_account_sharing_key, encrypt_with_key, generate_account_key,
        generate_seal_key_pair, generate_symmetric_key, open_sharing_private_key, seal_form_grant,
    };
    use krypta_forms_core::{MemberGrant, form_key_fingerprint, form_key_pin, seal_owner_grant};

    use super::*;
    use crate::api::FormListItem;

    fn owner_item(id: &str, title: &str, account_key: &SecretKey) -> FormListItem {
        let data_key = generate_symmetric_key();
        let private_key = generate_seal_key_pair().private_key;
        let grant = seal_owner_grant(&data_key, &private_key, account_key, id).unwrap();
        FormListItem {
            id: id.into(),
            role: "owner".into(),
            created_at: "2026-03-04T10:11:12Z".into(),
            archived_at: None,
            title_ciphertext: Some(encrypt_with_key(title, &data_key)),
            grant: MemberGrant {
                membership_state: "active".into(),
                key_scheme: Some("master_wrap_v1".into()),
                encrypted_form_data_key: Some(grant.encrypted_form_data_key),
                encrypted_form_private_key: Some(grant.encrypted_form_private_key),
                key_pin: None,
            },
        }
    }

    fn awaiting_item() -> FormListItem {
        FormListItem {
            id: "f-wait".into(),
            role: "editor".into(),
            created_at: "2026-01-02T00:00:00Z".into(),
            archived_at: None,
            title_ciphertext: None,
            grant: MemberGrant {
                membership_state: "awaiting_keys".into(),
                key_scheme: None,
                encrypted_form_data_key: None,
                encrypted_form_private_key: None,
                key_pin: None,
            },
        }
    }

    /// A sealed grant whose pin names some other key, as a planted one would.
    fn wrong_pin_item(account_key: &SecretKey) -> (FormListItem, SecretKey) {
        let record = create_account_sharing_key(account_key);
        let sharing_private = open_sharing_private_key(&record, account_key).unwrap();
        let data_key = generate_symmetric_key();
        let private_key = generate_seal_key_pair().private_key;
        let sealed = seal_form_grant(&data_key, &private_key, &record.sharing_public_key).unwrap();
        let item = FormListItem {
            id: "f-planted".into(),
            role: "viewer".into(),
            created_at: "2026-02-02T00:00:00Z".into(),
            archived_at: None,
            title_ciphertext: Some(encrypt_with_key("planted", &data_key)),
            grant: MemberGrant {
                membership_state: "active".into(),
                key_scheme: Some("account_sealed_box_v1".into()),
                encrypted_form_data_key: Some(sealed.encrypted_form_data_key),
                encrypted_form_private_key: Some(sealed.encrypted_form_private_key),
                key_pin: Some(form_key_pin(
                    account_key,
                    "f-planted",
                    "not-the-fingerprint",
                )),
            },
        };
        (item, sharing_private)
    }

    /// A collaborator's grant as the API serves it once the owner has
    /// provisioned it: sealed to their sharing key, with the pin they recorded
    /// when they accepted (over the fingerprint of the form's private key).
    fn collaborator_item(account_key: &SecretKey) -> (FormListItem, SecretKey) {
        let record = create_account_sharing_key(account_key);
        let sharing_private = open_sharing_private_key(&record, account_key).unwrap();
        let data_key = generate_symmetric_key();
        let private_key = generate_seal_key_pair().private_key;
        let sealed = seal_form_grant(&data_key, &private_key, &record.sharing_public_key).unwrap();
        let item = FormListItem {
            id: "f-shared".into(),
            role: "editor".into(),
            created_at: "2026-02-02".into(),
            archived_at: None,
            title_ciphertext: Some(encrypt_with_key("Shared with me", &data_key)),
            grant: MemberGrant {
                membership_state: "active".into(),
                key_scheme: Some("account_sealed_box_v1".into()),
                encrypted_form_data_key: Some(sealed.encrypted_form_data_key),
                encrypted_form_private_key: Some(sealed.encrypted_form_private_key),
                key_pin: Some(form_key_pin(
                    account_key,
                    "f-shared",
                    &form_key_fingerprint(&private_key),
                )),
            },
        };
        (item, sharing_private)
    }

    #[test]
    fn a_collaborators_sealed_grant_with_the_right_pin_opens() {
        let account_key = generate_account_key();
        let (item, sharing_private) = collaborator_item(&account_key);
        let rows = rows(&[item], &account_key, Some(&sharing_private));
        assert_eq!(rows[0].state, RowState::Ready);
        assert_eq!(rows[0].title, "Shared with me");
        assert_eq!(rows[0].role, "editor");
    }

    #[test]
    fn sanitize_drops_escape_and_control_characters() {
        assert_eq!(sanitize("a\x1b[31mb\r\nc\u{7}"), "a[31mbc");
        assert_eq!(sanitize("a\u{202e}b\u{2066}c"), "abc");
        assert_eq!(sanitize("مرحبا\u{200f}"), "مرحبا\u{200f}");
    }

    #[test]
    fn ready_awaiting_and_unavailable_rows() {
        let account_key = generate_account_key();
        let (planted, sharing_private) = wrong_pin_item(&account_key);
        let items = vec![
            owner_item("f1", "Survey", &account_key),
            awaiting_item(),
            planted,
        ];
        let rows = rows(&items, &account_key, Some(&sharing_private));
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].state, RowState::Ready);
        assert_eq!(rows[0].title, "Survey");
        assert_eq!(rows[0].role, "owner");
        assert_eq!(rows[0].created, "2026-03-04");
        assert_eq!(rows[1].state, RowState::Awaiting);
        assert_eq!(rows[1].title, "Shared form: waiting for secure access");
        assert_eq!(rows[2].state, RowState::Unavailable);
        assert_eq!(rows[2].title, "Form unavailable");
    }

    #[test]
    fn a_sealed_grant_with_no_sharing_key_is_unavailable_but_owners_still_open() {
        let account_key = generate_account_key();
        let (planted, _) = wrong_pin_item(&account_key);
        let items = vec![planted, owner_item("f1", "Mine", &account_key)];
        let rows = rows(&items, &account_key, None);
        assert_eq!(rows[0].state, RowState::Unavailable);
        assert_eq!(rows[1].state, RowState::Ready);
    }

    #[test]
    fn one_bad_row_does_not_hide_the_others() {
        let account_key = generate_account_key();
        let mut bad = owner_item("f-bad", "x", &account_key);
        bad.title_ciphertext = Some("not a ciphertext".into());
        let items = vec![
            owner_item("f1", "First", &account_key),
            bad,
            owner_item("f3", "Third", &account_key),
        ];
        let rows = rows(&items, &account_key, None);
        assert_eq!(rows[0].title, "First");
        assert_eq!(rows[1].state, RowState::Unavailable);
        assert_eq!(rows[2].title, "Third");
    }

    #[test]
    fn titles_roles_and_dates_are_sanitized() {
        let account_key = generate_account_key();
        let mut item = owner_item("f1", "Evil\x1b[2J\x07title", &account_key);
        item.role = "own\x1ber".into();
        item.created_at = "2026-\x1b03-04T00:00:00Z".into();
        let rows = rows(&[item], &account_key, None);
        assert_eq!(rows[0].title, "Evil[2Jtitle");
        assert_eq!(rows[0].role, "owner");
        assert_eq!(rows[0].created, "2026-03-04");
    }

    fn row(title: &str, role: &str, created: &str) -> Row {
        Row {
            title: title.into(),
            role: role.into(),
            created: created.into(),
            state: RowState::Ready,
        }
    }

    #[test]
    fn render_aligns_columns_and_prints_header() {
        let out = render(&[
            row("Short", "owner", "2026-03-04"),
            row("A much longer title", "viewer", "2026-01-02"),
        ]);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[0].starts_with("TITLE"));
        let role_at = lines[0].find("ROLE").unwrap();
        assert_eq!(lines[1].find("owner"), Some(role_at));
        assert_eq!(lines[2].find("viewer"), Some(role_at));
        assert!(lines.iter().all(|l| *l == l.trim_end()));
    }

    #[test]
    fn render_pads_by_character_count_and_never_truncates() {
        let long = "ط".repeat(80);
        let out = render(&[row(&long, "owner", "2026-03-04"), row("ab", "owner", "x")]);
        let lines: Vec<&str> = out.lines().collect();
        assert!(lines[1].starts_with(&long));
        let column = |line: &str| line.chars().position(|c| c == 'o').unwrap();
        assert_eq!(column(lines[1]), column(lines[2]));
    }
}
