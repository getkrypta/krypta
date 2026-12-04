// Fails when a built bundle still carries libsodium.js or noble.
//
//   bun packages/crypto/test/bundle-check.ts <dir>
//
// Exits 1 if any file under <dir> contains one of the strings below, and
// names each file and string it found. Exits 2 when <dir> is missing, empty
// or unreadable, so exit 1 always means a library was found. Every string
// was confirmed present in the web app's client chunks while it still
// shipped both libraries, so an empty result means they are gone rather
// than that the strings were wrong.
// The landing page copy says "ML-KEM-768", so the bare algorithm name is not
// on the list; the library's own error messages are.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const SIGNATURES = [
  // libsodium.js: its name (in its module paths and error messages) and its
  // initialisation export.
  "libsodium",
  "sodium_init",
  // @noble/post-quantum: error messages from its ML-KEM and hybrid modules.
  "combineKEMS requires at least one KEM",
  "SampleNTT: unaligned block",
  "ML-KEM.decapsulate",
];

function* files(dir: string): Generator<string> {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) yield* files(path);
    else if (entry.isFile()) yield path;
  }
}

const dir = process.argv[2];
if (!dir) {
  console.error("usage: bun packages/crypto/test/bundle-check.ts <dir>");
  process.exit(2);
}

const signatures = SIGNATURES.map((text) => ({ text, bytes: Buffer.from(text) }));
let scanned = 0;
const found: string[] = [];
try {
  for (const path of files(dir)) {
    scanned += 1;
    const contents = readFileSync(path);
    for (const { text, bytes } of signatures) {
      if (contents.includes(bytes)) found.push(`${path}: ${text}`);
    }
  }
} catch {
  // Exit 1 means only that a library was found, so an unreadable tree is a
  // usage error like a missing argument.
  console.error(`Could not read ${dir}; nothing was checked.`);
  process.exit(2);
}

if (scanned === 0) {
  console.error(`No files under ${dir}; nothing was checked.`);
  process.exit(2);
}
if (found.length > 0) {
  console.error(`libsodium.js or noble found in ${dir}:`);
  for (const line of found) console.error(`  ${line}`);
  process.exit(1);
}
console.log(`No libsodium.js or noble in ${scanned} files under ${dir}.`);
