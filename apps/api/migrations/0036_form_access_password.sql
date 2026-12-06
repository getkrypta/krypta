-- A password a respondent must give before a form opens.
--
-- This is server-enforced access control, not encryption: the form's content
-- is still protected by the link key exactly as before, and the lock only
-- adds a second thing a respondent must hold. The browser derives a check
-- value from the password (Argon2id, then BLAKE2b) and sends only that, so the
-- password itself never reaches the server; `access_password_hash` is the
-- Argon2 hash of that check value, exactly as the login verifier is stored.
-- NULL means the form has no password.
--
-- `access_generation` moves on every set, change and removal, and a pass
-- handed out by the unlock route is bound to the generation it was issued
-- under, so changing or removing the password ends every outstanding pass.
-- It is separate from `version`, which moves on every edit.
--
-- `lock_ciphertext` is the form's theme alone, encrypted in the browser under
-- the link key, so a locked form can show its password screen in its own look
-- and language without serving the schema. NULL whenever there is no
-- password.
ALTER TABLE forms
    ADD COLUMN access_password_hash TEXT,
    ADD COLUMN access_generation INTEGER NOT NULL DEFAULT 0,
    ADD COLUMN lock_ciphertext TEXT;
