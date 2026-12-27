# Security

krypta is an end-to-end encrypted form builder. Everything below describes
what the running code does, not what is planned. Where this document and the
code disagree, the code is right and this document is a bug.

## Reporting a vulnerability

Report privately through the repository's security advisories rather than
opening a public issue, and please include enough detail to reproduce. If you
believe user data is at risk on a running instance, say so in the first line.

You are welcome to test against your own instance. Do not test against
instances you do not operate.

## What krypta guarantees

Form questions, responses, file attachments, form titles and descriptions are
encrypted in the browser before they are sent. The server stores and moves
ciphertext and holds no key that opens any of it. That is the whole claim, and
it is the only one worth trusting: a database dump, a stolen backup, a
compromised host or a subpoena to the operator yields ciphertext for that
content.

It does not yield nothing. The metadata under "What the server can see" is
readable, and it includes the email address of each account that has one and
which account owns which form. An operator holding a form's link can look up
the owner's address, and can be ordered to. A private account has no address
to look up, only an account id.

The key a respondent's answers are sealed to is committed to inside the
encrypted form, which only the key in the link opens, and the link itself
carries a fingerprint of that key. Someone who can write the database
therefore cannot swap in their own key and read new responses: the
respondent's browser compares the served key with both and refuses to open
the form if either differs, or if the form carries no commitment at all. The
fingerprint is what covers a database writer who also holds the link, since
anyone with the link could rewrite the commitment. A link copied before links
carried the fingerprint is checked against the commitment alone; copy the
link again from the form's page to give respondents the stronger check.

A collaborator's keys are sealed to them, and sealing proves nothing about
who sealed, so a collaborator's browser does not take the key in its grant on
trust. The owner's browser puts the form's key fingerprint into the invitation
email, and the collaborator's browser pins it when they accept, under a key
derived from their own account key; the database never holds the fingerprint
and cannot produce a pin. From then on the collaborator's browser refuses a
grant whose key does not match the pin, and refuses a shared form with no pin
at all. A grant seals both of the form's keys in one box, so the pin covers
the key that decrypts the form's questions as well as the one that opens
responses, and a grant whose box holds only one key is refused. So someone who
can write the database cannot hand a collaborator a key of their own, whether
or not they also hold the link, and cannot get the links that collaborator
copies to carry it. An owner's own keys need
no pin: they are wrapped together under a key made from the account key and
the form's id, so only the owner can make such a grant, and one moved from
another form, or with its parts exchanged, does not open.

A collaborator receives a form's keys only from the owner's browser, and only
for an address the owner invited or for someone who used a link the owner
made. When the owner invites someone by email, their browser makes an approval tag over the form and the address with a key the
server never holds, and before it hands keys to anyone waiting for them it
checks that tag. A member added to the database directly gets nothing.

An invitation link carries a secret the owner's browser makes from their
account key. The server is sent only a token derived from that secret, and
stores only the token's hash, so it can recognise the link and cannot open it.
Using a link sends a tag, made with the secret, over the recipient's own
sharing key. The server stores that tag and cannot make one, so it can neither
add someone nor put another key in the recipient's place. A link works once,
for seven days, and ends if the owner cancels it or the form changes owner.
Using one gives no access by itself: the owner's browser checks the tag and
asks the owner before it hands over any keys, and the server refuses them for
a member who came by a link unless the request repeats that member's tag.

Neither your password nor the account code of a private account reaches the
server. The browser, or the command-line client described below, derives a key
from it and sends a one-way verifier instead, so the secret is absent from the
wire, from request logs and from the server's memory.

## What krypta does not protect against

These are real limits, not oversights. Anyone relying on the guarantee above
should read them.

**An operator serving modified code.** The encryption happens in code the
server delivers. An operator who changes that code could take keys out of the
page before anything is encrypted. No protocol change fixes this. It is the
irreducible limit of browser-delivered end-to-end encryption, and it is why the
licence is AGPL and why building from source is a supported path: you can run
code you have read instead of a binary someone handed you.

**A weak password, once the database leaks.** The server stores an Argon2id
hash of a verifier that is itself derived from the password with Argon2id. An
attacker holding the database can still guess offline: compute the derivation
for a candidate password, compare, repeat. The browser's derivation costs
256 MiB of memory and three passes per guess, and a test pins those numbers so
an upgrade cannot lower them. Strong passwords are still load-bearing.
The signup form requires twelve characters and cannot check more than that,
because the server never receives the password to measure it.

**Losing both your password and your vault recovery code.** There is no
password reset that recovers your data, no administrator who can help, and no
key escrow. The vault becomes permanently unreadable. While you can still sign
in, you can mint a fresh vault recovery code from settings, so losing the code
alone is survivable.

**Losing the account code of a private account.** Such an account has no
recovery code and no email to fall back on. Lose the code with no passkey
enrolled and the account and everything in it are gone; nobody can recover
them. With a passkey you can still sign in and replace the code in settings.

**Content validation.** The server cannot check what it cannot read. There is
no MIME sniffing, no magic-number check and no virus scanning on uploads,
because the bytes arrive already encrypted. "Required" fields and conditional
visibility are enforced in the browser only. Treat downloaded attachments the
way you would treat any file a stranger sent you.

**Which key belongs to an invited address.** The owner's browser seals form
keys to the sharing key the server reports for the address the owner invited.
Nothing the owner holds can confirm that key belongs to that person, so
someone who can write the database and replaces an invitee's stored key
before the owner's browser seals to it receives that invitee's access. The
approval tag stops a member being added who was never invited; it cannot
vouch for the key of one who was.

**An invitation email altered before it is opened.** The fingerprint a
collaborator pins arrives in the invitation email. Someone who can both write
the database and rewrite that email before the collaborator opens it could
pin them to a key of their own. The token in the same email already hands the
invitation itself to whoever opens it first, so the email is trusted for this
either way.

**Collaborator removal is not retroactive.** Removing someone, revoking an
invitation or transferring ownership stops future API access. It cannot erase
keys, ciphertext or plaintext they already copied.

**An administrator stopping a form.** An instance administrator can block one
form by its id, which stops everyone who has the link from opening it,
answering it, editing an answer or uploading to it. Suspending an account does
the same to every form it owns. Neither lets the administrator read the form:
the browser cuts the key off a pasted link before anything is sent, and the
server answers and records the form's id without naming its owner. Members of a
blocked form can still read, export and delete what they have, and see that it
was blocked. Only an administrator can undo it.

**One busy form using up the month.** Where an account has a monthly response
allowance, all its forms share it. Anyone holding the link to one form can use
it up by sending responses, and the other forms then stop accepting them until
the next month. A response limit or a password on a widely shared form bounds
that. An instance without an allowance has no total: only the rate limits
below slow down how fast responses fill its database.

**One response per person.** Submission is anonymous by design, so this is a
browser-side courtesy and nothing more. It is not enforced, and it cannot be
without collecting something identifying.

## What the server can see

Zero knowledge is about content. Some metadata is unavoidable if the service is
to function at all, and pretending otherwise would be dishonest:

- Which browsers have signed in to an account with an email address, as hashed
  markers kept for 90 days, and therefore whether a login attempt comes from
  one of them.
- Which account owns each form, and so the email address of its owner, if the
  account has one. For a private account the server holds an id and the day the
  account was created. The id is random, unless the account began with an
  address: then it shows when it was first made. While someone is signed in,
  the session record holds the exact moment they signed in, and the first
  session of a new private account begins when the account is made.
- That an account exists for an address, and when it was created. The API never
  confirms this to an unauthenticated caller: registering an address that
  already exists returns the same response as a fresh signup, and only the
  address's real owner learns the difference, by mail.
- When forms and responses were created, and how many of each exist.
- The size of uploaded files, because storage quotas are counted against it.
  Ciphertext lengths for titles, schemas and responses are padded to a floor of
  1024 bytes and then by Padme, so those sizes reveal close to nothing.
- A form's close date and response cap, which are plaintext because a limit the
  server cannot read is a limit it cannot enforce.
- Whether a form is accepting responses, and who collaborates on it in what
  role.
- The address each email invitation was sent to. A private account cannot send
  one, and a form handed over to a private account loses all of those its
  previous owner sent.
- Whether a form asks for a password, and how many times that password has
  been set, changed or removed. The password itself never reaches the server
  (see "Password-locked forms" below).
- Whether quiz mode has ever been saved on a form (switching it off keeps the
  encrypted key, so the stored key looks the same whether quiz mode is on or
  off, though grades are only saved while it is on), and when and how many
  times the form's grades have been saved. The correct answers, the points and the
  grades themselves are encrypted under a key derived from the form's private
  key, which respondents never hold, so neither the server nor anyone holding
  the form link can read them.
- Which language (English or Arabic) an account's email is written in, because the
  server has to pick a template before it sends. It is a display preference and
  says nothing about any form or answer.
- TOTP secrets, which must be readable to verify codes. This is an
  authentication factor rather than form content.
- On an instance that bills, each account's plan, its subscription status and
  how many responses it received this month. Payment details stay with Stripe
  and never reach the instance.

## Making an account private

An account with an email address can be turned into a private account, which
has none. It cannot be turned back. It takes a fresh confirmation with the
password or a passkey, the second factor if two-factor is on, and a code
mailed to the address, which expires after 15 minutes or five wrong attempts.

In one step, the server removes the address, the password hash, the date the
address was verified, the email language, the password and vault recovery
wrappers and every recovery code. It deletes every invitation that names the
address, and the email invitations sent from forms the account owns, since
those name other people. It cuts the date the account was created to a day,
forgets when passkeys were last used, turns off response mail, and deletes the
billing record unless a subscription is still running. Every session ends,
every browser marked as known is forgotten, and the browser that asked gets a
new session. Forms, responses, passkeys and two-factor stay as they were. The
address can then sign up again as an unrelated account.

It is refused for an instance admin, and while the account is waiting for the
owner of a form to hand over its keys.

What it cannot remove:

- Copies made before: database backups until they are deleted (the backup
  script keeps local copies 14 days by default, and copies in a bucket for as
  long as the bucket is set to), and what the database keeps on disk until it
  is overwritten. An old copy can still be opened with the old password.
- The name on passkeys enrolled before, which the device or password manager
  keeps and which is the old address, and the address the command-line client
  saved on a machine still signed in with it. Removing those passkeys and
  adding them again, and `krypta logout`, clear them.
- What others hold: the mail provider's records, Stripe's if the account ever
  paid, and anyone who already saw the address as a collaborator.
- The ids of the account, its passkeys and its form memberships, which show
  when each was first made.
- For a short time, in the server's memory store: a signup for the address
  started or finished in the last 15 minutes, and rate-limit counters keyed by
  a hash of the address, for up to an hour. The file Redis writes that memory
  to can keep them longer, until Redis next rewrites the file. A guessed
  address can be checked against such a hash. None of these can open the
  account.

## Password-locked forms

An owner or editor can require a password before anyone opens or fills in a
form. This is access control that the server enforces. It is not encryption,
and it changes nothing about how the form is encrypted: the questions and
answers are protected by the key in the link exactly as before, and the
password is a second thing a respondent has to hold.

- The server never receives the password. The browser derives a check value
  from it (Argon2id with the same cost as an account password, salted by the
  form's id, then BLAKE2b) and sends only that. The server stores an Argon2id
  hash of the check value.
- A correct password buys a pass: 32 random bytes, of which the server keeps
  only a SHA-256 hash, for 12 hours. The browser keeps the pass in the tab's
  session storage and sends it in a request header. No cookie is set.
  Setting, changing or removing the password ends every pass issued before.
- Without a pass, a locked form serves only its look (its theme, encrypted
  under the link key) so the password page can match it. Submitting, uploading
  a file and fetching the header image are refused. Collaborators signed in to
  the form are let through without the password. A respondent holding the
  edit link of a response they already submitted can open the form and revise
  that response without it, but not submit a new one.

What it does not do:

- An operator, or anyone who can write the database or the Redis store, can
  bypass it. The content stays exactly as protected as the link key always
  made it.
- A weak password can be cracked offline from a database dump, by computing
  the check value for each guess and comparing. Choose one that is not short
  or guessable.
- Anyone who has opened the form once can keep what they saw. Changing the
  password stops new visits, not copies.
- It does not hide that a form exists at that link.

## How keys are handled

A random 32-byte account key is generated in the browser and sits between your
password or account code and everything else. It is wrapped separately by each
unlock method,
and the wrapped blobs are all the server stores:

- Password: Argon2id over the password produces an unlock key that wraps the
  account key.
- Vault recovery code: the same, from the code printed at signup.
- Account code, on a private account: 160 random bits, hashed once under two
  different labels. One hash wraps the account key and stays on your device;
  the other is the verifier the server receives.
- Passkey: the WebAuthn PRF output, hashed once, wraps the account key.

The account key in turn wraps every form data key, every form private key and
the account's sharing private key. Nothing below it is tied to the password,
which is why recovering an account re-wraps rather than re-encrypts, and why
adding a passkey is a new wrapper rather than a migration. The wrappers are
opened only on your own device, in the browser or in the command-line client,
never by the server.

Salts are derived from the address rather than stored, so no endpoint has to
hand a salt to an unauthenticated caller, which would be an account-enumeration
oracle.

Sealing to a form's public key uses X-Wing, the hybrid of ML-KEM-768 and
X25519, with the payload under XSalsa20-Poly1305. The hybrid is deliberate: a
total break of ML-KEM leaves the seal exactly as safe as the X25519 it
replaced. The web app and the command-line client run the same code for all
of this: a Rust implementation (`packages/core`, with the forms logic in
`packages/forms-core` calling into it) built on pure Rust crates
from the RustCrypto and dalek-cryptography projects, which the web app runs
compiled to WebAssembly. Its cryptographic crates are pinned to exact versions
and the committed lockfile fixes every other dependency. The crates' own
documentation is plain about them: the X-Wing and ML-KEM crates state they
have never been independently audited, the XSalsa20-Poly1305 and Salsa20
crates state they have had no security audit and have not been thoroughly
assessed for constant-time operation, and no constant-time claim is made for
the KEM. It decapsulates only on your own device, in your browser or in the
command-line client, with your own key; the web app's copy refuses to start
inside the web app's server. The WebAssembly is built from source, in CI and
in the published web image, rather than shipped prebuilt.

## The command-line client

`krypta`, built from `apps/cli`, signs in, signs out, lists your forms and
creates a form from a markdown file, from a terminal. The file is read on
your machine, and only the request that creates the form carries what it
holds: its title, description, questions, theme, quiz answer key and other
settings (such as the confirmation message) encrypted, and its close date,
response limit and whether it accepts responses, allows editing and notifies
on each response, as the plaintext settings the server holds for every form.
It runs the same Rust cryptography as the web app (`packages/core` and
`packages/forms-core`, described
above), linked directly rather than compiled to WebAssembly. That code is
checked against shared test vectors and against an independent TypeScript
implementation, kept only for testing, so that each opens what the other
wrote. It decapsulates only on your own machine, with your own key.

What it keeps, and who can use it:

- After you sign in, it stores the session token and your account key in the
  operating system's keychain, in one entry. Anything able to read that
  entry as you can act as you and read every form your account can open.
- When you sign in, your password is never stored, and neither is the account
  code of a private account. Both are read only from the terminal, never from a command-line
  argument, an environment variable or a pipe, and neither is shown as it is
  typed. The question that takes an account code takes an email as well, and
  hides either. A code given to `krypta login` as an argument is refused
  without being repeated, though your shell may have kept it in its history. The server is
  sent a one-way verifier of the code, never the code.
- `krypta signup` is the one command that writes an account code to disk. It
  makes the code on your machine and saves it to a new file in krypta's settings
  folder before the account exists, so a lost reply cannot lose the code. On
  macOS and Linux only your user can read the file; on Windows it has the
  permissions of your profile folder. The command prints the file's path and
  never the code, because whatever ran it may keep its output. Until you move
  the code and delete the file, any program running as you can read it, an AI
  agent included.
- With no `--server`, it signs in to `https://getkrypta.com`, or to the
  server it used last. That server's address, and while you are signed in your
  account's address (for a private account, its label: "Private account" and
  the last eight characters of its id), are kept in a plain settings file
  that holds no secret; signing out removes the account from it and keeps the
  server.
- `krypta logout` removes the entry, even when the server cannot be reached.
  A session the server reports as ended removes it too, and signing in to a
  different account or server asks the server to end the previous session
  and removes its entry whatever the answer, so at most one is kept. Signing
  in again as the same address presents the old session with the request, so
  the server ends it as it signs in (with an account code, it is ended just
  after the new one is stored), and a sign-in that fails after the server
  has issued a session asks the server to end that one too.
- `krypta update` is the one command that talks to anything but your
  server. It asks GitHub which release is newest, and only if that is newer
  than the installed one does it fetch the installer from
  `https://getkrypta.com/install` and run it, which downloads the binary from
  GitHub and refuses it unless it matches the release's published SHA-256
  checksum. Neither request carries your session, your account or anything
  about your forms. `krypta update --check` only asks.
- Plain HTTP is accepted only for a loopback address (`localhost`,
  `127.0.0.0/8` or `::1`). Any other server must
  be `https`, because the verifier and the session token travel on those
  requests, and the client never follows a redirect. A proxy named in the
  environment is not used for a loopback server, so it never sees that plain
  http.
- It does not keep the marker cookie that gives a known browser its own
  login allowance, so sign-ins by email count against the shared hourly limit
  for the address (see Rate limits). Private accounts have no such marker.

The client has been built, tested and run end to end on macOS only. The
automated tests never touch a keychain; a manual check against a local
instance signed in with and without a second factor, listed owned and shared
forms, signed out, and saw the macOS Keychain entry created and removed. The
Linux and Windows builds are untested.

## Sessions

Opaque server-side sessions, not JWTs, so they can be revoked. Tokens are 32
random bytes and only their SHA-256 is stored, so a dump of the session store
yields nothing usable. Idle timeout is 30 days, refreshed on use, under a
90-day absolute expiry that refreshing cannot extend.

The cookie is `__Host-session`: `HttpOnly`, `Secure`, `SameSite=Lax`. Logging
in and verifying an address both revoke the session presented with the request
before issuing a new one, which closes session fixation. Sessions are indexed
per user so they can all be revoked at once.

Each sign-in also marks the browser with a `__Host-known-device` cookie of the
same kind, whose hash is stored for 90 days, so its login attempts draw on an
allowance of its own (see Rate limits). Signing out everywhere, vault
recovery, suspension and deletion forget every marked browser along with the
sessions.

Adding a passkey takes the password again, and on an account with
two-factor authentication it also takes a session that signed in with a code,
because a passkey later signs in without one. That includes the session that
turned two-factor authentication on, which signs in again first.

Vault recovery mints a separate, narrower session that reaches one endpoint and
expires in 15 minutes, and whose lifetime is deliberately not renewed on use.

## Transport and headers

Every API response carries `X-Content-Type-Options: nosniff`,
`X-Frame-Options: DENY`, `Strict-Transport-Security` for two years including
subdomains, `Referrer-Policy: no-referrer`, a `Permissions-Policy` denying
geolocation, microphone and camera, `Cross-Origin-Opener-Policy`,
`Cross-Origin-Resource-Policy` and `Cross-Origin-Embedder-Policy`, and a
`Content-Security-Policy` of `default-src 'none'; frame-ancestors 'none'`.

The web app mints a fresh nonce per request and serves a strict CSP with no
`unsafe-eval` and no inline script. Two details are worth stating plainly:
`wasm-unsafe-eval` is present because the cryptography runs as WebAssembly and
nothing encrypts without it, and `style-src` still allows inline styles because
the framework injects them. The second is a known gap, much smaller than inline
script would be, and it will be closed when it can be. Web pages also carry the
same `Cross-Origin-Opener-Policy`, `Cross-Origin-Resource-Policy` and
`Cross-Origin-Embedder-Policy` as the API, and their image policy names no
other host: images come from the instance itself, from inline `data:` URIs,
or from object URLs for images decrypted in the page.

No page loads anything from a third party. Fonts are served from the instance's
own origin rather than from Google, and forms carry no remote image, so opening
a form tells nobody but the instance you opened it. Emails behave the same way:
no images, no web fonts, no tracking pixel.

## Rate limits

Redis-backed, applied before the work they protect. The per-form limits and
the form creation limit are fixed; the rest are defaults an operator can
change:

| Action | Limit |
|---|---|
| Registration | 5 per hour per address, 5 per hour per IP |
| Login | 5 per minute per address from each IP, 50 per minute from each IP across all addresses, and 30 per hour per address from all browsers that have not signed in to it before (each that has gets 30 of its own) |
| Private account signup | Shares the registration count per IP: 5 per hour at the normal puzzle difficulty, then harder puzzles up to a ceiling, and refused after 20 |
| Private account puzzles | 60 per hour per IP |
| Private account login | 10 per minute per IP |
| Verification code entry | 10 per minute |
| TOTP code checks | 10 per minute per account |
| Passkey ceremonies | 10 per minute |
| Confirming your identity with a passkey | 10 per minute per account from each IP |
| Vault recovery start | 5 per hour |
| Vault recovery verify | 5 per minute |
| Asking to make an account private | 5 per hour per account |
| Confirming it with the mailed code | 5 per minute per account, and 5 wrong attempts per code |
| Invitations sent, by email or as a link | 20 per hour and 100 per day per sender; by email also 3 per hour per recipient, counted across all forms and senders |
| Invitation continuation | 30 per hour |
| Opening or accepting an invitation link | 30 per hour per account, counted together |
| Response submission | 20 per minute per source per form, and 100 per minute per form |
| Attachment upload | 5 per minute per source per form |
| Opening a form | 600 per minute per source per form |
| Password attempts on a locked form | 10 per minute per source per form, and 100 per minute per form |
| Header image download | 600 per minute per source per form |
| Editing a submitted response | 10 per minute per source per form |
| Creating a form | 200 per day per account |

A form's stored ciphertext is capped as well, since plan limits count only
open forms: 16 KiB for the title and 512 KiB each for the questions and the
quiz answer key, on creation and on every edit, and 16 KiB for a locked form's
password page whenever it is saved.

"Per source" and "per IP" count an IPv4 address as one source and an IPv6
address by its /64, since an IPv6 host is normally given a whole /64 and could
otherwise use a fresh address, and get a fresh budget, for every request.

The API does not store the address itself. It counts against a keyed hash of
it, under a random key that exists only in the running process and is replaced
at every restart, so the counters in Redis cannot be turned back into addresses
once that process has stopped. While it runs, someone with access to its memory
could. A restart also starts the per-source counts again. The Traefik
configuration shipped here keeps no access log. A different proxy, a CDN or a
hosting provider may keep its own, which this repository cannot control.

The hourly login limit is shared by every browser that has never signed in to
the account, which is what makes it hold against someone with many IPs. A
browser that has signed in before gets an hour of its own instead, through a
cookie that marks it, so someone who knows your address and uses up the
shared hour still cannot keep you out of the browsers you use. The mark only
decides which allowance an attempt counts against: the password and any
second factor are still required, and a stolen mark buys one more capped
allowance and nothing else. A browser you have never signed in from can still
be held off the password form for the rest of the hour; passkey sign-in is
not affected.

Six-digit codes are additionally single-use and consumed on any attempt, and a
wrong TOTP code forces the password step again rather than allowing repeated
guesses.

Behind a proxy, the client address is read from `X-Forwarded-For` only when the
connecting peer is inside the configured trusted-proxy range or is a proxy
named in the configuration, and then only the rightmost address that is not
itself a trusted proxy. A named proxy is trusted only while its name resolves
to a single container, so another container on a shared network cannot become
trusted by taking the same name beside it. It could while the real proxy is
stopped, so a network shared with containers you do not trust is still a risk.
With no range and no proxy name configured,
the header is ignored entirely. Never set that range to `0.0.0.0/0`: every
caller could then invent an address per request and the limits would stop
existing.

## Uploads

Attachments are encrypted in the browser and uploaded as ciphertext to an
S3-compatible store. A single attachment is capped a little above 10 MiB, a
form holds at most 20 attachments and 100 MiB, and the request body limit sits
just above the per-file cap. Accounts have their own storage quota on top.
An upload that no submission or header has claimed is reclaimed 31 days after
it finished, one day past the lifetime of the respondent's saved draft, so an
abandoned upload stops holding the form's slots and the owner's quota. A
header image is released as soon as it is replaced or removed. A submission
lists its uploads beside the sealed answers, and the server records which
response each one belongs to: an edit releases the files it no longer lists,
and deleting a response releases all of its files. The server cannot read the
answers, so it cannot check that a listed file is actually named in them; a
listed file counts as that response's file. A
response submission or edit is capped at 512 KiB.
Stored objects are named by identifier, never by the uploaded filename: the
name a respondent chose is part of the encrypted payload and never reaches the
object store. Nothing served from the store is executable.

A form's header image is the one deliberate exception to sealing: respondents
have to see it, so it is encrypted with the schema key that already decrypts
the questions, and the public route serves only the single attachment the form
row names.

## Database and logging

All SQL is parameterized and checked at compile time. There is no ORM and no
string-interpolated query. Identifiers are UUIDv7, except a form's own id,
which is v4 because it appears in a public link and a v7 would leak the
creation time and the order of creation.

Logs carry identifiers only. Passwords, tokens, secrets, keys, personal data
and request bodies are never logged, and errors returned to clients are generic
so they cannot leak stack traces, SQL or paths.

Deleting an account ends its sessions first and then removes its forms, files
and rows. If that stops partway, the server tries again every few minutes
until it is done. It waits if the account has a running subscription or if
someone else has joined one of its forms, and logs the account's id. If a
payment for a plan completes once the deletion has begun, the server cancels
that subscription at Stripe. It does not refund the payment, and logs the ids
of the account and the subscription for the operator.

After a form is deleted, a hash of its random id stays, with no date and no
owner, so that nobody can put another form behind the old link. Forms deleted before the
release that added this left no hash. It tells only
someone who already holds that link that the form existed.

## Deployment

Operator-facing hardening, including container privileges, network exposure,
backups and the trusted-proxy setting, is documented in
[`infra/docker/README.md`](infra/docker/README.md).
