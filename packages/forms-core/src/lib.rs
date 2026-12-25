//! The client side of krypta's forms, on top of krypta-core: the keys that
//! bind a form to its schema, link and members (`keys`), the verifier a form's
//! access password is checked by (`access`), invitations by link (`invite`),
//! making an owner's grant and opening a member's (`grants`), quiz answer keys (`answer_key`), the markdown form format and
//! its reader (`form_format`, `markdown`), and the request that creates a form
//! (`new_form`). Like krypta-core it has no network, filesystem, async code,
//! clock or time zone data, and logs nothing.

mod access;
mod answer_key;
mod form_format;
mod grants;
mod invite;
mod keys;
mod markdown;
mod new_form;

pub use access::{derive_form_access_salt, derive_form_access_verifier};
pub use answer_key::reconcile_answer_key;
pub use form_format::{FORM_MARKDOWN_MAX_BYTES, form_format_json};
pub use grants::{MemberGrant, open_member_grant, seal_owner_grant};
pub use invite::{
    invite_accept_tag, invite_link_secret, invite_link_token, verify_invite_accept_tag,
};
pub use keys::{
    derive_quiz_key, form_key_commitment, form_key_fingerprint, form_key_pin,
    matches_form_key_commitment, matches_form_key_pin, matches_member_approval_tag,
    member_approval_tag,
};
pub use markdown::{FontCatalogEntry, ParseContext, parse_form_markdown};
pub use new_form::{NewFormRequest, new_form_request};
