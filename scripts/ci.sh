#!/usr/bin/env bash
#
# The single definition of "does this pass". CI invokes this script rather than
# re-listing the steps, so the two cannot drift apart.
#
#   scripts/ci.sh prepare       start the dev stack, bootstrap Garage, write apps/api/.env
#   scripts/ci.sh static        fmt, lint, types, unit tests, build, the Rust client core
#   scripts/ci.sh audit         dependency audits, Rust and npm
#   scripts/ci.sh integration   every API integration suite and Playwright e2e,
#                               against test servers it starts and stops itself
#   scripts/ci.sh integration-api / integration-e2e   either half on its own,
#                               against servers already running on 8080 and 3000
#   scripts/ci.sh images        build both Docker images and boot each one
#   scripts/ci.sh version vX.Y.Z  every manifest and lockfile names that release
#   scripts/ci.sh               static, audit and integration
#
# `static` needs `prepare` to have run: its unit tests open real Postgres,
# Redis and S3 connections, and the S3 credentials live in apps/api/.env. Its
# Rust client core checks (apps/cli, packages/core and packages/forms-core)
# need only a toolchain,
# plus the wasm32-unknown-unknown target and wasm-bindgen 0.2.130 for the
# browser's build of the core, which the web steps need too.
# `integration` needs `prepare` to have run and ports 8090 and 3010 free: it
# writes apps/api/.env.test, starts an API and a production web build of its
# own on those ports against a separate database (krypta_test), and stops
# them when done, so the developer's servers, .env and data are untouched.
# `integration-api` and `integration-e2e` are what the GitHub workflow calls
# after starting its own servers on 8080 and 3000 with apps/api/.env; locally
# they need the dev servers up (the API half needs only the API).
# `images` needs Docker and the dev stack's Postgres and
# Redis; it is not part of the default run because a Rust image build takes
# minutes, so it is its own job in the workflow and its own command locally.
# `audit` needs nothing running. It is apart from `static` because its result
# changes without the code changing: an advisory published today fails it on a
# commit that passed yesterday, and inside `static` that read as every open
# pull request being broken at once.

set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
API="$ROOT/apps/api"
CLI="$ROOT/apps/cli"
WEB="$ROOT/apps/web"
COMPOSE="$ROOT/infra/docker/docker-compose.dev.yml"

# What the integration suites run against. These defaults are the dev
# servers on 8080 and 3000 with apps/api/.env, which is what the GitHub
# workflow starts before calling integration-api and integration-e2e. A
# local `integration` or `all` switches them to servers of its own (see
# start_test_servers), so it never touches the developer's.
ENV_FILE="$API/.env"
API_URL="http://localhost:8080"
WEB_URL="http://localhost:3000"
API_RUN_DIR="$API"
TEST_API_PORT=8090
TEST_WEB_PORT=3010

# RustSec advisories with no available fix, reviewed and accepted, for the API's
# lockfile. Anything not listed here fails the build, so a new advisory is not silently absorbed.
#
#   RUSTSEC-2026-0459  SQLite CVE in libsqlite3-sys, fixed in 0.39. The lockfile
#                      lists it under sqlx-sqlite, which no enabled feature
#                      builds (`cargo tree -i sqlx-sqlite` prints nothing), and
#                      sqlx 0.9.0 still caps it below 0.38.
CARGO_AUDIT_IGNORE=(
  RUSTSEC-2026-0459
)

# npm advisories with no available fix, reviewed and accepted, on the same
# terms as the list above. Empty at present.
WEB_AUDIT_IGNORE=()

# RustSec advisories accepted for the client core's lockfile (apps/cli). Kept
# apart from the API's list because the stale-entry check runs per lockfile: an
# id listed for one would read as stale against the other, which never carried
# it. An entry needs a reason recorded here, as above.
#
#   RUSTSEC-2026-0724  zbus stops reading from D-Bus after a message with an
#                      unknown header field, so another program on the same
#                      Linux machine can make a keychain call fail. It exposes
#                      no secret. Fixed in zbus 6.9.0, which keyring 4.2.0, the
#                      newest stable release, does not accept; keyring 5 does,
#                      and is still an alpha.
CLI_AUDIT_IGNORE=(
  RUSTSEC-2026-0724
)

FAILED=()
STEP=0
# Each step is numbered and timed, so a long run shows where it is and a slow
# step shows what it cost. Output streams as the step produces it; piping this
# script through a pager or `tail` buffers all of that until the end.
run() {
  local label="$1"
  shift
  STEP=$((STEP + 1))
  local started=$SECONDS
  printf '\n\033[1m▶ [%d] %s\033[0m\n' "$STEP" "$label"
  if "$@"; then
    printf '\033[32m✓ [%d] %s\033[0m (%ds)\n' "$STEP" "$label" "$((SECONDS - started))"
  else
    printf '\033[31m✗ [%d] %s\033[0m (%ds)\n' "$STEP" "$label" "$((SECONDS - started))"
    FAILED+=("$label")
  fi
}

# Fails when an accepted advisory no longer appears in a report made without
# the ignore list. Once a fix lands upstream nothing else would notice, and the
# entry would sit in the list for good, covering for a dependency that may
# drift back into the vulnerable range. $1 is that report; the rest are the
# ignored ids.
check_ignores_still_apply() {
  local report="$1"
  shift
  local stale=0
  for id in "$@"; do
    if ! grep -qF -- "$id" <<<"$report"; then
      printf '\033[31m%s no longer applies: remove it and its reason from the ignore list in scripts/ci.sh\033[0m\n' "$id"
      stale=1
    fi
  done
  return "$stale"
}

# The stale check runs only after a passing audit, so a failed fetch cannot
# report every ignore as stale.
web_audit() {
  local args=()
  for id in ${WEB_AUDIT_IGNORE[@]+"${WEB_AUDIT_IGNORE[@]}"}; do args+=(--ignore="$id"); done
  (cd "$WEB" && bun audit ${args[@]+"${args[@]}"}) || return 1
  check_ignores_still_apply "$(cd "$WEB" && bun audit 2>&1)" ${WEB_AUDIT_IGNORE[@]+"${WEB_AUDIT_IGNORE[@]}"}
}

# $1 is the directory holding the Cargo.lock, the rest are the ignored ids.
cargo_audit() {
  local dir="$1" args=()
  shift
  for id in "$@"; do args+=(--ignore "$id"); done
  # The ${x[@]+...} form keeps an empty list from tripping `set -u` on the bash
  # 3.2 that macOS ships.
  (cd "$dir" && cargo audit ${args[@]+"${args[@]}"}) || return 1
  check_ignores_still_apply "$(cd "$dir" && cargo audit --no-fetch 2>&1)" "$@"
}

# cargo does not load apps/api/.env (only the running binary does, through
# dotenvy), so every test that opens its own Postgres connection reads the URL
# from this process. Without it such a test panics on a clean shell and the
# suite reports a failure that is nothing to do with the code.
export_database_url() {
  if [ -z "${DATABASE_URL:-}" ] && [ -f "$ENV_FILE" ]; then
    DATABASE_URL="$(dotenv_value DATABASE_URL)"
    export DATABASE_URL
  fi
}

# One unquoted value from the settings the suites run against (ENV_FILE), for
# a test process cargo starts without reading that file. The second argument
# names another file.
dotenv_value() {
  grep -m1 "^$1=" "${2:-$ENV_FILE}" 2>/dev/null | cut -d= -f2-
}

# A refused connection has to be caught here: the Redis client's connection
# manager retries indefinitely, so a test that opens one against a stopped
# stack waits forever rather than failing. Uses bash's own /dev/tcp so the
# check needs no extra tool.
require_port() {
  local host="$1" port="$2" name="$3"
  if ! (exec 3<>"/dev/tcp/$host/$port") 2>/dev/null; then
    printf '\033[31m✗ %s is not reachable at %s:%s\033[0m\n' "$name" "$host" "$port"
    printf '  Start it first: ./scripts/ci.sh prepare\n'
    FAILED+=("$name not running")
    return 1
  fi
}

# Runs the Garage CLI inside the dev stack's container.
garage_cli() {
  docker compose -f "$COMPOSE" exec -T garage /garage "$@"
}

# garage.toml is gitignored because it holds secrets, so a fresh clone or
# runner has none and the garage container cannot start. Every placeholder in
# the example becomes its own random hex value. Hex rather than base64, which
# can contain '/' and would need escaping wherever it is substituted.
write_garage_config() {
  local target="$ROOT/infra/docker/garage.toml"
  [ -f "$target" ] && return 0
  local line out=""
  while IFS= read -r line; do
    case "$line" in
      *REPLACE_WITH_OUTPUT_OF_openssl_rand_*)
        line="${line%%REPLACE_WITH_OUTPUT_OF_openssl_rand_*}$(openssl rand -hex 32)\""
        ;;
    esac
    out+="$line"$'\n'
  done <"$ROOT/infra/docker/garage.toml.example"
  printf '%s' "$out" >"$target"
}

# The bucket and a key pair the API can use, written into apps/api/.env.
# Idempotent: a laid-out node, an existing bucket and a key Garage already
# knows are each left alone, so running this on a working laptop changes
# nothing. A key filled in .env that Garage does not know (its volume was
# wiped) is imported again under the same pair, so .env never changes.
bootstrap_garage() {
  # Captured first: under pipefail, grep -q closing the pipe early could fail
  # the CLI with SIGPIPE and silently skip the layout.
  local status
  status="$(garage_cli status)" || return 1
  if grep -q 'NO ROLE ASSIGNED' <<<"$status"; then
    local node_id
    node_id="$(garage_cli node id -q | cut -d@ -f1)"
    garage_cli layout assign -z dc1 -c 1G "$node_id" || return 1
    garage_cli layout apply --version 1 || return 1
  fi
  garage_cli bucket info krypta >/dev/null 2>&1 || garage_cli bucket create krypta || return 1

  local env_file="$API/.env"
  [ -f "$env_file" ] || cp "$API/.env.example" "$env_file"
  if grep -q '^S3_ACCESS_KEY=$' "$env_file"; then
    # Imported rather than created so the values are known here without
    # parsing the CLI's human-readable output.
    local key_id secret
    key_id="GK$(openssl rand -hex 12)"
    secret="$(openssl rand -hex 32)"
    garage_cli key import --yes -n "krypta-api-$key_id" "$key_id" "$secret" >/dev/null || return 1
    garage_cli bucket allow --read --write --owner krypta --key "$key_id" >/dev/null || return 1
    sed -i.bak \
      -e "s/^S3_ACCESS_KEY=\$/S3_ACCESS_KEY=$key_id/" \
      -e "s/^S3_SECRET_KEY=\$/S3_SECRET_KEY=$secret/" \
      "$env_file" && rm -f "$env_file.bak"
  else
    local key_id secret
    key_id="$(dotenv_value S3_ACCESS_KEY "$env_file")"
    # key info prints the secret, so its output is discarded; only the exit
    # status is read, and it is nonzero for a key Garage does not have.
    if ! garage_cli key info "$key_id" >/dev/null 2>&1; then
      secret="$(dotenv_value S3_SECRET_KEY "$env_file")"
      printf 'Garage has no key %s; importing the pair from apps/api/.env\n' "$key_id"
      # stdout carries the secret; stderr carries the reason an import failed.
      # Garage refuses an id it has ever held, even one since deleted, so this
      # recovers a wiped volume but not a deleted key.
      if ! garage_cli key import --yes -n "krypta-api-$key_id" "$key_id" "$secret" >/dev/null; then
        printf 'Garage would not import %s. If that key was deleted rather than its volume\n' "$key_id"
        printf 'wiped, empty S3_ACCESS_KEY and S3_SECRET_KEY in apps/api/.env and run prepare again.\n'
        return 1
      fi
    fi
    # Idempotent, and covers a key that exists but lost its bucket grant.
    garage_cli bucket allow --read --write --owner krypta --key "$key_id" >/dev/null || return 1
  fi
}

# Every place the product records its version, one "where version" pair per
# line. krypta is one product shipped as one release, so they all carry the
# same number: the API reports its Cargo version on the admin health page, and
# the private workspaces and the Rust client core match it so a tag names one
# thing. Every lockfile is read too, because bun does not rewrite a workspace's version when only the
# version changes and would keep the old one indefinitely. Workspaces are
# found by glob rather than listed, so a new package is covered without an
# edit here.
recorded_versions() {
  printf 'apps/api/Cargo.toml %s\n' \
    "$(grep -m1 '^version = "' "$API/Cargo.toml" | cut -d'"' -f2)"
  printf 'apps/api/Cargo.lock %s\n' \
    "$(awk '/^name = "api"$/ { getline; print; exit }' "$API/Cargo.lock" | cut -d'"' -f2)"
  # The client core's workspace root and its four members (the core, the forms
  # core and the two browser modules) share the release number, and their one
  # lockfile records all of them.
  printf 'apps/cli/Cargo.toml %s\n' \
    "$(grep -m1 '^version = "' "$CLI/Cargo.toml" | cut -d'"' -f2)"
  printf 'packages/core/Cargo.toml %s\n' \
    "$(grep -m1 '^version = "' "$ROOT/packages/core/Cargo.toml" | cut -d'"' -f2)"
  printf 'apps/cli/Cargo.lock(krypta-cli) %s\n' \
    "$(awk '/^name = "krypta-cli"$/ { getline; print; exit }' "$CLI/Cargo.lock" | cut -d'"' -f2)"
  printf 'apps/cli/Cargo.lock(krypta-core) %s\n' \
    "$(awk '/^name = "krypta-core"$/ { getline; print; exit }' "$CLI/Cargo.lock" | cut -d'"' -f2)"
  printf 'packages/forms-core/Cargo.toml %s\n' \
    "$(grep -m1 '^version = "' "$ROOT/packages/forms-core/Cargo.toml" | cut -d'"' -f2)"
  printf 'apps/cli/Cargo.lock(krypta-forms-core) %s\n' \
    "$(awk '/^name = "krypta-forms-core"$/ { getline; print; exit }' "$CLI/Cargo.lock" | cut -d'"' -f2)"
  printf 'packages/crypto/wasm/Cargo.toml %s\n' \
    "$(grep -m1 '^version = "' "$ROOT/packages/crypto/wasm/Cargo.toml" | cut -d'"' -f2)"
  printf 'apps/cli/Cargo.lock(krypta-core-wasm) %s\n' \
    "$(awk '/^name = "krypta-core-wasm"$/ { getline; print; exit }' "$CLI/Cargo.lock" | cut -d'"' -f2)"
  printf 'packages/crypto/wasm-forms/Cargo.toml %s\n' \
    "$(grep -m1 '^version = "' "$ROOT/packages/crypto/wasm-forms/Cargo.toml" | cut -d'"' -f2)"
  printf 'apps/cli/Cargo.lock(krypta-core-forms-wasm) %s\n' \
    "$(awk '/^name = "krypta-core-forms-wasm"$/ { getline; print; exit }' "$CLI/Cargo.lock" | cut -d'"' -f2)"
  local manifest name
  for manifest in "$ROOT"/apps/*/package.json "$ROOT"/packages/*/package.json; do
    name="$(grep -m1 '^  "name": "' "$manifest" | cut -d'"' -f4)"
    printf '%s %s\n' "${manifest#"$ROOT"/}" \
      "$(grep -m1 '^  "version": "' "$manifest" | cut -d'"' -f4)"
    printf 'bun.lock(%s) %s\n' "$name" \
      "$(awk -v key="\"name\": \"$name\"," 'index($0, key) { getline; print; exit }' \
        "$ROOT/bun.lock" | cut -d'"' -f4)"
  done
  # The published images a self-hoster is told to run.
  local file image
  for file in .env.example docker-compose.local.yml; do
    for image in krypta-api krypta-web; do
      printf 'infra/docker/%s(%s) %s\n' "$file" "$image" \
        "$(sed -nE "s#.*ghcr\.io/getkrypta/$image:([0-9A-Za-z.-]+).*#\1#p" "$ROOT/infra/docker/$file")"
    done
  done
}

# With a tag, every recorded version must be that tag's. Without one, they
# must merely agree with each other, which is what the static gate asks on
# every push so a half-finished bump fails before anyone tags it. The release
# workflow runs the tagged form against the pushed tag, so a tag cut by hand
# without scripts/release.sh still cannot publish images whose admin page
# reports a different version from the one they are tagged with.
check_versions() {
  local tag="${1:-}" want
  if [ -n "$tag" ]; then
    if ! [[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
      printf '\033[31m✗ %s is not a release tag such as v0.2.0\033[0m\n' "$tag"
      return 1
    fi
    want="${tag#v}"
  else
    want="$(grep -m1 '^version = "' "$API/Cargo.toml" | cut -d'"' -f2)"
  fi
  local where have status=0
  while read -r where have; do
    if [ "$have" != "$want" ]; then
      printf '\033[31m✗ %s records %s, expected %s\033[0m\n' "$where" "${have:-nothing}" "$want"
      status=1
    fi
  done < <(recorded_versions)
  return $status
}

prepare_stack() {
  run "stack: garage config" write_garage_config
  run "stack: services up" docker compose -f "$COMPOSE" up -d --wait
  run "stack: garage bootstrap" bootstrap_garage
}

# The reverse of the core's own vector tests: the core writes values from the
# committed vectors and the TypeScript package opens them. Together the two
# directions are what "byte-identical" means.
core_output_opens_in_typescript() {
  local out
  out="$(mktemp)" || return 1
  if (cd "$CLI" && cargo run -q -p krypta-forms-core --example emit_vectors -- \
    "$ROOT/packages/crypto/vectors/v1.json" "$out") &&
    (cd "$ROOT/packages/crypto" && KRYPTA_CORE_OUTPUT="$out" bun run test core-output); then
    rm -f "$out"
  else
    rm -f "$out"
    return 1
  fi
}

# The API stores and moves ciphertext and must never be able to decrypt it. The
# client core opens keys and grants, so it may not appear anywhere in the API's
# dependency tree, direct or transitive. Checked on the resolved tree rather
# than by grepping the manifest, so an indirect dependency is caught too. The
# krypta-core prefix covers the browser builds, krypta-core-wasm and
# krypta-core-forms-wasm, as well; krypta-forms-core is named on its own,
# because it opens member grants and does not share the prefix.
# apps/api/src/accounts is everything about a person rather than a product
# (sign-in, sessions, passkeys, recovery, admin, billing), and a product
# module such as apps/api/src/forms may import it but never the reverse, so a
# second product can sit beside forms on the same accounts. Billing's check
# that its SQL count of open forms agrees with form_is_open lives in
# forms/quota_agreement.rs for that reason.
accounts_do_not_import_products() {
  local found
  found="$(grep -rln 'crate::forms' "$API/src/accounts" || true)"
  if [[ -n "$found" ]]; then
    printf '\033[31mapps/api/src/accounts imports a product module:\033[0m\n%s\n' "$found"
    return 1
  fi
}

api_does_not_link_core() {
  local tree
  tree="$(cd "$API" && cargo tree --all-features --target all --prefix none)" || return 1
  if grep -qE '^krypta-(core|forms-core)\b' <<<"$tree"; then
    printf '\033[31mapps/api depends on krypta-core, krypta-forms-core or a browser build of them, which open keys the server must never hold\033[0m\n'
    return 1
  fi
}

static_checks() {
  # SQLx checks every query at compile time against the committed `.sqlx`
  # metadata when this is set, and against a live database when it is not.
  # It must be set here and not only in the GitHub workflow: the compile is
  # meant to consult the committed metadata and never a live database, and
  # without it a stopped dev stack fails clippy with hundreds of "error
  # communicating with database" lines instead of the one named failure
  # require_port gives.
  export SQLX_OFFLINE=true
  run "versions: every manifest agrees" check_versions
  run "rust: fmt"        bash -c "cd '$API' && cargo fmt -- --check"
  # Warnings are failures here. The alternative is a build that is permanently
  # yellow, which trains everyone to stop reading it.
  run "rust: clippy"     bash -c "cd '$API' && cargo clippy --all-targets -- -D warnings"
  # forms::notifications's tests share the database and a global sweep query
  # (LIMIT 200 over form_members), so parallel test threads stamp each other's
  # fixtures' last_notified_at and race each other's due-member windows.
  # The session, passkey, recovery, verification and quota tests open real
  # Redis and Postgres connections, and attachments::cleanup's tests put and
  # delete real objects in the bucket, so this is the one static step with a
  # service dependency. Skipped with a named failure when one is down, rather
  # than hanging on the first connection or reporting a refused S3 request as
  # a cleanup bug.
  if require_port localhost 5433 postgres && require_port localhost 6379 redis &&
    require_port localhost 3900 garage; then
    export_database_url
    run "rust: unit tests" bash -c "cd '$API' && cargo test --bin api -- --test-threads=1"
  fi

  # The browser's copy of the core, compiled from packages/core and
  # packages/forms-core. The web
  # steps and the crypto tests import it, and their own pre-scripts would
  # build it anyway; built once here so a missing Rust target or wasm-bindgen
  # fails as one named step, with the build script's sentence saying what to
  # install.
  run "crypto: build wasm" bash -c "cd '$ROOT/packages/crypto' && bun run build:wasm"

  # The font build fails on a listed family whose package is missing, so a
  # bad family list stops here rather than at the image build.
  run "web: fonts"       bash -c "cd '$WEB' && bun run fonts:build >/dev/null"
  run "web: typecheck"   bash -c "cd '$WEB' && bun run typecheck"
  run "web: lint"        bash -c "cd '$WEB' && bun run lint"
  run "web: unit tests"  bash -c "cd '$WEB' && bun run test:unit"
  run "crypto: tests"    bash -c "cd '$ROOT/packages/crypto' && bun run test"
  run "core: fmt"        bash -c "cd '$CLI' && cargo fmt --all -- --check"
  run "core: clippy"     bash -c "cd '$CLI' && cargo clippy --workspace --all-targets -- -D warnings"
  run "core: tests"      bash -c "cd '$CLI' && cargo test --workspace"
  run "core: vectors open in typescript" core_output_opens_in_typescript
  run "api: cannot link the client core" api_does_not_link_core
  run "api: accounts never import a product" accounts_do_not_import_products
  run "web: build"       bash -c "cd '$WEB' && bun run build"
  # The browser runs the core as WebAssembly now, so libsodium and noble must
  # be gone from what it downloads, not merely unused.
  run "web: bundle carries no libsodium or noble" \
    bun "$ROOT/packages/crypto/test/bundle-check.ts" "$WEB/.next/static"
  # The markdown reader and form creation are a second wasm module so that a
  # respondent's page and the sign-in pages never download them.
  run "web: forms module only on creator pages" \
    bun "$ROOT/packages/crypto/test/forms-bundle-check.ts" "$WEB/.next"
}

# Registration is capped per IP/hour and per address/hour, and the suites need
# more than the production defaults allow, so the counters are cleared first.
# The `ratelimit:*` glob is what makes this exhaustive: it already sweeps the
# login, verify and `ratelimit:recover_start`/`ratelimit:recover_verify`
# counters, so a new limit needs no edit here, only a raised value in
# apps/api/.env if a suite would otherwise trip it.
# The mailbox is emptied too: a leftover message for a reused address would be
# read back as the current code. Otherwise the failure surfaces as a navigation
# timeout several steps later, which reads as broken product code.
clear_rate_limits() {
  docker compose -f "$COMPOSE" exec -T redis \
    redis-cli --scan --pattern 'ratelimit:*' 2>/dev/null |
    xargs -r -I{} docker compose -f "$COMPOSE" exec -T redis redis-cli DEL {} >/dev/null 2>&1
  curl -sf -X DELETE "http://localhost:8025/api/v1/messages" >/dev/null 2>&1
  return 0
}

require_service() {
  local url="$1" name="$2"
  if ! curl -sf -o /dev/null "$url"; then
    printf '\033[31m✗ %s is not reachable at %s\033[0m\n' "$name" "$url"
    printf '  Start it first: ./scripts/ci.sh prepare, then the API and web dev servers.\n'
    FAILED+=("$name not running")
    return 1
  fi
}

# The suites need the values apps/api/.env.example carries (short attachment
# and notification windows, the test hook, raised limits). A .env copied
# before those moved there is the likeliest local cause of a failure that
# looks like a product bug, so it is named before anything runs.
require_suite_env() {
  local name="${ENV_FILE#"$ROOT"/}"
  if ! grep -q '^KRYPTA_ATTACHMENT_TEST_HOOKS=1' "$ENV_FILE" 2>/dev/null; then
    printf '\033[31m✗ %s is missing the suite settings\033[0m\n' "$name"
    printf '  Compare it with apps/api/.env.example, then restart the API.\n'
    FAILED+=("$name out of date")
    return 1
  fi
  # billing_test gets its own server on 8081; the shared 8080 server this gate
  # runs the e2e suite against must have Stripe off, or the free plan's
  # ten-open-forms limit caps the Playwright account and fails full-flow.
  if grep -q '^STRIPE_SECRET_KEY=.' "$ENV_FILE" 2>/dev/null; then
    printf '\033[31m✗ %s has Stripe configured\033[0m\n' "$name"
    printf '  Comment out the STRIPE lines in %s for this gate, then restart the API.\n' "$name"
    FAILED+=("$name has billing enabled")
    return 1
  fi
}

# admin_test claims the bootstrap admin and resets the claim when it is done,
# so on a database with a real admin it would silently unclaim that account.
require_no_instance_admin() {
  local admins database
  database="$(dotenv_value DATABASE_URL)"
  database="${database##*/}"
  admins="$(docker compose -f "$COMPOSE" exec -T postgres \
    psql -U krypta -d "${database:-krypta}" -tAc 'SELECT count(*) FROM users WHERE instance_admin')"
  if [ "$admins" != "0" ]; then
    printf '\033[31m✗ admin_test needs a database with no instance admin; this one has %s\033[0m\n' "$admins"
    printf '  The suite needs a database with no instance admin, and no test run leaves one behind,\n'
    printf '  so this is an account someone promoted. Demote it, or run the suite on another database.\n'
    FAILED+=("admin integration (database already has an admin)")
    return 1
  fi
}

# billing_test needs an API with Stripe configured, and the e2e suite needs
# one without (the free plan's ten-form limit would break it), so this suite
# gets its own server on 8081 for its duration. Dummy values suffice: nothing
# calls Stripe, and the secret is only ever used as HMAC key bytes, so its
# format is not checked. The process environment wins over apps/api/.env.
# The cleanup and notification sweep intervals are set to an hour so this
# second server does not also reap attachments and mail response notifications
# against the same database the 8080 server already sweeps.
BILLING_WEBHOOK_SECRET="whsec_ci_integration_only"
billing_suite() {
  (cd "$API" && cargo build --bin api) || return 1
  (
    cd "$API_RUN_DIR" &&
      PORT=8081 \
      STRIPE_SECRET_KEY=sk_test_ci \
      STRIPE_WEBHOOK_SECRET="$BILLING_WEBHOOK_SECRET" \
      STRIPE_PORTAL_RETURN_URL=http://localhost:3000/dashboard/settings \
      STRIPE_PRICE_MONTHLY=price_ci_monthly \
      STRIPE_PRICE_YEARLY=price_ci_yearly \
      ATTACHMENT_CLEANUP_INTERVAL_SECONDS=3600 \
      RESPONSE_NOTIFY_SWEEP_INTERVAL_SECONDS=3600 \
      exec "$API/target/debug/api"
  ) >/tmp/krypta-billing-api.log 2>&1 &
  local pid=$!
  local i ready=1
  for i in $(seq 1 60); do
    if curl -sf -o /dev/null http://localhost:8081/health; then
      ready=0
      break
    fi
    sleep 1
  done
  local status=1
  if [ $ready -eq 0 ]; then
    (cd "$API" && TEST_API_BASE=http://localhost:8081 STRIPE_WEBHOOK_SECRET="$BILLING_WEBHOOK_SECRET" \
      cargo test --test billing_test -- --test-threads=1)
    status=$?
  else
    printf 'billing API did not answer on 8081 within 60s\n'
  fi
  kill "$pid" 2>/dev/null
  wait "$pid" 2>/dev/null
  return $status
}

# The two halves share nothing but the stack, so CI runs them as parallel jobs
# on separate runners; `integration` runs both, one after the other.
api_integration_checks() {
  require_service "$API_URL/health" "api" || return
  require_service "http://localhost:8025/api/v1/messages" "mailpit" || return
  require_suite_env || return

  # The test targets compile against the committed .sqlx metadata, the same as
  # the static gate, so a fresh runner's database is never consulted by rustc.
  export SQLX_OFFLINE=true
  # Several suites connect to Postgres directly rather than through the API.
  export_database_url

  run "rust: health integration" bash -c "cd '$API' && cargo test --test health_test"
  run "rust: migrations integration" bash -c "cd '$API' && cargo test --test migrations_test -- --test-threads=1"
  clear_rate_limits
  # admin_test runs first: it asserts the admin count exactly, and
  # sharing_test briefly promotes a throwaway user (demoted again when that
  # test ends, even on failure). It also rewrites the registration and login
  # limits the shared API
  # reads from instance_settings, from its own environment, and cargo does not
  # load apps/api/.env, so the raised values are passed through explicitly or
  # every later suite runs against the lower defaults the test falls back to.
  if require_no_instance_admin; then
    run "rust: admin integration" bash -c "cd '$API' && \
      REGISTER_RATE_LIMIT_PER_HOUR='$(dotenv_value REGISTER_RATE_LIMIT_PER_HOUR)' \
      LOGIN_RATE_LIMIT_PER_MINUTE='$(dotenv_value LOGIN_RATE_LIMIT_PER_MINUTE)' \
      cargo test --test admin_test -- --test-threads=1"
  fi
  clear_rate_limits
  run "rust: auth integration" bash -c "cd '$API' && cargo test --test auth_test -- --test-threads=1"
  clear_rate_limits
  # It counts up to the server's limit, and would read .env's otherwise.
  run "rust: private accounts integration" bash -c "cd '$API' && \
    PASSKEY_RATE_LIMIT_PER_MINUTE='$(dotenv_value PASSKEY_RATE_LIMIT_PER_MINUTE)' \
    cargo test --test code_account_test -- --test-threads=1"
  clear_rate_limits
  run "rust: account conversion integration" bash -c "cd '$API' && cargo test --test convert_test -- --test-threads=1"
  clear_rate_limits
  run "rust: email verification integration" bash -c "cd '$API' && cargo test --test email_verify_test -- --test-threads=1"
  clear_rate_limits
  run "rust: totp integration" bash -c "cd '$API' && cargo test --test totp_test -- --test-threads=1"
  clear_rate_limits
  run "rust: passkey integration" bash -c "cd '$API' && cargo test --test passkey_test -- --test-threads=1"
  clear_rate_limits
  run "rust: forms integration" bash -c "cd '$API' && cargo test --test forms_test -- --test-threads=1"
  clear_rate_limits
  run "rust: takedown integration" bash -c "cd '$API' && cargo test --test takedown_test -- --test-threads=1"
  clear_rate_limits
  run "rust: grades integration" bash -c "cd '$API' && cargo test --test grades_test -- --test-threads=1"
  clear_rate_limits
  run "rust: attachments integration" bash -c "cd '$API' && cargo test --test attachments_test -- --test-threads=1"
  clear_rate_limits
  run "rust: recovery integration" bash -c "cd '$API' && cargo test --test recovery_test -- --test-threads=1"
  clear_rate_limits
  run "rust: recovery code regeneration integration" bash -c "cd '$API' && cargo test --test recovery_code_regen_test -- --test-threads=1"
  clear_rate_limits
  run "rust: sharing integration" bash -c "cd '$API' && cargo test --test sharing_test -- --test-threads=1"
  clear_rate_limits
  run "rust: link invitations integration" bash -c "cd '$API' && cargo test --test link_invitation_test -- --test-threads=1"
  clear_rate_limits
  run "rust: notifications integration" bash -c "cd '$API' && cargo test --test notifications_test -- --test-threads=1"
  clear_rate_limits
  run "rust: billing integration" billing_suite
}

e2e_checks() {
  require_service "$API_URL/health" "api" || return
  require_service "$WEB_URL/" "web" || return
  require_service "http://localhost:8025/api/v1/messages" "mailpit" || return
  require_suite_env || return

  clear_rate_limits
  # E2E_SHARD (for example 2/3) runs one slice of the suite, as each CI shard
  # does; unset, the whole suite runs, as it always has locally.
  local shard_args=""
  if [ -n "${E2E_SHARD:-}" ]; then
    shard_args="--shard=$E2E_SHARD"
  fi
  run "web: e2e${E2E_SHARD:+ (shard $E2E_SHARD)}" bash -c "cd '$WEB' && bunx playwright test --reporter=line --workers=1 $shard_args"
}

# The images a self-hoster runs. Building is necessary and not sufficient:
# a logging silence once survived a clean build and needed a boot to catch,
# so each image is started and polled, and this helper is shared by both
# boots: start the container, poll the given URL until it answers, and print
# the container's tail and remove it if it never does.
boot_container() {
  local name="$1" url="$2"
  shift 2
  docker rm -f "$name" >/dev/null 2>&1 || true
  docker run -d --name "$name" "$@" >/dev/null || return 1
  local i
  for i in $(seq 1 60); do
    if curl -sf -o /dev/null "$url"; then
      return 0
    fi
    sleep 1
  done
  printf '%s did not answer at %s within 60s. State: ' "$name" "$url"
  # A process that dies before its first log line leaves the tail empty, so
  # the state and exit code are what tell a crash from a hang.
  docker inspect -f '{{.State.Status}} exit={{.State.ExitCode}} oom={{.State.OOMKilled}} {{.State.Error}}' "$name" 2>&1
  printf 'Last log lines:\n'
  docker logs --tail 40 "$name" 2>&1 | sed 's/^/  /'
  docker rm -f "$name" >/dev/null
  return 1
}

# Runs a command inside a booted container, then removes it either way.
probe_and_remove() {
  local name="$1"
  shift
  docker exec "$name" "$@"
  local status=$?
  docker rm -f "$name" >/dev/null
  return $status
}

# The API runs on the dev stack's network against its Postgres and Redis, on the
# test database: booting applies this branch's migrations and starts the
# background sweeps, which must not reach the developer's data. Any S3 values will do: boot constructs the client and contacts
# nothing.
api_image_boots() {
  create_test_database || return 1
  boot_container krypta-ci-api http://127.0.0.1:8090/health \
    --network krypta-dev_default -p 127.0.0.1:8090:8080 \
    -e DATABASE_URL=postgres://krypta:krypta_dev_password@postgres:5432/krypta_test \
    -e REDIS_URL=redis://redis:6379 \
    -e S3_ENDPOINT=http://garage:3900 -e S3_ACCESS_KEY=ci -e S3_SECRET_KEY=ci -e S3_BUCKET=krypta \
    -e SMTP_HOST=mailpit -e SMTP_PORT=1025 -e SMTP_TLS=none \
    -e MAIL_FROM='krypta <no-reply@localhost>' \
    -e WEBAUTHN_RP_ID=localhost -e WEBAUTHN_ORIGIN=http://localhost:3000 \
    krypta-api:ci || return 1
  # The same command docker-compose.yml uses as its healthcheck.
  probe_and_remove krypta-ci-api ./api healthcheck
}

web_image_boots() {
  boot_container krypta-ci-web http://127.0.0.1:3090/ \
    -p 127.0.0.1:3090:3000 krypta-web:ci || return 1
  # The same command docker-compose.yml uses as its healthcheck.
  probe_and_remove krypta-ci-web bun -e \
    "fetch('http://127.0.0.1:3000/').then(r => process.exit(r.ok ? 0 : 1), () => process.exit(1))"
}

image_checks() {
  if ! docker info >/dev/null 2>&1; then
    printf '\033[31m✗ docker is not running\033[0m\n'
    FAILED+=("docker not running")
    return
  fi
  require_port localhost 5433 postgres && require_port localhost 6379 redis || return

  run "image: api build" docker build -q -t krypta-api:ci "$API"
  run "image: web build" docker build -q -t krypta-web:ci -f "$WEB/Dockerfile" "$ROOT"

  run "image: api boots" api_image_boots
  run "image: web boots" web_image_boots
}

# A local `integration` runs against servers of its own rather than the
# developer's: an API on $TEST_API_PORT and a production build of the web app
# on $TEST_WEB_PORT, both reading apps/api/.env.test, which points at its own
# database (krypta_test). The dev stack's Redis, Garage and Mailpit are
# shared; the suites use unique accounts and object names, and clearing the
# rate limits between suites resets the developer's counters too, which is
# harmless. The file is written fresh on every run from .env.example, so it
# never drifts, with only the S3 key pair taken from apps/api/.env.
write_test_env() {
  local key secret
  key="$(dotenv_value S3_ACCESS_KEY "$API/.env")"
  secret="$(dotenv_value S3_SECRET_KEY "$API/.env")"
  if [ -z "$key" ] || [ -z "$secret" ]; then
    printf 'apps/api/.env has no S3 key pair; run ./scripts/ci.sh prepare first\n'
    return 1
  fi
  {
    printf '# Written by scripts/ci.sh for local integration runs; edits are lost.\n'
    printf '# Change apps/api/.env.example instead.\n\n'
    sed -e "s#^PORT=.*#PORT=$TEST_API_PORT#" \
      -e 's#^\(DATABASE_URL=.*\)/krypta$#\1/krypta_test#' \
      -e "s#^WEB_BASE_URL=.*#WEB_BASE_URL=http://localhost:$TEST_WEB_PORT#" \
      -e "s#^WEBAUTHN_ORIGIN=.*#WEBAUTHN_ORIGIN=http://localhost:$TEST_WEB_PORT#" \
      -e "s#^S3_ACCESS_KEY=.*#S3_ACCESS_KEY=$key#" \
      -e "s#^S3_SECRET_KEY=.*#S3_SECRET_KEY=$secret#" \
      "$API/.env.example"
  } >"$API/.env.test"
  grep -q '/krypta_test$' "$API/.env.test" || {
    printf 'could not point .env.test at krypta_test; check DATABASE_URL in .env.example\n'
    return 1
  }
}

create_test_database() {
  local exists
  exists="$(docker compose -f "$COMPOSE" exec -T postgres \
    psql -U krypta -d krypta -tAc "SELECT 1 FROM pg_database WHERE datname = 'krypta_test'")" || return 1
  [ "$exists" = "1" ] && return 0
  docker compose -f "$COMPOSE" exec -T postgres psql -U krypta -d krypta -qc 'CREATE DATABASE krypta_test'
}

wait_for() {
  local url="$1" pid="$2" log="$3" i
  for i in $(seq 1 90); do
    curl -sf -o /dev/null "$url" && return 0
    if ! kill -0 "$pid" 2>/dev/null; then
      printf '%s exited before answering; last lines of %s:\n' "$url" "$log"
      tail -n 20 "$log"
      return 1
    fi
    sleep 1
  done
  printf '%s did not answer within 90s\n' "$url"
  return 1
}

TEST_API_PID=""
TEST_WEB_PID=""
stop_test_servers() {
  [ -n "$TEST_WEB_PID" ] && kill "$TEST_WEB_PID" 2>/dev/null && wait "$TEST_WEB_PID" 2>/dev/null
  [ -n "$TEST_API_PID" ] && kill "$TEST_API_PID" 2>/dev/null && wait "$TEST_API_PID" 2>/dev/null
  [ "$API_RUN_DIR" != "$API" ] && rm -rf "$API_RUN_DIR"
  TEST_API_PID=""
  TEST_WEB_PID=""
  return 0
}

start_test_servers() {
  require_port localhost 5433 postgres && require_port localhost 6379 redis || return 1
  local port
  for port in "$TEST_API_PORT" "$TEST_WEB_PORT"; do
    if (exec 3<>"/dev/tcp/localhost/$port") 2>/dev/null; then
      printf 'port %s is in use; the test servers need it free\n' "$port"
      return 1
    fi
  done
  write_test_env && create_test_database || return 1
  (cd "$API" && cargo build --bin api) || return 1

  # The API reads .env from its working directory and lets nothing in that
  # file override the process environment. Run from apps/api it would read
  # the developer's .env, Stripe keys included, so it runs from a directory
  # whose only .env is the test one.
  # A DATABASE_URL already in the environment wins over that file, for the
  # server and for every suite, and the static checks export the development
  # one. Without this a full run signs up its accounts in the developer's data.
  DATABASE_URL="$(dotenv_value DATABASE_URL "$API/.env.test")"
  export DATABASE_URL
  case "$DATABASE_URL" in
    */krypta_test) ;;
    *) printf 'refusing to run the suites on a database other than krypta_test\n'; return 1 ;;
  esac
  API_RUN_DIR="$(mktemp -d)"
  ln -s "$API/.env.test" "$API_RUN_DIR/.env"
  trap stop_test_servers EXIT
  (cd "$API_RUN_DIR" && exec "$API/target/debug/api") >/tmp/krypta-test-api.log 2>&1 &
  TEST_API_PID=$!
  wait_for "http://localhost:$TEST_API_PORT/health" "$TEST_API_PID" /tmp/krypta-test-api.log || return 1

  # NEXT_PUBLIC_API_BASE is compiled into the client bundle, so the web app
  # is built for this API rather than reusing a build made for 8080.
  local api_base="http://localhost:$TEST_API_PORT/api/v1"
  (cd "$WEB" && NEXT_PUBLIC_API_BASE="$api_base" bun run build) || return 1
  (cd "$WEB" && NEXT_PUBLIC_API_BASE="$api_base" exec bunx next start -p "$TEST_WEB_PORT") \
    >/tmp/krypta-test-web.log 2>&1 &
  TEST_WEB_PID=$!
  wait_for "http://localhost:$TEST_WEB_PORT/" "$TEST_WEB_PID" /tmp/krypta-test-web.log || return 1

  ENV_FILE="$API/.env.test"
  API_URL="http://localhost:$TEST_API_PORT"
  WEB_URL="http://localhost:$TEST_WEB_PORT"
  export TEST_API_BASE="$API_URL"
  # The passkey tests sign for this origin, and would read .env's otherwise.
  export WEBAUTHN_ORIGIN="$WEB_URL"
  export PLAYWRIGHT_BASE_URL="$WEB_URL"
  export PLAYWRIGHT_API_BASE="$api_base"
}

# Both suites, against the test servers, which stop afterwards however the
# suites end.
local_integration() {
  # `run` records a failure and carries on, so its status says nothing. The
  # suites must not: without the test servers they default to the ports of the
  # developer's own, and sign up their accounts in the developer's data.
  local failed_before=${#FAILED[@]}
  run "integration: test servers up" start_test_servers
  if [ ${#FAILED[@]} -gt "$failed_before" ]; then
    stop_test_servers
    return
  fi
  api_integration_checks
  e2e_checks
  stop_test_servers
}

audit_checks() {
  run "rust: audit" cargo_audit "$API" "${CARGO_AUDIT_IGNORE[@]}"
  run "cli: audit"  cargo_audit "$CLI" ${CLI_AUDIT_IGNORE[@]+"${CLI_AUDIT_IGNORE[@]}"}
  run "web: audit"  web_audit
}

case "${1:-all}" in
  prepare) prepare_stack ;;
  static) static_checks ;;
  audit) audit_checks ;;
  integration) local_integration ;;
  integration-api) api_integration_checks ;;
  integration-e2e) e2e_checks ;;
  images) image_checks ;;
  version) run "versions: every manifest records ${2:-the same version}" check_versions "${2:-}" ;;
  all) static_checks; audit_checks; local_integration ;;
  *) echo "usage: $0 [prepare|static|audit|integration|integration-api|integration-e2e|images|version [vX.Y.Z]|all]" >&2; exit 2 ;;
esac

printf '\n'
if [ ${#FAILED[@]} -eq 0 ]; then
  printf '\033[32mAll checks passed.\033[0m\n'
  exit 0
fi
printf '\033[31m%d check(s) failed:\033[0m\n' "${#FAILED[@]}"
printf '  - %s\n' "${FAILED[@]}"
exit 1
