import { REPOSITORY_URL } from "../repository"
import type { DocsDoc } from "./types"

/*
 * Running krypta yourself, in English. The source of truth is the operator's
 * guide, infra/docker/README.md: change it first, then this and the Arabic
 * (self-hosting-ar.ts) together. These pages may say less than the guide,
 * never something else.
 */
const REPO = REPOSITORY_URL
const GUIDE = `${REPO}/blob/main/infra/docker/README.md`

export const START_EN: DocsDoc = {
  title: "Before you start",
  description:
    "What a krypta server needs, and the choices to make before the first user signs up.",
  lead: "krypta runs as one Docker Compose stack on one Linux server: the API, the web app and Postgres, plus Redis, on a private network, with Traefik in front terminating TLS for one hostname. Encrypted attachments go to an external object store. Nothing in the stack can read user content: every form, response and file is encrypted in the browser before it is sent.",
  sections: [
    {
      title: "What you need",
      blocks: [
        {
          kind: "list",
          items: [
            "**A server.** 2 vCPUs, 4 GB of memory and 40 GB of disk on Ubuntu 24.04 or Debian 12 is enough to start. Install Docker Engine with the compose plugin from Docker's own repository, plus `age` and the AWS CLI for backups. Allow only ports 22, 80 and 443 through the firewall, use SSH keys, and turn on unattended security upgrades.",
            "**A domain** whose DNS you can edit.",
            "**An S3-compatible object store.** Backblaze B2 is the reference; Cloudflare R2, Hetzner Object Storage and AWS S3 also work.",
            "**An SMTP provider** for transactional mail, such as Postmark, Resend, Amazon SES or Mailgun. Signup, invitations, recovery and notifications all go by email, so without one the only accounts people can create are private ones, which have no email address.",
          ],
        },
      ],
    },
    {
      title: "Choose the hostname",
      blocks: [
        {
          kind: "text",
          text: "Decide this before the first user signs up, because two settings derived from it are permanent.",
        },
        {
          kind: "text",
          text: "`DOMAIN` is the hostname people visit, such as `getkrypta.com` or `forms.getkrypta.com`. It can change later, at the cost of a rebuild and a redirect.",
        },
        {
          kind: "text",
          text: "`WEBAUTHN_RP_ID` is the passkey relying-party ID, and a passkey is bound to it for good. A credential enrolled against `getkrypta.com` works from `getkrypta.com` and any of its subdomains, while one enrolled against `forms.getkrypta.com` works only there. The scope can be narrowed later, never widened, so if more than one app will ever share these accounts, set it to the registrable apex on day one.",
        },
        {
          kind: "note",
          text: "Changing `WEBAUTHN_RP_ID` later locks nobody out, because the password still opens every vault, but it turns every enrolled passkey into dead weight.",
        },
        {
          kind: "text",
          text: "Create the DNS records (an A record, and an AAAA record if the server has IPv6) before starting the stack. Traefik requests its certificate on first start and fails while the name does not resolve.",
        },
      ],
    },
    {
      title: "Object storage",
      blocks: [
        {
          kind: "text",
          text: "Create two private buckets, ideally in the region closest to the server:",
        },
        {
          kind: "list",
          items: [
            "**An attachments bucket**, such as `krypta-attachments`, with an application key restricted to it for read, write, list and delete.",
            "**A backups bucket**, such as `krypta-backups`, preferably in a different region, with a key that can write and list but not delete, so a compromised server cannot erase its own history.",
          ],
        },
        {
          kind: "text",
          text: "On the attachments bucket, set the lifecycle rule to keep only the last version of each file, or to hide and then delete within a few days. A store that keeps every version (B2 by default, or S3 with versioning on) turns krypta's deletes into hidden copies, and storage never shrinks. R2 has no versioning, so a delete there is already final.",
        },
        {
          kind: "text",
          text: "The endpoint and region are shown on the bucket page and must agree, for example `https://s3.eu-central-003.backblazeb2.com` with the region `eu-central-003`; a mismatch fails every request with a signature error. On R2 the region is always `auto`, with the endpoint `https://<account id>.r2.cloudflarestorage.com`.",
        },
      ],
    },
    {
      title: "Email",
      blocks: [
        {
          kind: "text",
          text: "Verify your domain with the SMTP provider and add the SPF, DKIM and DMARC records it gives you; without them, verification codes land in spam. Use port 587 with `SMTP_TLS=starttls`, or 465 with `SMTP_TLS=implicit`. Set `MAIL_FROM` to an address on your domain; the name inside the quotes is what users see.",
        },
      ],
    },
  ],
}

export const INSTALL_EN: DocsDoc = {
  title: "Install",
  description:
    "Configure the stack, start it from source or from published images, and check that it works.",
  lead: "Configure one settings file, start the stack, and check it from the outside. Then claim the instance as its first administrator before anyone else signs up.",
  sections: [
    {
      title: "Configure",
      blocks: [
        {
          kind: "code",
          code: `git clone ${REPO} /srv/krypta\ncd /srv/krypta/infra/docker\ncp .env.example .env\nchmod 600 .env`,
        },
        {
          kind: "text",
          text: "Edit `.env`. Every line marked REQUIRED needs a value, and each is explained in the file and in the [settings reference](/docs/self-hosting/reference).",
        },
      ],
    },
    {
      title: "Start from source",
      blocks: [
        { kind: "code", code: "docker compose up -d --build" },
        {
          kind: "text",
          text: "This builds both images from the source you just read. The first build takes several minutes and wants roughly 2 GB of free memory to link the API; later builds are much faster, because the dependencies compile in a layer of their own.",
        },
      ],
    },
    {
      title: "Or run published images",
      blocks: [
        {
          kind: "text",
          text: "Set `KRYPTA_API_IMAGE` and `KRYPTA_WEB_IMAGE` in `.env` to a published tag, then:",
        },
        { kind: "code", code: "docker compose pull\ndocker compose up -d" },
        {
          kind: "text",
          text: "Nothing compiles, so a server with 1 GB of memory is enough. Images are built for amd64 and arm64 and carry build provenance, so `gh attestation verify` can confirm one came from the commit it claims. Pin a version rather than `latest`, so an upgrade is a decision.",
        },
        {
          kind: "note",
          text: "Building from source stays supported for good: every question, answer and file is encrypted in the browser, and anyone relying on that should be able to run code they have read rather than a binary handed to them.",
        },
      ],
    },
    {
      title: "Or run it on Dokploy",
      blocks: [
        {
          kind: "text",
          text: "On a server managed by [Dokploy](https://dokploy.com), use `docker-compose.dokploy.yml` instead of `docker-compose.yml`. Dokploy already runs Traefik on ports 80 and 443, so this file leaves the bundled proxy out and lets Dokploy's route to the same two containers.",
        },
        {
          kind: "steps",
          items: [
            {
              text: "Create a Compose service pointing at this repository, with the compose path `infra/docker/docker-compose.dokploy.yml`. Every setting goes in the service's Environment tab rather than in a copied `.env.example`.",
            },
            {
              text: "Find the proxy network's name on the server and set `DOKPLOY_NETWORK` to it. The API trusts the proxy by its container name, `TRUSTED_PROXY_HOSTS`, which defaults to `dokploy-traefik`; set it only if the second command prints another name, and leave `TRUSTED_PROXY_CIDRS` unset.",
              code: "docker network ls | grep -i dokploy\ndocker ps --format '{{.Names}}' | grep -i traefik",
            },
            {
              text: "Add the domain twice in the service's Domains tab, both with HTTPS and a certificate: the `api` service on the path `/api` and port 8080, and the `web` service on `/` and port 3000.",
            },
          ],
        },
        {
          kind: "note",
          text: "One hostname, with the API under `/api`, is a requirement: the session cookie is `__Host-` prefixed and `SameSite=Lax`, so an API on its own subdomain never receives it and login cannot work.",
        },
        {
          kind: "text",
          text: "Then confirm that client addresses reach the API: fail a login five times from one network and check that a second device still works. If everyone is refused at once, `TRUSTED_PROXY_HOSTS` does not name Dokploy's proxy container. Backups are yours to arrange, with Dokploy's own scheduled backups to a private bucket; `backup.sh` works only with the plain server setup. A small Dokploy server may not have the memory to build the API, and published images make the deploy a pull.",
        },
      ],
    },
    {
      title: "Check that it works",
      blocks: [
        {
          kind: "text",
          text: "Traefik routes to the API and the web app only once their health checks pass, so for a short while after starting the site answers 404. Wait for `docker compose ps` to show both healthy, normally within a minute.",
        },
        {
          kind: "code",
          code: "docker compose ps\ndocker compose logs traefik | grep -i acme\ncurl https://<DOMAIN>/api/v1/health      # expect: ok",
        },
        {
          kind: "text",
          text: "Then use it as the first user, before anyone else does: sign up at the real domain and verify your email, create a form, upload a header image, open the public link in a private window, submit a response with a file attached, and confirm the object appears in the attachments bucket. Enrol a passkey and a TOTP factor in account settings, sign out, and sign back in with each. That exercises every external dependency once.",
        },
      ],
    },
    {
      title: "The first administrator",
      blocks: [
        {
          kind: "text",
          text: "An instance has no administrator until one is claimed. Set `KRYPTA_INITIAL_ADMIN_EMAIL` to the exact address you will sign up with, before the first start. That account becomes the administrator once it has registered, verified its email, enrolled TOTP, signed out and signed in again with TOTP. After that, changing or clearing the setting creates no other administrator.",
        },
        {
          kind: "text",
          text: "The admin dashboard at `/admin` manages accounts and instance limits. It cannot read anything, because there is nothing readable on the server.",
        },
      ],
    },
  ],
}

export const OPERATE_EN: DocsDoc = {
  title: "Operate",
  description:
    "Hardening, backups and restores, uptime, upgrades, billing and the legal pages of a running instance.",
  lead: "What keeps a running instance safe and recoverable. The compose file ships most of it already; the rest is a backup schedule, a monitor and a habit for upgrades.",
  sections: [
    {
      title: "Container hardening",
      blocks: [
        {
          kind: "text",
          text: "The compose file ships hardened, and these settings are load-bearing. If you adapt it, keep them:",
        },
        {
          kind: "list",
          items: [
            "Every service drops all Linux capabilities and runs with `no-new-privileges`. Traefik gets exactly one back, `NET_BIND_SERVICE`, to bind ports 80 and 443.",
            "The API and Traefik run on a read-only root filesystem, and both application images run as an unprivileged user with no shell.",
            "Traefik is the only service that publishes a port. Postgres and Redis have no host ports at all; to run a query, use `docker compose exec` rather than publishing one.",
            "Traefik reads the Docker socket to find its containers. The mount is read-only, but that does not limit what can be asked of Docker through it, so whoever took over Traefik could take over the host. Keep its image up to date, or put a socket proxy that allows only container reads between the two.",
            "`TRUSTED_PROXY_CIDRS` names the internal subnet pinned in the compose file, and should stay as shipped. Rate limits key off the client address: left unset, everyone shares one counter, so five failed logins by anyone lock out everyone, and set to `0.0.0.0/0`, every caller could invent an address.",
            "The stack is named `krypta`, so a production run never boots on a development database that declares the same volumes.",
          ],
        },
      ],
    },
    {
      title: "Backups",
      blocks: [
        {
          kind: "text",
          text: "The database is the only thing that needs backing up. Attachments live in the object store, which is durable on its own, and Redis holds sessions and rate-limit counters: losing it signs everyone out and nothing more. `backup.sh` writes one encrypted `pg_dump` per run.",
        },
        {
          kind: "steps",
          items: [
            {
              text: "On your own machine, not the server, create the key. Keep the file in your password manager: it is the only thing that can open a backup.",
              code: "age-keygen -o krypta-backup-key.txt",
            },
            {
              text: "Put the public key (the line starting `age1`) in `.env` as `BACKUP_AGE_RECIPIENT`, and fill in the five `BACKUP_S3_*` values for the backups bucket.",
            },
            {
              text: "Run `./backup.sh` once by hand and confirm the file appears in the bucket.",
            },
            {
              text: "Schedule it nightly:",
              code: "sudo crontab -e\n17 3 * * * cd /srv/krypta/infra/docker && ./backup.sh >> /var/log/krypta-backup.log 2>&1",
            },
          ],
        },
        {
          kind: "note",
          text: "Without `BACKUP_S3_BUCKET` the script keeps dumps on the server only, and says so on every run. That protects against a bad migration, not against losing the machine.",
        },
      ],
    },
    {
      title: "Restore",
      blocks: [
        {
          kind: "text",
          text: "Onto a stopped stack with an empty database volume:",
        },
        {
          kind: "code",
          code: 'aws --endpoint-url "$BACKUP_S3_ENDPOINT" s3 cp "s3://$BACKUP_S3_BUCKET/postgres-<stamp>.dump.age" .\ndocker compose up -d postgres redis\nage -d -i krypta-backup-key.txt postgres-<stamp>.dump.age \\\n    | docker compose exec -T postgres \\\n        pg_restore -U krypta -d krypta --clean --if-exists --single-transaction',
        },
        {
          kind: "note",
          text: "**A restore undoes everything after the dump, revocations included.** A removed collaborator is a member again, a revoked invitation can be accepted again, a suspended or deleted account is back, and a password, recovery code, account code or passkey changed since then works as it did before. A form an administrator blocked is open again, and an account made private has its email address and password back.",
        },
        {
          kind: "text",
          text: "So before reopening the stack, sign everyone out and void the invitations that were open at the dump:",
        },
        {
          kind: "code",
          code: "docker compose exec -T redis redis-cli FLUSHALL\ndocker compose exec -T postgres \\\n    psql -U krypta -d krypta -c \"UPDATE form_invitations\n        SET status = 'revoked', token_hash = NULL, updated_at = now()\n        WHERE status IN ('sending', 'pending')\"\ndocker compose up -d",
        },
        {
          kind: "text",
          text: "Then tell users the instance was restored to the dump's time: owners should check their collaborators and re-send invitations they still want, and anyone who changed a password, recovery code, account code or passkey since should change it again. Someone who replaced an account code signs in with the old one. Someone who made their account private signs in with the old password and has to do it again; tell them first, because it may be a matter of safety. Block again any form you had blocked. On an instance that bills, compare subscriptions with the Stripe dashboard, because a plan cancelled since is active again. Attachments are not in the dump, so a file deleted after it no longer downloads. Rehearse all of this once with your first backup.",
        },
      ],
    },
    {
      title: "Uptime",
      blocks: [
        {
          kind: "text",
          text: "Point an external monitor at `https://<DOMAIN>/api/v1/health` every minute, with an alert to your phone. It has to run somewhere other than this server, or it cannot tell you the server is down. `/health` without the `/api/v1` prefix is not reachable through the proxy.",
        },
      ],
    },
    {
      title: "Upgrades",
      blocks: [
        {
          kind: "code",
          code: "cd /srv/krypta && git pull\ncd infra/docker && ./backup.sh\ndocker compose up -d --build",
        },
        {
          kind: "text",
          text: "Database migrations run automatically when the API starts, so take the backup first for any release that includes one. Changing `DOMAIN` needs the same rebuild. Coming from 0.2.0 or earlier, rename the settings file once with `mv .env.prod .env` and drop `--env-file` and `-f` from your commands; the data stays where it was.",
        },
      ],
    },
    {
      title: "Billing",
      blocks: [
        {
          kind: "text",
          text: "Billing is for a hosted instance that charges for the pro plan, and it is off unless all five `STRIPE_*` settings are set. With any of them blank, no billing route exists, no call to Stripe is made, and account limits come from the defaults in the admin dashboard. A self-hosted instance leaves them blank.",
        },
      ],
    },
    {
      title: "Privacy policy and terms",
      blocks: [
        {
          kind: "text",
          text: "`/privacy` and `/terms` are served only when the instance says who runs it. Set `LEGAL_ENTITY` and `LEGAL_CONTACT_EMAIL` and both pages appear, linked from the footer; leave either blank and both return 404. They are promises made by a named operator to their own users, so an instance that has named nobody publishes none. `/security` describes the software rather than making promises, so it is always served.",
        },
        {
          kind: "text",
          text: "Read both pages before pointing anyone at them. What they say about storage and what cannot be read is drawn from the code; the company details, the retention you keep to, whether you charge, and the governing law are yours to check with your own advice.",
        },
      ],
    },
  ],
}

export const REFERENCE_EN: DocsDoc = {
  title: "Settings and troubleshooting",
  description:
    "Every setting in .env, the defaults that tune rate limits and timing, and fixes for the common failures.",
  lead: `Every setting lives in \`infra/docker/.env\`, and the template beside it explains each one. The full operator's guide is in the [repository](${GUIDE}).`,
  sections: [
    {
      title: "Required settings",
      blocks: [
        {
          kind: "table",
          head: ["Setting", "Meaning"],
          rows: [
            [
              "`DOMAIN`",
              "The public hostname, also the certificate name and the web app's API address.",
            ],
            [
              "`ACME_EMAIL`",
              "Where Let's Encrypt sends expiry and problem notices.",
            ],
            [
              "`POSTGRES_PASSWORD`",
              "The database password, generated once with `openssl rand -hex 32`. Hex rather than base64, because it sits inside the database URL.",
            ],
            [
              "`S3_ENDPOINT`, `S3_REGION`, `S3_BUCKET`, `S3_ACCESS_KEY`, `S3_SECRET_KEY`",
              "The attachments bucket. The endpoint and region must agree.",
            ],
            [
              "`SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASSWORD`, `SMTP_TLS`, `MAIL_FROM`",
              "The mail relay. `SMTP_TLS` is `starttls` (587) or `implicit` (465).",
            ],
          ],
        },
      ],
    },
    {
      title: "Optional settings",
      blocks: [
        {
          kind: "table",
          head: ["Setting", "Meaning"],
          rows: [
            [
              "`WEBAUTHN_RP_ID`",
              "The passkey relying-party ID, `DOMAIN` by default. Permanent: see [choosing the hostname](/docs/self-hosting).",
            ],
            [
              "`KRYPTA_INITIAL_ADMIN_EMAIL`",
              "Claims the first administrator: see [the first administrator](/docs/self-hosting/install).",
            ],
            ["`STRIPE_*`", "Billing: all five, or none."],
            [
              "`BACKUP_AGE_RECIPIENT`, `BACKUP_DIR`, `BACKUP_KEEP_DAYS`, `BACKUP_S3_*`",
              "Used by `backup.sh` only: see [backups](/docs/self-hosting/operate).",
            ],
          ],
        },
      ],
    },
    {
      title: "Tuning",
      blocks: [
        {
          kind: "text",
          text: "Every setting below has a default that suits a public instance, and a blank value means the default. Rate limits count per client address as seen through the proxy, so people behind one office or carrier address share a bucket: that is the reason to raise one, and a spam problem the reason to lower one.",
        },
        {
          kind: "table",
          head: ["Setting", "Default", "What it limits"],
          rows: [
            [
              "`REGISTER_RATE_LIMIT_PER_HOUR`",
              "5",
              "Signups started per address per hour.",
            ],
            [
              "`REGISTER_EMAIL_RATE_LIMIT_PER_HOUR`",
              "5",
              "Signups started per email address per hour.",
            ],
            [
              "`LOGIN_RATE_LIMIT_PER_MINUTE`",
              "5",
              "Password attempts per address and email per minute.",
            ],
            [
              "`LOGIN_EMAIL_RATE_LIMIT_PER_HOUR`",
              "30",
              "Password attempts per email per hour, from every address together. A browser that has signed in before gets its own allowance.",
            ],
            [
              "`VERIFY_RATE_LIMIT_PER_MINUTE`",
              "10",
              "Email code checks per address per minute.",
            ],
            [
              "`VERIFY_CODE_TTL_SECONDS`",
              "900",
              "How long a signup verification code stays valid.",
            ],
            [
              "`VERIFY_MAX_ATTEMPTS`",
              "5",
              "Wrong codes before a pending signup is discarded.",
            ],
            [
              "`RESEND_COOLDOWN_SECONDS`",
              "60",
              "The shortest gap between two requests to resend a code.",
            ],
            [
              "`PASSKEY_RATE_LIMIT_PER_MINUTE`",
              "10",
              "Passkey sign-in requests per address per minute. One sign-in is two requests.",
            ],
            [
              "`RECOVER_START_RATE_LIMIT_PER_HOUR`",
              "5",
              "Vault recoveries started per address per hour.",
            ],
            [
              "`RECOVER_VERIFY_RATE_LIMIT_PER_MINUTE`",
              "5",
              "Recovery code checks per address per minute.",
            ],
            [
              "`RECOVER_MAX_ATTEMPTS`",
              "5",
              "Wrong emailed codes before a pending recovery is destroyed.",
            ],
            [
              "`INVITE_RATE_LIMIT_PER_HOUR`",
              "20",
              "Invitations sent per account per hour.",
            ],
            [
              "`INVITE_RATE_LIMIT_PER_DAY`",
              "100",
              "Invitations sent per account per day.",
            ],
            [
              "`INVITE_RECIPIENT_RATE_LIMIT_PER_HOUR`",
              "3",
              "Invitations to one recipient address per hour.",
            ],
            [
              "`INVITE_CONTINUATION_RATE_LIMIT_PER_HOUR`",
              "30",
              "Invitation links redeemed per address per hour.",
            ],
            [
              "`RESPONSE_NOTIFY_COOLDOWN_SECONDS`",
              "3600",
              "Quiet period for a collaborator after a new responses email.",
            ],
            [
              "`RESPONSE_NOTIFY_SWEEP_INTERVAL_SECONDS`",
              "30",
              "How often pending notifications are checked.",
            ],
            [
              "`S3_OPERATION_TIMEOUT_SECONDS`",
              "30",
              "The deadline for one object store operation.",
            ],
            [
              "`ATTACHMENT_UPLOAD_STALE_SECONDS`",
              "120",
              "When an unfinished upload counts as abandoned. Must exceed the timeout above.",
            ],
            [
              "`ATTACHMENT_CLEANUP_INTERVAL_SECONDS`",
              "60",
              "How often abandoned uploads and deleted objects are swept.",
            ],
          ],
        },
        {
          kind: "text",
          text: "Some settings exist in the API but are fixed by the compose file rather than exposed: `DATABASE_URL`, `REDIS_URL`, `PORT`, `WEB_BASE_URL` and `WEBAUTHN_ORIGIN`, all derived from `DOMAIN` and the internal network; `TRUSTED_PROXY_CIDRS`, pinned to the internal subnet; and `CORS_ALLOWED_ORIGINS`, which one shared origin makes unnecessary.",
        },
      ],
    },
    {
      title: "Troubleshooting",
      blocks: [
        {
          kind: "list",
          items: [
            "**Traefik logs `Error response from daemon` and no routes appear.** The Docker Engine is newer than the Traefik image's client. The compose file pins a Traefik release that works with Docker Engine 29; do not roll it back to 3.3 or earlier.",
            "**No certificate.** Check that `DOMAIN` resolves to this server from the internet and that port 443 is open. Traefik uses the TLS-ALPN challenge and needs nothing else, and Let's Encrypt refuses names that are not public.",
            "**Signup says the code was sent, but nothing arrives.** Check the API log for the SMTP error, then the provider's activity log. Most often the sending domain is not verified with the provider.",
            "**Everyone is rate limited at once.** The API sees the proxy's address instead of the client's. `TRUSTED_PROXY_CIDRS` must match the network's subnet in the compose file, `172.28.0.0/24` as shipped. Under Dokploy it is `TRUSTED_PROXY_HOSTS` instead.",
            "**Attachment uploads fail with a signature error.** `S3_REGION` does not match the bucket's region, or the endpoint is from another region. On R2 the value is always `auto`.",
          ],
        },
      ],
    },
  ],
}
