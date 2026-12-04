// Compiles the Rust client core to WebAssembly and writes the JS glue next to
// it, into src/generated/ (gitignored: no wasm is ever committed). Run with
// `bun run build:wasm`. Two modules come out of one cargo build:
// krypta-core-wasm, which every page that encrypts or decrypts loads, and
// krypta-core-forms-wasm, the markdown reader and the create-form request,
// which only a form creator's pages load.
//
// With KRYPTA_WASM_PREBUILT=1 it builds nothing and only checks that an
// earlier build left its output in place. The web Docker image uses this: a
// Rust stage builds the core, the Bun stage copies the output in, and the web
// app's prebuild would otherwise try to build it again with no toolchain.
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const WASM_BINDGEN_VERSION = "0.2.130";
const TARGET = "wasm32-unknown-unknown";

const here = dirname(fileURLToPath(import.meta.url));
const packageDir = resolve(here, "..");
const workspaceDir = resolve(packageDir, "../../apps/cli");
const outDir = join(packageDir, "src/generated");
const bindgen = process.env.KRYPTA_WASM_BINDGEN || "wasm-bindgen";

function fail(message: string): never {
  console.error(message);
  process.exit(1);
}

// The crates built, by package name, and the file stem cargo and
// wasm-bindgen give each.
const CRATES = [
  { name: "krypta-core-wasm", stem: "krypta_core_wasm" },
  { name: "krypta-core-forms-wasm", stem: "krypta_core_forms_wasm" },
];

// Everything wasm-bindgen writes for the web target, for every crate, so a
// prebuilt tree that lost any of it is caught here rather than as a module
// error in the bundle.
const OUTPUTS = CRATES.flatMap(({ stem }) => [
  `${stem}.js`,
  `${stem}.d.ts`,
  `${stem}_bg.wasm`,
  `${stem}_bg.wasm.d.ts`,
]);

if (process.env.KRYPTA_WASM_PREBUILT === "1") {
  if (!OUTPUTS.every((name) => existsSync(join(outDir, name)))) {
    fail(`KRYPTA_WASM_PREBUILT is set but ${outDir} does not hold a complete build of the core.`);
  }
  console.log(`Using the prebuilt core in ${outDir}`);
  process.exit(0);
}

function run(command: string, args: string[], cwd: string) {
  return spawnSync(command, args, { cwd, encoding: "utf8" });
}

// Every check runs before anything is written, so a failed build leaves an
// earlier good build untouched.
const rustup = run("rustup", ["target", "list", "--installed"], packageDir);
if (rustup.error || rustup.status !== 0) {
  fail("rustup was not found. Install Rust from https://rustup.rs, then run: rustup target add " + TARGET);
}
if (!rustup.stdout.split("\n").some((line) => line.trim() === TARGET)) {
  fail(`The ${TARGET} Rust target is missing. Install it with: rustup target add ${TARGET}`);
}

const version = run(bindgen, ["--version"], packageDir);
if (version.error) {
  fail(
    `wasm-bindgen was not found. Install it with: cargo install wasm-bindgen-cli --version =${WASM_BINDGEN_VERSION} --locked`,
  );
}
if (version.status !== 0 || version.stdout.trim() !== `wasm-bindgen ${WASM_BINDGEN_VERSION}`) {
  fail(
    `This build needs wasm-bindgen ${WASM_BINDGEN_VERSION} exactly, to match the library it links. Install it with: cargo install wasm-bindgen-cli --version =${WASM_BINDGEN_VERSION} --locked`,
  );
}

// Panic locations embed the absolute path of every source file, which would
// serve the builder's home directory and the checkout's location to every
// visitor. Those prefixes are rewritten to neutral ones: the cargo home, the
// checkout, and the toolchain's sysroot, because with the rust-src component
// installed rustc names the standard library's sources by their path under
// it. The sysroot is asked of rustc in the workspace, so a toolchain file
// there is honoured. The flags go through
// CARGO_ENCODED_RUSTFLAGS, which keeps a path containing spaces intact and
// takes precedence over RUSTFLAGS, so flags already set in either are kept.
const repoRoot = resolve(packageDir, "../..");
const cargoHome = resolve(process.env.CARGO_HOME || join(homedir(), ".cargo"));
const existingFlags = process.env.CARGO_ENCODED_RUSTFLAGS
  ? process.env.CARGO_ENCODED_RUSTFLAGS.split("\x1f")
  : (process.env.RUSTFLAGS ?? "").split(/\s+/).filter(Boolean);
const sysroot = run("rustc", ["--print", "sysroot"], workspaceDir);
if (sysroot.error || sysroot.status !== 0) {
  fail("rustc was not found. Install Rust from https://rustup.rs");
}
const rustflags = [
  ...existingFlags,
  `--remap-path-prefix=${cargoHome}=/cargo`,
  `--remap-path-prefix=${repoRoot}=/src`,
  `--remap-path-prefix=${sysroot.stdout.trim()}=/rustc`,
];

// --locked builds exactly the crate set the committed lockfile names, which is
// the set the dependency audit checked.
const build = spawnSync(
  "cargo",
  [
    "build",
    "--locked",
    "--profile",
    "wasm",
    "--target",
    TARGET,
    ...CRATES.flatMap(({ name }) => ["-p", name]),
  ],
  {
    cwd: workspaceDir,
    stdio: "inherit",
    env: { ...process.env, CARGO_ENCODED_RUSTFLAGS: rustflags.join("\x1f") },
  },
);
if (build.error) {
  fail("cargo was not found. Install Rust from https://rustup.rs");
}
if (build.status !== 0) {
  fail("The Rust build failed; the output above says why.");
}

mkdirSync(outDir, { recursive: true });
for (const { stem } of CRATES) {
  const wasm = join(workspaceDir, "target", TARGET, "wasm", `${stem}.wasm`);
  const generate = spawnSync(bindgen, ["--target", "web", "--out-dir", outDir, wasm], {
    stdio: "inherit",
  });
  if (generate.error || generate.status !== 0) {
    fail("wasm-bindgen failed to generate the JavaScript glue; the output above says why.");
  }
}

console.log(`Wrote ${outDir}`);
