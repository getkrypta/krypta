# Deploying krypta

This directory holds everything needed to run krypta in production, and this
file is the operator's guide to it. It assumes one Linux server, Docker, a
domain you control and an S3-compatible object store. An SMTP provider is
recommended but not required. To look at krypta on your own computer first,
see "Try it locally".

The stack behind the proxy is three containers you run (API, web app,
Postgres) plus Redis, all on a private Docker network. Traefik is the only
thing listening on the internet: it terminates TLS with Let's Encrypt for one
hostname and routes `/api` to the API and everything else to the web app.
Encrypted attachments go to an external object store. Nothing here can read
user content: every form, response and file is encrypted in the browser
before it is sent.

Files:

| File | Purpose |
|---|---|
| `docker-compose.yml` | The production stack. |
| `.env.example` | Template for `.env`, the one file you edit. |
| `traefik/traefik.yml` | Traefik's static configuration. Rarely touched. |
| `backup.sh` | Nightly encrypted database backup, for cron. |
| `docker-compose.local.yml` | A trial on your own computer, from published images. Not for production. |
| `docker-compose.dev.yml`, `docker-compose.smoke.yml`, `garage.toml.example` | Development and local smoke stacks. Not for production. |

## Try it locally

This runs all of krypta on your own computer from the published images. It
needs only Docker with the compose plugin, 2.23.1 or newer:

```bash
curl -fsSLO https://raw.githubusercontent.com/getkrypta/krypta/main/infra/docker/docker-compose.local.yml
docker compose -f docker-compose.local.yml up -d --wait
```

Open <http://localhost:8088> in Chrome or Edge. Safari cannot open it, because
it insists on HTTPS, which a trial on your own computer does not have. Every
email krypta sends, sign-up codes included, appears at
<http://localhost:8028>. To see the administrator's side, sign up as
`admin@example.com` and follow "The first administrator".

Do not put real data in it: its passwords are public. To delete it and
everything in it:

```bash
docker compose -f docker-compose.local.yml down -v
```

## Prerequisites

- **A server.** 2 vCPUs, 4 GB RAM and 40 GB disk on Ubuntu 24.04 or Debian 12
  is enough to start. Install Docker Engine with the compose plugin from
  Docker's own repository, plus `age` and the AWS CLI for backups. Allow only
  ports 22, 80 and 443 through the firewall, use SSH keys, and enable
  unattended security upgrades.
- **A domain**, with DNS you can edit.
- **An S3-compatible object store.** Backblaze B2 is the reference; Cloudflare
  R2, Hetzner Object Storage and AWS S3 also work.
- **An SMTP provider** for transactional mail (Postmark, Resend, Amazon SES,
  Mailgun). Recommended, not required: people can create private accounts,
  which have no email address, without it. Read "Running without email" before
  you skip it, because the administrator needs it.

## Choosing the hostname

Pick this before the first user signs up, because two settings derived from
it are permanent.

`DOMAIN` is the hostname users visit, for example `getkrypta.com` or
`forms.getkrypta.com`. It can change later at the cost of a rebuild and a
redirect.

`WEBAUTHN_RP_ID` is the passkey relying-party ID. A passkey is scoped to it
forever: a credential enrolled against `getkrypta.com` works from
`getkrypta.com`, `forms.getkrypta.com` and `secrets.getkrypta.com`, while one
enrolled against `forms.getkrypta.com` works only there. The scope can be
narrowed by moving to a subdomain later, never widened. If more than one app
will ever share these accounts, set it to the registrable apex on day one.
Changing it later does not lock anyone out, because the password still opens
every vault, but it turns every enrolled passkey into dead weight.

Create the DNS records (an A record, and an AAAA record if the server has
IPv6) before starting the stack. Traefik requests its certificate on first
start and fails while the name does not resolve.

## Object storage

Create two private buckets, ideally in the region closest to the server:

- **Attachments bucket**, for example `krypta-attachments`. Application key
  restricted to this bucket with read, write, list and delete.
- **Backups bucket**, for example `krypta-backups`, preferably in a different
  region. Application key restricted to this bucket with write and list but
  not delete, so a compromised server cannot erase its own history.

On the attachments bucket set the lifecycle rule to keep only the last
version of each file, or to hide and then delete within a few days. B2 keeps
every version forever by default, and krypta's attachment cleanup deletes
objects when forms or responses are removed; against a keep-everything
lifecycle those deletes only hide the object and storage never shrinks. The
same applies to any store that versions objects, including S3 with versioning
switched on. R2 is the exception: it does not implement versioning at all, so
a delete there is final and the bucket needs no lifecycle rule for this.

The endpoint and region are shown on the bucket page and must agree, for
example `https://s3.eu-central-003.backblazeb2.com` with region
`eu-central-003`. A mismatch fails every request with a signature error.
R2 is the exception here too: its region is always `auto`, whatever the
bucket's location hint says, with the endpoint
`https://<account id>.r2.cloudflarestorage.com`.

## Email

Verify your domain with the SMTP provider and add the SPF, DKIM and DMARC
records they give you; without them verification codes land in spam. Use
port 587 with `SMTP_TLS=starttls`, or 465 with `SMTP_TLS=implicit`. Set
`MAIL_FROM` to an address on your domain. The sender name inside the quotes
is what users see.

### Running without email

Leave `SMTP_HOST` and `MAIL_FROM` blank and krypta runs without sending any
mail. Private accounts, making forms, collecting responses, passkeys,
two-factor sign-in and sharing a form by invitation link all work.

These do not:

- **Signing up with an email address.** The signup page still offers it, and
  it fails with "Something went wrong". Tell people to choose a private
  account.
- **The administrator.** The first administrator has to confirm an email
  address, so there is none, and `/admin` stays closed to everyone. Without
  one you cannot suspend an account, block a form, change instance limits or
  **close registration**: anyone who can reach the site can sign up. Restrict
  who can reach it if that matters.
- **Vault recovery** for accounts that have an email address, since it starts
  with an emailed code. Private accounts never have it: whoever loses their
  account code, and has no passkey, loses their forms.
- **Invitations by email, and emails** about new responses or a nearly used
  response allowance.

You can add mail later. Fill in the settings, set
`KRYPTA_INITIAL_ADMIN_EMAIL`, run `docker compose up -d`, and sign up with that
address to become the administrator. The private accounts made before then keep
working.

## Configure and start

```bash
git clone <repository> /srv/krypta
cd /srv/krypta/infra/docker
cp .env.example .env
chmod 600 .env
```

Edit `.env`. Every line marked REQUIRED needs a value; each is explained
in the file and in the reference below. Then:

```bash
docker compose up -d --build
```

That builds both images from this source: about five minutes for the API on a
developer laptop, longer on a small server, and it wants roughly 2 GB of free
memory to link. Later builds are much faster, because the dependency tree
compiles in its own layer keyed on `Cargo.toml` and `Cargo.lock` alone, so
changing only Rust source rebuilds your crate and nothing else: 16 seconds
against 276 for a cold build.

### Or run published images instead

Set `KRYPTA_API_IMAGE` and `KRYPTA_WEB_IMAGE` in `.env` to a published
tag, then:

```bash
docker compose pull
docker compose up -d
```

Nothing compiles, so a 1 GB server is enough. Images are built for amd64 and
arm64, and carry build provenance, so `gh attestation verify` can confirm one
came from the commit it claims.

Pin a version rather than `latest`, so an upgrade is a decision. Building from
source stays supported and always will: every question, answer and file is
encrypted in the browser, and anyone relying on that should be able to run
code they have read rather than a binary handed to them.

The web image carries no hostname. Its browser bundle calls the relative
`/api/v1`, which Traefik routes to the API on this same host, so the image
that gets built here would run unchanged on any domain. Only `SITE_URL` names
your domain, and it is read at request time, so changing it is a restart
rather than a rebuild.

## Or run it on Dokploy

Use `docker-compose.dokploy.yml` instead of `docker-compose.yml` when the
server is managed by [Dokploy](https://dokploy.com). Dokploy already runs
Traefik on ports 80 and 443 with its own Let's Encrypt setup, so the two files
cannot both run on one host: the Dokploy file drops the bundled proxy and lets
Dokploy's route to the same two containers. Postgres and Redis stay on a
private network, unreachable from other apps on that server, and the images,
healthchecks, hardening and settings are the ones described everywhere else in
this guide.

1. Create a Compose service pointing at this repository, with the compose path
   `infra/docker/docker-compose.dokploy.yml`. Do not copy `.env.example` on
   this path: every setting goes in the service's Environment tab, and the
   reference at the end of this file explains each one.
2. Read the proxy network's name on the server and set `DOKPLOY_NETWORK` to
   it:

```bash
docker network ls | grep -i dokploy
docker ps --format '{{.Names}}' | grep -i traefik
```

   The API trusts the proxy by its container name, `TRUSTED_PROXY_HOSTS`,
   which defaults to `dokploy-traefik`; set it only if the second command
   prints a different name. Leave `TRUSTED_PROXY_CIDRS` unset. Every
   application on a Dokploy server shares the proxy network, so trusting its
   subnet would let any of them send a made-up client address and walk past
   every rate limit keyed on it. A name is trusted only while it resolves to
   one container: if another container claims the same name, the API keeps
   the address it already had and logs the conflict. The Dokploy file does
   not pass `TRUSTED_PROXY_CIDRS` to the API at all, so a subnet left in the
   Environment tab by an earlier setup is ignored; delete it there to keep
   things tidy.
3. Add the domain twice in the service's Domains tab, both with HTTPS and a
   certificate:

| Service | Path | Container port |
|---|---|---|
| `api` | `/api` | 8080 |
| `web` | `/` | 3000 |

One hostname with the API under `/api` is a requirement rather than a
preference: the session cookie is `__Host-` prefixed and `SameSite=Lax`, so an
API on its own subdomain never receives it and login cannot work.

Two things to confirm on a Dokploy install, because its proxy is configured
outside this repository:

- **Client addresses reach the API.** Fail a login five times from one network
  and check that a second device still works. If everyone is refused at once,
  `TRUSTED_PROXY_HOSTS` does not name Dokploy's proxy container (the API logs
  `trusted proxy host did not resolve` or a conflict over the name), or
  Dokploy's Traefik is passing through an `X-Forwarded-For` the client
  supplied.
- **The proxy keeps no request log.** Leave "Activate Requests" off in
  Dokploy's Requests page. Switched on, it records each visitor's IP address
  beside the path, and only a form's owner and collaborators open
  `/dashboard/<form id>`. A CDN in front of the server may log the same.
- **Backups are yours to arrange.** Use Dokploy's own scheduled database
  backups. `backup.sh` is for the plain server path: it reads an `.env` beside
  it and looks for that stack, and a Dokploy install has neither. Dokploy does
  not encrypt its dumps with a key of yours, and a dump holds email addresses,
  password verifiers and two-factor secrets, so give it a private bucket that
  few people can read. An instance with no off-site copy is not backed up.

Building the API image wants roughly 2 GB of memory and several minutes, which
a small Dokploy server may not have. Setting `KRYPTA_API_IMAGE` and
`KRYPTA_WEB_IMAGE` to published tags makes the deploy a pull.

## Verify

Traefik only routes to the api and web containers once their healthchecks
pass, so right after `up -d` (whether building or pulling, and the same is
true after an upgrade) the site answers 404 for a short while. Wait for
`docker compose ps` to show both containers healthy, normally under a minute,
before concluding anything is wrong.

```bash
docker compose ps
docker compose logs traefik | grep -i acme
curl https://<DOMAIN>/api/v1/health      # expect: ok
```

Then use it as the first user, before anyone else does. Sign up at the real
domain, completing email verification if you set up mail. Create a form,
upload a header image, open the public link in a private window and submit a
response with a file attached, and confirm the object appears in the attachments bucket. Enroll a
passkey and a TOTP factor in account settings, sign out, and sign back in
with each. This exercises every external dependency once.

## The first administrator

An instance has no administrator until one is bootstrapped. Set
`KRYPTA_INITIAL_ADMIN_EMAIL` to the exact address you will sign up with,
before you sign up. This needs working mail, and a private account cannot be
an administrator. That account becomes the admin once it has registered,
verified its email, enrolled TOTP, signed out, and completed a TOTP login.
After the claim is recorded, changing or blanking the variable does not
create another admin.

The admin dashboard at `/admin` manages accounts and instance limits. It
cannot read anything: there is no readable content on the server.

A new instance puts no limit on how many responses an account may receive.
Anyone with a form's link can send them, up to 512 KiB each, and only the rate
limits slow that down, so the database can grow until the disk is full. If
people you do not know can sign up, set a monthly response limit in the admin
settings, and watch the disk either way.

## Container hardening

The compose file ships hardened, and the settings below are load-bearing
rather than decorative. If you adapt it, keep them.

Every service drops all Linux capabilities and runs with
`no-new-privileges`. Traefik gets exactly one capability back,
`NET_BIND_SERVICE`, because it binds 80 and 443. The API and Traefik both run
on a read-only root filesystem; the API can do so because the binary writes
nothing to disk. Both application images run as an unprivileged user with no
shell.

Traefik is the only service that publishes a port. Postgres and Redis sit on
an internal network with no host ports at all, so they are reachable from the
other containers and from nowhere else. Do not add a published port to either
one "temporarily" to run a query: use `docker compose exec`.

Traefik reads the Docker socket to find the containers it routes to. The mount
is read-only, but that protects only the socket file: anything that can open
the socket can still send Docker any command, so whoever took over Traefik
could take over the host. Keep the Traefik image up to date. To remove the
risk, put a socket proxy that allows only container reads between the two.

`TRUSTED_PROXY_CIDRS` must name the internal subnet, which is pinned in the
compose file for exactly this reason. Rate limits key off the client address,
and behind a proxy the connecting peer is always the proxy, so with this
unset every user shares one counter and five failed logins by anyone lock out
everyone. Never set it to `0.0.0.0/0`: every caller could then invent an
address per request and the limits would stop existing.

The stack sets `name: krypta`. Without it, a production run on a machine that
has ever run the development stack would boot on the development database,
because both declare the same volume keys.

## Backups

The database is the only thing that needs backing up. Attachments live in the
object store, which is durable and versioned on its own. Redis holds sessions
and rate-limit counters; losing it signs everyone out and nothing more.

`backup.sh` produces one encrypted `pg_dump` per run. Setup:

1. On your own machine, not the server, run `age-keygen -o krypta-backup-key.txt`.
   Store that file in your password manager. It is the only thing that can
   open a backup.
2. Put the public key (the `age1...` line) in `.env` as
   `BACKUP_AGE_RECIPIENT`, and fill in the five `BACKUP_S3_*` values for the
   backups bucket.
3. Run `./backup.sh` once by hand and confirm the file appears in the bucket.
4. Schedule it:

   ```bash
   sudo crontab -e
   17 3 * * * cd /srv/krypta/infra/docker && ./backup.sh >> /var/log/krypta-backup.log 2>&1
   ```

Without `BACKUP_S3_BUCKET` the script keeps dumps on the server only and says
so on every run. That protects against a bad migration, not against losing
the machine.

**Restore**, onto a stopped stack with an empty database volume:

```bash
aws --endpoint-url "$BACKUP_S3_ENDPOINT" s3 cp "s3://$BACKUP_S3_BUCKET/postgres-<stamp>.dump.age" .
docker compose up -d postgres redis
age -d -i krypta-backup-key.txt postgres-<stamp>.dump.age \
    | docker compose exec -T postgres \
        pg_restore -U krypta -d krypta --clean --if-exists --single-transaction
```

The dump goes straight from `age` into the database, so it is never on the
server's disk unencrypted, and one that turns out to be cut short changes
nothing. Remove `krypta-backup-key.txt` from the server afterwards.

**A restore undoes everything after the dump, including revocations.** A
collaborator removed since then is a member again, a revoked invitation can be
accepted again, a suspended or deleted account is back, and a password,
vault recovery code, account code or passkey changed since then works as it did
before. A form an administrator blocked since then is open again. An account
made private since then has its email address, password and recovery code
back, so the address is on the server again. On
an instance that bills, a cancellation Stripe reported after the dump is
undone too, and Stripe will not send it again. Before reopening the stack,
sign everyone out and void the invitations that were open at the dump:

```bash
docker compose exec -T redis redis-cli FLUSHALL
docker compose exec -T postgres \
    psql -U krypta -d krypta -c "UPDATE form_invitations
        SET status = 'revoked', token_hash = NULL, updated_at = now()
        WHERE status IN ('sending', 'pending')"
docker compose up -d
```

Flushing Redis signs everyone out and forgets known browsers and rate-limit
counters, and nothing else. Owners re-send any invitation still wanted. Then
tell users the instance was restored to the dump's time: owners should check
their collaborators, and anyone who changed a password, a vault recovery code
an account code or a passkey since then should change it again. Someone who
replaced an account code has to sign in with the old one. Someone who made
their account private signs in with the old password and has to do it again,
and since they may have done it for their safety, tell them first. Block again
any form you had blocked. On a billing instance, compare subscriptions with
the Stripe dashboard, because a plan cancelled since the dump is active again.

Attachments are not in the dump. A file uploaded after it stays in the bucket
with nothing pointing at it, and a file deleted after it is gone even though
its row is back, so that download fails. Rehearse all of this once with your
first backup.

## Uptime

Point an external monitor at `https://<DOMAIN>/api/v1/health` with a one
minute interval and an alert to your phone. It must run somewhere other than
this server, or it cannot tell you the server is down. `/health` without the
`/api/v1` prefix is not reachable through the proxy.

## Upgrades

Up to 0.2.0 the production files were `docker-compose.prod.yml` and
`.env.prod`. Coming from there, rename your settings once after pulling,
`mv .env.prod .env`, and drop `--env-file` and `-f` from your commands. The
project name is unchanged, so the same volumes and data are used.

```bash
cd /srv/krypta && git pull
cd infra/docker && ./backup.sh
docker compose up -d --build
```

Up to 0.3.0 Traefik kept an access log and Redis held visitors' IP addresses.
Both stop with the next release, but the old copies need removing once.
Recreating the Traefik container applies the new settings and deletes its old
log:

```bash
docker compose up -d --force-recreate traefik
```

A day later, when the old counters have expired, rewrite Redis's file:

```bash
docker compose exec redis redis-cli BGREWRITEAOF
```

The same release changes how a form's keys are stored, and **a form made with
0.3.0 or earlier no longer opens for anyone**, its owner and the people it was
shared with included. Its link goes on working, so people could still send
answers that nobody can read. Before upgrading, ask everyone with an account
to export the responses they need, copy their questions and turn off
responses. Afterwards they make their forms again, share them
again, and delete the old ones from the dashboard. Reload any krypta page that
was open during the upgrade. The command-line client has to be updated too: an
older one cannot create a form.

If you ship container logs or server snapshots elsewhere, remove the old ones
there too.

Database migrations run automatically when the API starts. Take the backup
first for any release that includes one. Changing `DOMAIN` needs this same
rebuild, because the web app inlines the API address at build time.

### Going back to 0.3.0

The release after 0.3.0 adds accounts that have no email address (migration 37)
and refuses to use a deleted form's id again (migration 38). It also replaces
every account's sharing key (migration 39). 0.3.0 refuses to start on a
database that has these. The script below undoes them. A form made with the
new release does not open in 0.3.0. One made before opens again for whoever
made it, who can remove the people it was shared with and invite them again. If
it had been transferred, only the backup you took before upgrading brings back
its current owner's access.

The script works only until one of the new features has been used: it stops, changing nothing, if a private account, an invitation link, a member who
joined through one, or an audit record of a blocked form exists. Past that
point, keep the new release and turn off new private accounts instead, or
restore the backup you took before upgrading, which loses everything since.

Take a backup and stop the API first, so nothing is written meanwhile:

```bash
cd /srv/krypta/infra/docker && ./backup.sh
docker compose stop api
docker compose exec -T postgres psql -v ON_ERROR_STOP=1 -U krypta -d krypta <<'SQL'
BEGIN;

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM users WHERE code_hash IS NOT NULL)
        OR EXISTS (SELECT 1 FROM account_key_wrappers WHERE method = 'account_code')
    THEN
        RAISE EXCEPTION 'A private account exists, so migration 37 cannot be undone';
    END IF;
    IF EXISTS (SELECT 1 FROM form_invitations WHERE kind = 'link')
        OR EXISTS (SELECT 1 FROM form_members WHERE accept_tag IS NOT NULL)
    THEN
        RAISE EXCEPTION 'An invitation link has been used, so migration 37 cannot be undone';
    END IF;
    IF EXISTS (SELECT 1 FROM forms WHERE blocked_at IS NOT NULL)
        OR EXISTS (
            SELECT 1 FROM admin_audit_events
            WHERE action IN ('form_blocked', 'form_unblocked')
        )
    THEN
        RAISE EXCEPTION 'A form has been blocked, so migration 37 cannot be undone';
    END IF;
END
$$;

ALTER TABLE users
    DROP CONSTRAINT users_one_account_type,
    DROP COLUMN code_hash,
    ALTER COLUMN email SET NOT NULL,
    ALTER COLUMN password_hash SET NOT NULL,
    ALTER COLUMN email_verified_at SET NOT NULL;

ALTER TABLE account_key_wrappers
    DROP CONSTRAINT account_key_wrappers_method_check,
    ADD CONSTRAINT account_key_wrappers_method_check
        CHECK (method IN ('password', 'recovery_code', 'passkey'));

ALTER TABLE instance_settings
    DROP COLUMN code_accounts_enabled,
    DROP COLUMN pow_difficulty;

ALTER TABLE form_invitations
    DROP CONSTRAINT form_invitations_kind_shape,
    DROP COLUMN kind,
    DROP COLUMN link_nonce,
    ALTER COLUMN invited_email SET NOT NULL;

ALTER TABLE form_members
    DROP CONSTRAINT form_members_link_acceptance_shape,
    DROP COLUMN link_nonce,
    DROP COLUMN accept_tag;

ALTER TABLE forms DROP COLUMN blocked_at;

ALTER TABLE admin_audit_events
    DROP CONSTRAINT admin_audit_events_action_check,
    ADD CONSTRAINT admin_audit_events_action_check CHECK (
        action IN (
            'settings_updated',
            'account_suspended',
            'account_reactivated',
            'form_transferred',
            'account_deletion_started',
            'account_deleted'
        )
    );

DROP TRIGGER forms_remember_used_id ON forms;
DROP TRIGGER forms_refuse_used_id ON forms;
DROP FUNCTION remember_used_form_id();
DROP FUNCTION refuse_used_form_id();
DROP TABLE used_form_ids;

-- 0.3.0 cannot open the new sharing keys. Accounts make new ones when unlocked.
ALTER TABLE users DROP CONSTRAINT users_sharing_key_complete;
UPDATE users
SET sharing_public_key = NULL, wrapped_sharing_private_key = NULL,
    sharing_key_version = NULL, sharing_key_created_at = NULL;
ALTER TABLE users ADD CONSTRAINT users_sharing_key_complete CHECK (
    (sharing_public_key IS NULL AND wrapped_sharing_private_key IS NULL
        AND sharing_key_version IS NULL AND sharing_key_created_at IS NULL)
    OR
    (sharing_public_key IS NOT NULL AND wrapped_sharing_private_key IS NOT NULL
        AND sharing_key_version = 1 AND sharing_key_created_at IS NOT NULL)
);

DELETE FROM _sqlx_migrations WHERE version IN (37, 38, 39);

COMMIT;
SQL
```

Then check out the 0.3.0 tag, or set your image tags back to it, and run
`docker compose up -d --build`.

## Billing

Billing is for a hosted instance that charges for a pro plan. It is off
unless all five `STRIPE_*` variables are set; with any of them blank, no
billing route exists, no call to Stripe is ever made, and account limits come
from the instance defaults the admin dashboard controls. A self-hosted
instance leaves them blank. To enable it, create the two prices in Stripe,
point a webhook at `https://<DOMAIN>/api/v1/billing/webhook`, and set the
`plans.stripe_price_id_monthly` and `plans.stripe_price_id_yearly` columns
for the `pro` row in the database to the same price IDs.

If someone pays while their account is being deleted, the API cancels the
subscription and logs a warning that begins `cancelled a subscription whose
account is deleted`. It does not refund: do that in the Stripe dashboard,
using the subscription id in the log line.

## Privacy policy and terms

`/privacy` and `/terms` are served only when this instance says who runs it.
Set `LEGAL_ENTITY` and `LEGAL_CONTACT_EMAIL` in `.env` and both pages
appear, with links in the footer beside Security. Leave either blank and both
return 404 and nothing links to them.

This is a gate rather than an oversight. Those pages are promises made by a
named operator to their own users, so an instance that has not named one
publishes nothing rather than a policy naming somebody else. `/security`
describes the software instead of making promises, so it is always served.

Read both pages before you point anyone at them. The parts describing what is
stored and what cannot be read are drawn from what the code actually does, and
they are the bulk of the text. The parts that are yours to check are the
company details, the retention periods you actually keep to, whether you offer
paid plans at all, and anything your own lawyer wants said. The terms name no
governing law, which is a clause to add with advice rather than one to guess
at. They are a starting point written against this software, not legal
advice.

## Settings reference

Required settings:

| Setting | Meaning |
|---|---|
| `DOMAIN` | The public hostname. Also the TLS certificate name and the web app's API address. |
| `ACME_EMAIL` | Where Let's Encrypt sends certificate expiry and problem notices. |
| `POSTGRES_PASSWORD` | Database password, generated once. `openssl rand -hex 32`. Hex, not base64: it is placed inside the database URL, where a `/` or `+` breaks it. |
| `S3_ENDPOINT`, `S3_REGION`, `S3_BUCKET`, `S3_ACCESS_KEY`, `S3_SECRET_KEY` | The attachments bucket. Endpoint and region must agree. |

Optional settings:

| Setting | Meaning |
|---|---|
| `WEBAUTHN_RP_ID` | Passkey relying-party ID. Defaults to `DOMAIN`. Permanent; see "Choosing the hostname". |
| `SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASSWORD`, `SMTP_TLS`, `MAIL_FROM` | The mail relay. `SMTP_TLS` is `starttls` (587) or `implicit` (465). Blank turns mail off; see "Running without email". |
| `KRYPTA_INITIAL_ADMIN_EMAIL` | Bootstraps the first administrator; see above. |
| `STRIPE_*` | Billing, all five or none; see above. |
| `BACKUP_AGE_RECIPIENT`, `BACKUP_DIR`, `BACKUP_KEEP_DAYS`, `BACKUP_S3_*` | Used by `backup.sh` only; see "Backups". |

### Tuning

Every setting below has a default that suits a public instance, and a blank
value in `.env` means "use the default". Rate limits count per client
address as seen through Traefik, so people behind one office or carrier
address share a bucket; that is the reason to raise one, and a spam problem
the reason to lower one.

| Setting | Default | What it limits |
|---|---|---|
| `REGISTER_RATE_LIMIT_PER_HOUR` | 5 | Signups started per address per hour. |
| `REGISTER_EMAIL_RATE_LIMIT_PER_HOUR` | 5 | Signups started per email address per hour. |
| `LOGIN_RATE_LIMIT_PER_MINUTE` | 5 | Password attempts per address and email per minute. One address also gets ten times this across all emails. |
| `LOGIN_EMAIL_RATE_LIMIT_PER_HOUR` | 30 | Password attempts per email per hour, from every address together. A browser that has signed in to the account before gets its own allowance of the same size, so someone using up the shared one cannot lock the owner out of their own browsers. |
| `VERIFY_RATE_LIMIT_PER_MINUTE` | 10 | Email-code checks per address per minute. |
| `VERIFY_CODE_TTL_SECONDS` | 900 | How long a signup verification code stays valid. |
| `VERIFY_MAX_ATTEMPTS` | 5 | Wrong codes before a pending signup is discarded. |
| `RESEND_COOLDOWN_SECONDS` | 60 | Minimum gap between "resend code" requests. |
| `PASSKEY_RATE_LIMIT_PER_MINUTE` | 10 | Passkey login requests per address per minute. A login is two requests. |
| `RECOVER_START_RATE_LIMIT_PER_HOUR` | 5 | Vault recoveries started per address per hour. Each one sends an email. |
| `RECOVER_VERIFY_RATE_LIMIT_PER_MINUTE` | 5 | Recovery code checks per address per minute. |
| `RECOVER_MAX_ATTEMPTS` | 5 | Wrong emailed codes before a pending recovery is destroyed. |
| `INVITE_RATE_LIMIT_PER_HOUR` | 20 | Collaboration invitations made per account per hour, by email or as a link. |
| `INVITE_RATE_LIMIT_PER_DAY` | 100 | The same, per day. |
| `INVITE_RECIPIENT_RATE_LIMIT_PER_HOUR` | 3 | Invitation emails to one recipient per hour, across all forms and senders. |
| `INVITE_CONTINUATION_RATE_LIMIT_PER_HOUR` | 30 | Emailed invitations opened per IP per hour, and invitation links previewed or accepted per account per hour. |
| `RESPONSE_NOTIFY_COOLDOWN_SECONDS` | 3600 | Quiet period per collaborator after a "new responses" email. |
| `RESPONSE_NOTIFY_SWEEP_INTERVAL_SECONDS` | 30 | How often pending notifications are checked. |
| `S3_OPERATION_TIMEOUT_SECONDS` | 30 | Deadline for one object store operation. |
| `ATTACHMENT_UPLOAD_STALE_SECONDS` | 120 | When an unfinished upload is considered abandoned. Must exceed the timeout above. |
| `ATTACHMENT_CLEANUP_INTERVAL_SECONDS` | 60 | How often abandoned uploads and deleted objects are swept. |

Settings that exist in the API but are fixed by the compose file and not
exposed: `DATABASE_URL`, `REDIS_URL`, `PORT`, `WEB_BASE_URL`,
`WEBAUTHN_ORIGIN` (all derived from `DOMAIN` and the internal network),
`TRUSTED_PROXY_CIDRS` (pinned to the internal subnet so rate limits see the
real client address), and `CORS_ALLOWED_ORIGINS` (unneeded when the web app
and API share one origin).

## Troubleshooting

- **Traefik logs `Error response from daemon` and no routes appear.** The
  Docker Engine is newer than the Traefik image's client. The compose file
  pins a Traefik release that works with Docker Engine 29; do not roll it
  back to 3.3 or earlier.
- **No certificate.** Check that `DOMAIN` resolves to this server from the
  internet and that port 443 is open; Traefik uses the TLS-ALPN challenge and
  needs nothing else. Let's Encrypt refuses names that are not public.
- **Signup says the code was sent but nothing arrives.** Check the API log for
  the SMTP error, then the provider's activity log. Most often the sending
  domain is not verified with the provider.
- **Everyone is rate limited at once.** The API is seeing the proxy's address
  instead of the client's. `TRUSTED_PROXY_CIDRS` must match the network's
  subnet in the compose file; both are `172.28.0.0/24` as shipped. Under
  Dokploy it is `TRUSTED_PROXY_HOSTS` instead, as described there.
- **Attachment uploads fail with a signature error.** `S3_REGION` does not
  match the bucket's region, or the endpoint is from a different region. On
  R2 the value is always `auto`, not the bucket's location.
