# packages/core

Rust crate `krypta-core`: the client cryptography, byte for byte compatible
with the TypeScript reference in `packages/crypto/reference`. It holds what
any krypta product needs: the account key and its unlocking, sealing, padding,
and the sharing keys and grants. The forms product's own logic (the form
keys, member grants, quiz answer keys, the markdown format and its reader, and
form creation) is the crate beside it, `krypta-forms-core`
(`packages/forms-core`, with its own `CLAUDE.md`), built on this one. It has
two consumers: `apps/cli` links it natively, and the web app runs it as
WebAssembly through two modules, `krypta-core-wasm` (`packages/crypto/wasm`)
and `krypta-core-forms-wasm` (`packages/crypto/wasm-forms`), whose building
and checks are described in `packages/crypto/CLAUDE.md`. Guidance here
covers **working in this directory**. The design it implements (the account
key hierarchy, sealing, padding, pins and approval tags, rule 2 and what its
crates say about audits) lives in the root `CLAUDE.md` and applies here
unchanged.

## Run `cargo fmt` after every Rust edit

`ci:static` runs `cargo fmt --all -- --check` over the core and the CLI
together, and clippy with warnings denied. Run both from `apps/cli` (see the
next section) before committing.

## The Cargo arrangement: one workspace, rooted in `apps/cli`

`apps/cli/Cargo.toml` is the workspace root, and this crate is an out-of-tree
member of it: its manifest says `workspace = "../../apps/cli"`.
`packages/forms-core`, `packages/crypto/wasm` and `packages/crypto/wasm-forms`
are the other three members. All five share one lockfile, `apps/cli/Cargo.lock`, so every crate
under the core is resolved once and audited once. There is no `Cargo.lock`
here and there should not be.
**Run every cargo command for the core from `apps/cli`**, naming the package
where it matters:

```bash
cd apps/cli
cargo test -p krypta-core                 # this crate's unit tests and vector tests
cargo test -p krypta-forms-core           # the forms crate's, the markdown fixtures among them
cargo test --workspace                    # every member, as ci:static runs it
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
```

`apps/api` is deliberately outside this workspace, with its own lockfile. The
API stores and moves ciphertext and must never be able to open a key or a
grant, which is exactly what this crate and krypta-forms-core do, so the two do not share a
dependency graph at all. The `api: cannot link the client core` check in
`scripts/ci.sh` enforces the boundary on the API's resolved tree; the root
`CLAUDE.md` describes it under "Sealing to a public key". Do not add the API
to this workspace, and do not add this crate to the API's manifest for a
"shared type".

Profiles are read only from the workspace root, so the Argon2 optimisation
these tests rely on is set in `apps/cli/Cargo.toml` and described in
`apps/cli/CLAUDE.md`. The `wasm` profile the browser build uses is set there
too, and described in `packages/crypto/CLAUDE.md`.

## What this crate may and may not contain

- No network, filesystem or async code, no clock or time zone data, and
  nothing is logged. The CLI does the talking; this crate only computes.
- No product logic. Anything a mail or chat client would not need belongs in
  that product's crate, as the forms logic is in krypta-forms-core. The
  derivations a product builds its own keys from are public here
  (`derive_subkey`, `keyed_tag`, `domain_digest`, `tags_match`, and
  `derive_text_salt` and `derive_verifier` for a product's own password), so a product
  crate never needs the raw bytes of a key: do not add an accessor for them.
- No caller passes a seed or a nonce. Randomness comes from the operating
  system inside the crate, so a caller cannot reuse a nonce by accident. In
  the browser that source is `crypto.getRandomValues`, through the `getrandom`
  browser backends, and only the two browser modules (`krypta-core-wasm` and
  `krypta-core-forms-wasm`) enable those: this crate names no browser feature,
  so the CLI never compiles one in.
- Every error is a unit variant of `Error` with a short generic sentence. An
  error never carries key or plaintext bytes.
- `SecretKey` has no `Clone`, `Display` or `PartialEq`, its `Debug` prints
  no bytes, and it is wiped on drop. Keep it that way.
- Frozen domain strings are copied character for character from
  `packages/crypto/reference`. Never retype one from memory: a one-character
  difference derives different keys and locks every account out of this
  client while every test of this crate alone still passes. Only the vectors
  catch it.
- No second accepted format: `unpad` stays strict and the seal tag stays
  `K2`, exactly as the TypeScript refused anything else before the web app
  called this crate.
- The crypto crates are pinned exactly in `Cargo.toml`. Changing one is a
  design change recorded in rule 2 of the root `CLAUDE.md`, along with what
  the new version's own documentation says about audits.

## The vectors

`packages/crypto/vectors/v1.json` is the contract between the client core and
the TypeScript reference. Here, `tests/vectors_*.rs` (inside `core: tests`)
reproduce its deterministic entries and open its randomised ones for this
crate's half; the form keys and grants are checked the same way in
`packages/forms-core/tests`, and that crate's `examples/emit_vectors.rs`
writes what the two produce from the vectors' inputs, for the reference to
open. Every check on the file, the browser
build's included, how to regenerate it, and the rule that a format change
lands in the reference, this crate and the vectors in one commit, are in
`packages/crypto/CLAUDE.md`.

## Which module ports which file

Each row names the reference file in `packages/crypto/reference` that the
module ports; the wrapper file of the same name in `packages/crypto/src` calls
the module through the WebAssembly build. The forms modules are listed in
`packages/forms-core/CLAUDE.md`.

| `packages/core/src` | Ports |
|---|---|
| `account_key.rs` | `account-key.ts` |
| `base32.rs` | `base32.ts` |
| `recovery.rs` | `recovery.ts` |
| `account_code.rs` | `account-code.ts`: the code of an account with no email, in the recovery code's format, with its two frozen domain strings and no Argon2 |
| `pow.rs` | `pow.ts`: the signup puzzle. Its header is the definition of the bytes hashed, which the API reimplements because it may not link this crate; the `pow` vectors hold the two equal |
| `passkey.rs` | `passkey.ts` |
| `pad.rs` | `pad.ts` (no wrapper: the core pads inside the string helpers) |
| `wrap.rs` | `wrap.ts` |
| `symmetric.rs` | `encryptWithKey`, `decryptWithKey` and their byte forms in `seal.ts` |
| `seal.rs` | `sealBox`, `unsealBox` and their byte forms in `seal.ts` |
| `keys.rs` | Key generation in `keys.ts`, and the generic derivations the form keys are built from (the form functions themselves are krypta-forms-core's `keys.rs`) |
| `sharing.rs` | `sharing.ts`: the account sharing key, and sealing and opening a grant of an object's two keys, which any product sharing an object with a member needs |
| `encoding.rs`, `secret.rs`, `error.rs` | Rust only: base64url without padding and JavaScript's whitespace set, `SecretKey`, `Error` |

## Places where a literal port would have been wrong

Each of these is covered by a test under `tests/` (the byte-order-mark address
by a vector entry as well), and each is a trap for a
future edit that "tidies" the Rust into its idiomatic form:

- **Whitespace is JavaScript's, not Rust's.** `canonical_email` must equal
  `email.trim().toLowerCase()`, and `str::trim` differs from JavaScript's
  `trim()`: Rust strips U+0085, JavaScript does not, and JavaScript strips
  U+FEFF, Rust does not. A difference changes the derived salt, and so every
  key derived from it. `is_js_whitespace` in `encoding.rs` is the JavaScript
  set, and `normalize_base32` (and so the recovery code) uses the same
  predicate.
- **The salt must be exactly 16 bytes.** `derive_unlock_key` refuses any
  other length, as libsodium's `crypto_pwhash` does. The `argon2` crate would
  accept eight or more and silently derive a key the TypeScript never could.
