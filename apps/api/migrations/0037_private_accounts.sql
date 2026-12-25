-- apps/api/migrations/0037_private_accounts.sql
--
-- Schema for accounts that sign in with a code and hold no email address, for
-- link invitations between accounts that cannot name each other by address,
-- and for blocking a form that breaks an instance's rules. Existing rows need
-- no change: every account so far is an email account, and every invitation an
-- email invitation.

ALTER TABLE users
    ALTER COLUMN email DROP NOT NULL,
    ALTER COLUMN password_hash DROP NOT NULL,
    ALTER COLUMN email_verified_at DROP NOT NULL,
    ADD COLUMN code_hash BYTEA UNIQUE CHECK (octet_length(code_hash) = 32),
    -- An account is one type or the other, never half of each, so a bug or a
    -- partial write cannot leave a private account that still holds an address.
    -- `email_verified_at` keeps its default, which existing inserts rely on, so
    -- creating a private account has to set it to NULL explicitly.
    ADD CONSTRAINT users_one_account_type CHECK (
        (code_hash IS NULL AND email IS NOT NULL AND password_hash IS NOT NULL
            AND email_verified_at IS NOT NULL)
        OR
        (code_hash IS NOT NULL AND email IS NULL AND password_hash IS NULL
            AND email_verified_at IS NULL)
    );

ALTER TABLE account_key_wrappers
    DROP CONSTRAINT account_key_wrappers_method_check;
ALTER TABLE account_key_wrappers
    ADD CONSTRAINT account_key_wrappers_method_check
    CHECK (method IN ('password', 'recovery_code', 'passkey', 'account_code'));

-- The difficulty is the number of leading zero bits a signup puzzle asks for,
-- so each step doubles the work. The ceiling keeps a mistyped setting from
-- making signup impossible on any real device.
ALTER TABLE instance_settings
    ADD COLUMN code_accounts_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    ADD COLUMN pow_difficulty INTEGER NOT NULL DEFAULT 5
        CONSTRAINT instance_settings_pow_difficulty_check
        CHECK (pow_difficulty BETWEEN 1 AND 20);

-- `link_nonce` is 32 random bytes as unpadded base64url, always 43 characters.
--
-- `form_invitations_open_email_idx` is unique over (form_id, invited_email) and
-- is left as it is: NULL addresses never collide, so a form can have several
-- open link invitations, and the invitation upsert names that index's exact
-- columns and predicate.
ALTER TABLE form_invitations
    ALTER COLUMN invited_email DROP NOT NULL,
    ADD COLUMN kind TEXT NOT NULL DEFAULT 'email'
        CONSTRAINT form_invitations_kind_check CHECK (kind IN ('email', 'link')),
    ADD COLUMN link_nonce TEXT
        CONSTRAINT form_invitations_link_nonce_check
        CHECK (link_nonce IS NULL OR char_length(link_nonce) = 43),
    ADD CONSTRAINT form_invitations_kind_shape CHECK (
        (kind = 'email' AND invited_email IS NOT NULL AND link_nonce IS NULL)
        OR
        (kind = 'link' AND invited_email IS NULL AND link_nonce IS NOT NULL)
    );

-- Copied from a link invitation when it is accepted. The owner's browser needs
-- the nonce to derive the link secret again and check the tag, so one without
-- the other could never be verified.
ALTER TABLE form_members
    ADD COLUMN link_nonce TEXT
        CONSTRAINT form_members_link_nonce_check
        CHECK (link_nonce IS NULL OR char_length(link_nonce) = 43),
    ADD COLUMN accept_tag TEXT
        CONSTRAINT form_members_accept_tag_check
        CHECK (accept_tag IS NULL OR char_length(accept_tag) BETWEEN 1 AND 64),
    ADD CONSTRAINT form_members_link_acceptance_shape
        CHECK ((link_nonce IS NULL) = (accept_tag IS NULL));

ALTER TABLE forms
    ADD COLUMN blocked_at TIMESTAMPTZ;

ALTER TABLE admin_audit_events
    DROP CONSTRAINT admin_audit_events_action_check;
ALTER TABLE admin_audit_events
    ADD CONSTRAINT admin_audit_events_action_check CHECK (
        action IN (
            'settings_updated',
            'account_suspended',
            'account_reactivated',
            'form_transferred',
            'account_deletion_started',
            'account_deleted',
            'form_blocked',
            'form_unblocked'
        )
    );
