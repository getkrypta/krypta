-- apps/api/migrations/0038_form_ids_are_used_once.sql
--
-- The browser that creates a form chooses its id, so an id has to be refused
-- once its form is gone. Otherwise the owner of a blocked form could delete it
-- and create it again behind the same link, and anyone holding a deleted
-- form's link could put a form of their own there.
--
-- Only a hash is kept. An id is 122 random bits, so the hash says nothing to
-- anyone who does not already hold the link, and no time or owner sits beside
-- it. Triggers rather than statements in the handlers, because a form is
-- deleted on its own, with its owner's account, and by hand.

CREATE TABLE used_form_ids (
    id_hash BYTEA PRIMARY KEY CHECK (octet_length(id_hash) = 32)
);

CREATE FUNCTION remember_used_form_id() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    INSERT INTO used_form_ids (id_hash)
    VALUES (sha256(uuid_send(OLD.id)))
    ON CONFLICT DO NOTHING;
    RETURN NULL;
END;
$$;

CREATE TRIGGER forms_remember_used_id
    AFTER DELETE ON forms
    FOR EACH ROW EXECUTE FUNCTION remember_used_form_id();

-- After the insert, not before it: an insert that raced the deletion has by
-- then waited for it on the primary key, so its hash is there to be seen.
CREATE FUNCTION refuse_used_form_id() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS (
        SELECT 1 FROM used_form_ids
        WHERE id_hash = sha256(uuid_send(NEW.id))
    ) THEN
        RAISE EXCEPTION 'form id already used' USING ERRCODE = 'unique_violation';
    END IF;
    RETURN NULL;
END;
$$;

CREATE TRIGGER forms_refuse_used_id
    AFTER INSERT ON forms
    FOR EACH ROW EXECUTE FUNCTION refuse_used_form_id();
