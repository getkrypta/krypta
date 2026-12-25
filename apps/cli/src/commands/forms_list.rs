use std::io::Write;
use std::path::Path;

use krypta_core::open_sharing_private_key;

use super::{SignedIn, report, signed_in};
use crate::api::{ApiClient, ApiError};
use crate::forms::{render, rows};
use crate::store::SecretStore;

pub fn forms_list(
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

    let client = ApiClient::new(&server, Some(session.session_token.clone()));
    let expired = |err: &mut dyn Write| {
        // The server no longer honours this token, so keeping it is only a
        // credential that does nothing.
        let _ = store.delete(&server, &account);
        report(&ApiError::Unauthorized, &server, err);
        1
    };
    let forms = match client.list_forms() {
        Ok(forms) => forms,
        Err(ApiError::Unauthorized) => return expired(err),
        Err(e) => {
            report(&e, &server, err);
            return 1;
        }
    };
    // Only the forms shared with this account need the sharing key. When the
    // server cannot supply it, owned forms still list and the shared ones read
    // as unavailable.
    let record = match client.sharing_key() {
        Ok(record) => record,
        Err(ApiError::Unauthorized) => return expired(err),
        Err(ApiError::Network) => {
            report(&ApiError::Network, &server, err);
            return 1;
        }
        Err(_) => None,
    };

    // No sharing key, or one that does not open, still lets owner grants open.
    let sharing_private_key =
        record.and_then(|record| open_sharing_private_key(&record, &account_key).ok());
    let live: Vec<_> = forms
        .into_iter()
        .filter(|form| form.archived_at.is_none())
        .collect();
    if live.is_empty() {
        let _ = writeln!(out, "No forms yet.");
    } else {
        let _ = write!(
            out,
            "{}",
            render(&rows(&live, &account_key, sharing_private_key.as_ref()))
        );
    }
    0
}
