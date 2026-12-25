-- apps/api/migrations/0039_sharing_key_wrapping.sql
--
-- An account's sharing private key used to be wrapped under the account key
-- itself, which once wrapped form keys too, so one could be put in the other's
-- place. It now has a wrapping key of its own (version 2), which only the
-- account's own browser can derive, so the old keys are cleared and each
-- account makes a new pair the next time it is unlocked.
--
-- Nothing opens a grant sealed to an old key again. The memberships stay, so
-- the owner still sees who to share with once the form is made again.
--
-- Version 1 is refused from here on: a page loaded before the upgrade would
-- otherwise store a key its own account could not open afterwards.

UPDATE users
SET sharing_public_key = NULL,
    wrapped_sharing_private_key = NULL,
    sharing_key_version = NULL,
    sharing_key_created_at = NULL
WHERE sharing_public_key IS NOT NULL;

ALTER TABLE users
    DROP CONSTRAINT users_sharing_key_complete,
    ADD CONSTRAINT users_sharing_key_complete CHECK (
        (sharing_public_key IS NULL AND wrapped_sharing_private_key IS NULL
            AND sharing_key_version IS NULL AND sharing_key_created_at IS NULL)
        OR
        (sharing_public_key IS NOT NULL AND wrapped_sharing_private_key IS NOT NULL
            AND sharing_key_version = 2 AND sharing_key_created_at IS NOT NULL)
    );
