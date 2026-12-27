# apps/cli

Rust binary `krypta`, built on the client core in `packages/core` and
`packages/forms-core`, with six
commands: `signup`, `login`, `logout`, `forms list`, `import <file>` and `update`.
Guidance here covers **working in this directory**. The core's own rules, and the Cargo workspace this
directory is the root of, are in `packages/core/CLAUDE.md`; the design both
rest on is in the root `CLAUDE.md`.

## Commands

Every cargo command for the CLI and the core runs from here, because this
manifest is the workspace root and `Cargo.lock` here is the one lockfile. The
workspace-wide test, fmt and clippy commands are listed in
`packages/core/CLAUDE.md`; the ones for the CLI alone:

```bash
cargo build --release                         # target/release/krypta
cargo run -- login --server http://localhost:3000   # see "One origin is assumed"
cargo run -- forms list
cargo run -- import ../web/public/form-example.md
cargo run -- logout
cargo test -p krypta-cli                      # the CLI's tests alone
```

## Argon2 is optimised even in dev and test builds

`Cargo.toml` carries `[profile.dev.package.argon2] opt-level = 3`, for the
same reason and with the same effect as the API's override: the command tests
sign in the way a user does, so each pays a 256 MiB, three-pass Argon2id
derivation, and unoptimised that dominates the run. It changes no parameter
and weakens nothing. Because this is the workspace root, the override covers
the core's tests as well. Do not remove it or widen it to the whole profile.

## How the code is laid out, and how it is tested

`main.rs` is a thin wrapper over a library (`src/lib.rs`), so the integration
tests call the commands directly. Each command takes a `SecretStore`, a
configuration directory and two writers (`login` also takes a `Prompt` and the
`--server` value, `import` the file's path), returns the exit code, and writes
only to those writers, so a test can script the answers and read exactly what
a person would see. `forms list` and `import` find the signed-in account
through `signed_in` in `src/commands/mod.rs`, which prints the
not-signed-in sentence (or the keychain's own error) and returns `None` when
there is no signed-in address, no entry, or an account key that does not
decode.

- `tests/commands.rs` drives `login`, `logout` and `forms list` against a small HTTP server
  on 127.0.0.1 (`tests/common/mod.rs`), with a scripted prompt and the
  in-process `MemoryStore`. It also checks that no command prints a secret,
  on the success paths and on the wrong-password, unreachable-server and
  keychain-failure paths. Its listing fixture copies the shape `list_forms`
  really emits, including the array `created_at`.
- `tests/login_code.rs` drives `login` with an account code against a stub of
  its own: the forms people type a code in, two-factor, a wrong and a
  malformed code, and that the code is in no output, request, settings file or
  keychain entry. The code goes only in `Scripted`'s hidden answers, so asking
  for it visibly fails the test.
- `tests/signup.rs` drives `signup` against a stub that checks the puzzle's
  answer: the code is in the file and in no output, request or settings, a
  refusal leaves no file, and an unclear answer keeps it.
- `tests/arguments.rs` runs the built binary, only with arguments that stop it
  before a command opens the keychain. Keep it that way.
- `tests/import.rs` drives `import` the same way: the example file end to
  end (decrypting the request it sends), problems, the size and text checks,
  a missing catalogue and that its request carries no cookie, a 401, a 429
  refusal, a lost reply, and that no output holds file content or a secret.
- `tests/import_time_zone.rs` is a binary of its own with one test, because
  it sets `TZ=America/New_York` for the whole process to check that a
  skipped local time is refused through the system zone; no other test thread
  may exist while the variable changes. `tests/import_no_time_zone.rs` is
  another, setting `TZ` to a zone that does not exist. Every other zone test
  passes an explicit zone to `local_to_utc_in`.
- `tests/update.rs` drives `update` against a local server standing in for
  GitHub and the installer's address, with an installer that records what it
  would run, plus one test of the real runner handing bash its environment.
- `tests/api_client.rs` covers the API client on its own.
- `KeychainStore`, the real keychain, has **no automated test**, and must not
  gain one that touches the real keychain: a test run would read, overwrite or
  delete the developer's own entry. It is a thin wrapper over `keyring`, and
  the manual check below is what exercises it.

## The session lives in the keychain, and only one is kept

`src/store.rs` keeps the session in the operating system's keychain through
the `keyring` crate, version 4, with its default features. That selects the
macOS Keychain, the Windows Credential Manager, and on Linux a Secret Service
client written in pure Rust, so building needs no system development
packages. At run time on Linux, though, a Secret Service daemon has to be
running for the keychain to work at all. Every keychain failure other than a
missing entry is reported as "No system keychain is available, so krypta
cannot stay signed in." (`StoreError` in `src/store.rs`).

**Only macOS has built it, run its tests and run the manual check below**
(against a local instance, where the macOS Keychain entry was seen created on
sign-in and gone after sign-out). The automated tests never touch a keychain.
The Linux and Windows builds are untested. Do not describe a platform as
supported until someone has run the manual check below on it.

**Releases ship a binary per platform** (`cli` in
`.github/workflows/release.yml`): `krypta-linux-x64` and `krypta-linux-arm64`
(static, musl), `krypta-darwin-arm64`, `krypta-darwin-x64` and
`krypta-windows-x64.exe`, with `SHA256SUMS` and a provenance attestation,
attached to the tag's draft release. The web app serves the scripts that
install them, `apps/web/public/install` and `install.ps1`, at `/install` and
`/install.ps1`; both download by those exact names, verify the checksum and
install into `~/.krypta/bin`, so renaming an asset means changing the scripts
in the same commit. Each build runs `--version` where it was built (all but
the cross-compiled Intel Mac), which proves it starts, not that the keychain
works there. The shell script has been run end to end on macOS against a
local copy of a release, including a refused tampered binary; the
PowerShell script has not been run.

**`krypta update` runs that same installer rather than updating itself**
(`src/commands/update.rs`), so asset names, the checksum check and the
install folder live in one place. It reads the newest release from the
redirect GitHub answers `/releases/latest` with, never following it and
never calling GitHub's rate-limited API, and accepts the tag only as a plain
`vX.Y.Z`, because it goes into the installer's `KRYPTA_VERSION`. A release
no newer than this binary installs nothing (never a downgrade), and
`--check` only reports. Otherwise it fetches the installer from
`getkrypta.com` and runs it pinned to that tag, with `KRYPTA_INSTALL` set to
the folder holding this binary's `bin`. It refuses a binary the installer did
not place (anything not at `<root>/bin/krypta`, and `~/.cargo/bin`), since
updating `~/.krypta` would leave the copy on the PATH unchanged. On Windows,
which will not overwrite a running program, the binary renames itself to
`krypta.exe.old` first and is put back if the installer fails; that path has
not been run.

The entry's service name is `krypta` and its account string is
`"<account> <server>"`, both built in `src/store.rs`. The account is the
address, or for a private account the label the API gives it ("Private account"
and the last eight characters of its id), which `login` builds from the login
reply's `user_id`. Its value is JSON holding
the server, the account, the session token and the account key in base64url.
The struct has no `Debug` or `Display`, on purpose: every field is a bearer
credential or the account key. A value that does not parse reads as signed
out rather than as an error.

Both this JSON and `config.json` keep the account under the key `email`, the
name it had before private accounts, so a session kept by an earlier version
still loads. Renaming the key signs everyone out and orphans their entry.

The non-secret facts kept between runs are the server and, while signed in,
the account the entry belongs to, in `config.json` under the platform's
configuration directory (`src/config.rs`). `login` goes to the `--server` it
is given, else the server used last, else `DEFAULT_SERVER`
(`https://getkrypta.com`), so someone using the hosted instance never types
one and someone running their own types it once. The rules that follow from
keeping one session:

- At most one session is stored, the one the config file points at. Signing
  in to another address or another server ends the previous session on the
  server as a courtesy, deletes its keychain entry whatever the server
  answers, and only then reports success. Signing in again as the same
  address on the same server sends the stored token as the cookie on the
  login and two-factor requests, because the API ends whatever session a
  request presents (`drop_presented_session`, called by both `login` and
  `totp_verify`). A code sign-in presents nothing: whose code it is comes only
  with the reply, and the stored session may be another account's, which would
  link the two. The session it replaces is ended once the new one is stored.
  If the server has issued a session and a local step then
  fails (the wrapper does not open, the keychain or the config cannot be
  saved), `login` asks the server to end the new session, ignoring the answer.
- `logout` deletes the entry even when the server cannot be reached, and
  forgets the account in the config while keeping the server, which is not a
  secret and is what the next `login` should use. If the keychain refuses the
  delete, the account is kept so a second `logout` can find the entry again.
- A 401 on `forms list` or on `import`'s create request deletes the entry, since a token the server no longer
  honours is a credential that does nothing while the account key beside it
  is still worth stealing.

## Behaviour that is deliberate

- **Plain HTTP only for loopback** (`src/server.rs`). The verifier and the
  session token travel on these requests, so any other `--server` must be
  `https`. The address is reduced to an origin once, there. Redirects are
  never followed, because a redirect would carry the cookie somewhere
  unvetted, and every request has a 30-second limit (`src/api.rs`). A
  loopback server is also reached without any proxy named in the environment
  (`use_environment_proxy`), which would otherwise receive the plain http.
- **Only the bundled public root certificates are trusted.** `ureq` is built
  with its default TLS setup, which verifies against the root certificates it
  ships with, not the operating system's trust store. A self-hosted instance
  whose certificate comes from a company's own certificate authority is
  therefore refused, even when the machine trusts that authority. Reading the
  system store would mean another dependency (a platform verifier), so it was
  left out until someone needs it; there is deliberately no option to skip
  verification.
- **The password and the account code are read only from a terminal.**
  `TerminalPrompt` refuses when standard input is not one, so neither is read
  from a pipe, a flag or an environment variable.
- **One hidden question takes the email or the account code** (`IDENTITY` in
  `src/commands/login.rs`). A code is a whole credential, and whoever has one
  types it at the first question whatever its label says, so that question
  must hide everything; a flag or a visible "leave empty for a code" would
  still have a visible prompt to paste it into. The cost is an address typed
  unseen, so the password question shows it back. For a private account the
  two-factor question is hidden too, and an answer shaped like neither a
  two-factor code nor a two-factor recovery code is refused unsent: it is the second "code" asked for in a row, and typing
  the first one again would show it and send it.
- **`identify` refuses what is neither, before any request.** It checks a
  code's alphabet as well as its length, and holds anything of a code's length
  with no dot to be a code, so one with `@` for a shifted 2 is not sent and
  shown as an address.
- **No argument clap refuses is repeated** (`stop` in `src/main.rs`). clap
  quotes an argument it does not know, and that may be a code. Adding a value
  parser whose error quotes the value is covered by the same rule: only the
  kinds listed there print clap's own words.
- **The address is trimmed and lowercased in the client** with
  `canonical_email`, because the login handler binds the address as received.
- **A wrong two-factor code restarts the login**: the pending token is single
  use. The verify endpoint also takes a two-factor recovery code, so the
  prompt does too.
- **The known-device cookie is not kept.** CLI sign-ins by email draw on the shared
  hourly allowance for the address, like a browser that has never signed in.
- **The listing follows the dashboard.** `src/forms.rs` mirrors
  `decryptFormList` in `apps/web/lib/dashboard-forms.ts`: the date is the
  membership's `created_at` (for a collaborator, when they joined). The API
  serialises that field as a nine-element array (year, ordinal day, time and
  offset), not a string, so `display_date` in `src/api.rs` converts the year
  and ordinal day, accepts an RFC 3339 string as well, and leaves the date
  empty for anything else rather than failing the list. A
  grant or title that does not open marks that row and nothing else. Archived
  forms are not listed: `GET /forms` leaves them out unless asked, and
  `forms list` drops any that arrive anyway. With no sharing key, or one that does not open, owned
  forms still list and active shared ones show as unavailable; a failed
  fetch of the sharing key (other than a 401 or an unreachable server) is
  treated the same way. Every piece of
  text the listing prints from the server is stripped of control characters
  and bidirectional overrides first, since a form title is written by someone
  else.

## `signup` never shows the code it makes

`src/commands/signup.rs` makes a private account as the web's
`createCodeAccount` does, with the core's puzzle solver. Five things to keep:

- **The code is written to a file and never printed.** An AI agent may be what
  runs the command, and its output goes to the agent's provider. Do not add a
  flag that prints it.
- **The file is saved before the account is requested**, so no account exists
  whose code was lost. It is removed only on a reply that certainly made no
  account (`register_code_account` in `src/api.rs`); after anything unclear it
  stays, and the message says to try it.
- **It goes in the settings folder, not the working directory**, which is often
  a repository, and an existing file is never overwritten.
- **It refuses while an account is signed in**, so it never ends a session
  nobody asked it to end.
- **The keychain is tried first**, so a machine without one makes no account it
  could not use.

## `import` reads the file the way the web app does

`src/commands/import.rs` reads a markdown form file and creates a form from it
on the signed-in account, as the New form page's import followed by Publish
does. The reader and the request are the core's (`parse_form_markdown` and
`new_form_request`), the same code the web app runs as WebAssembly, so a file
means the same thing in both. What the CLI supplies itself:

- **The file, read as the browser reads it.** At most one byte past
  `FORM_MARKDOWN_MAX_BYTES` is read, so an oversized file is `tooLarge`
  before parsing; bytes that are not UTF-8 are `notText`; one leading byte
  order mark is dropped, as `Blob.text()` drops it. These are refused before
  any request.
- **The font catalogue**, fetched from `<server>/fonts/catalog.json` without
  the session cookie, because it is the web app's static file rather than an
  API route. Any failure reads as "no catalogue", which, as in the browser,
  refuses only a file with font or style lines (`fontsUnavailable`).
- **Question ids** are random version 4 UUIDs, as `crypto.randomUUID()` gives
  the web, built from `getrandom` rather than a UUID crate.
- **The close date's zone** is the system's, through `jiff` (pinned exactly,
  CLI only; the core has no zone data). `local_to_utc_in` matches the web's
  round trip: a date the calendar lacks or a time the clock skips is refused
  (`None`, so the parser reports it), a time the clock shows twice takes the
  earlier instant as `new Date()` does, and the result is printed as
  `toISOString` prints it.
- **The messages** are the web app's English catalogue: `src/import_messages.rs`
  embeds `apps/web/messages/en.json` at build time (so the CLI does not build
  without the web app's sources beside it) and fills each problem's
  placeholders. A number is printed as JavaScript's `String(n)` prints it, so
  `2000` and `1.5`, never grouped. A test fails for any code the
  parser can report that has no English message. Problems print as
  `line N: message`, or the message alone for the file as a whole, and every
  one is listed; a file with any problem creates nothing.

Only the create request carries what the file holds, as the web's create
does: the title, description, questions, theme, quiz answer key and the
other settings (such as the confirmation message) encrypted, and the close
date, the response limit and the switches `accepting_responses`,
`allow_response_editing` and `notify_on_response` as the plaintext settings
the server holds for every form. Output quotes the file only in the title of
the success line and in values a problem message names, both stripped of
control characters and bidirectional overrides first.

- **A refused create is a 429.** The API refuses a create over the plan's
  form limit or the daily per-account cap with `rate_limited`, and nothing on
  that route returns 402 or 403. `import` prints the web's own sentence for it
  (`newForm.limitReached`, embedded from `en.json` like the problem messages),
  and distinguishes the two causes no more than the server does. Every other
  command keeps the generic 429 sentence.
- **A lost reply may leave a form behind.** The create is not idempotent, so a
  network failure after the server accepted it means the form exists and a
  second run makes another. The unreachable-server message for `import` says
  so and points at `krypta forms list`.
- **A close date needs the system zone.** The zone comes from
  `TimeZone::try_system()`, never `TimeZone::system()`, which falls back to a
  UTC-like zone when the system's cannot be read and would place the close
  date hours off. When it cannot be read and the file has a `closes` line,
  the import is refused with a sentence naming the cause and `TZ`, and nothing
  is created; a file without one imports normally.

**One origin is assumed.** The catalogue and the printed dashboard link
(`<server>/dashboard/<id>`) both come from the `--server` origin, which every
production deployment serves the web app and the API from. Against the dev
stack that means signing in through the web dev server
(`--server http://localhost:3000`) with its development API proxy on
(`DEV_API_PROXY_TARGET=http://localhost:8080`, the `/api/v1` rewrite in
`apps/web/next.config.ts`), not through the API's own port: against `:8080`
there is no catalogue and the link points at the API. No second address
setting exists, and none should be added for development's sake.

## The end-to-end check is manual

No automated test runs the CLI against a real instance: it needs an account
made in the web app and a real keychain. Before calling a change to sign-in,
the API client, the store or `import` done, run this against the dev stack with the API
and the web app up, using an account that owns one form and collaborates on
another:

```bash
cargo run -- login --server http://localhost:3000   # the web dev server, proxying /api/v1
cargo run -- forms list      # the titles match the dashboard
cargo run -- import ../web/public/form-example.md
cargo run -- forms list      # the new form is listed
cargo run -- logout
cargo run -- forms list      # prints: Not signed in. Run krypta login.
```

Start the web dev server with `DEV_API_PROXY_TARGET=http://localhost:8080`
for this (see "One origin is assumed" above). Open the link `import` prints
and check that the form has the same questions, settings and quiz answer key
as importing the same file in the web app, and that a respondent can submit
to it. Then import a file with problems and check that every problem is
listed and no form appears. Repeat the login with two-factor authentication
enabled on the account, and with a private account's code, checking that
nothing shows as the code is pasted.
