// Fails when a route other than the creator pages loads the forms module.
//
//   bun packages/crypto/test/forms-bundle-check.ts <.next dir>
//
// The forms module (`@krypta/crypto/forms`, the markdown reader and form
// creation) is kept out of the module every page loads so that a respondent's
// page and the sign-in pages do not download it. This reads the routes' first
// load chunks from Next's `diagnostics/route-bundle-stats.json`, follows every
// chunk those chunks name (which is how a lazily loaded chunk is reached), and
// exits 1 naming each route outside ALLOWED that reaches a chunk carrying the
// module's glue. Exits 2 when the build output is missing or unreadable, when
// no chunk carries the glue at all, or when a creator page does not reach it,
// so exit 1 always means a route was found and a pass cannot come from a
// signature or a chunk path that stopped matching.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

// `/dashboard` duplicates a form, `/dashboard/new` creates and imports one.
const ALLOWED = new Set(["/dashboard", "/dashboard/new"]);
// The wasm-bindgen glue's own name, in its import of the generated module.
const SIGNATURE = "krypta_core_forms_wasm";
const CHUNK_PREFIX = ".next/static/chunks/";

const next = process.argv[2];
if (!next) {
  console.error("usage: bun packages/crypto/test/forms-bundle-check.ts <.next dir>");
  process.exit(2);
}

let routes: { route: string; firstLoadChunkPaths: string[] }[];
const chunks = new Map<string, string>();
try {
  routes = JSON.parse(
    readFileSync(join(next, "diagnostics/route-bundle-stats.json"), "utf8"),
  );
  const dir = join(next, "static/chunks");
  for (const name of readdirSync(dir, { recursive: true })) {
    const path = String(name);
    if (path.endsWith(".js")) chunks.set(path, readFileSync(join(dir, path), "utf8"));
  }
} catch {
  console.error(`Could not read the build output under ${next}; nothing was checked.`);
  process.exit(2);
}

const carrying = new Set(
  [...chunks].filter(([, text]) => text.includes(SIGNATURE)).map(([name]) => name),
);
if (routes.length === 0 || carrying.size === 0) {
  console.error(`No routes, or no chunk carrying ${SIGNATURE}, under ${next}; nothing was checked.`);
  process.exit(2);
}

function reachable(firstLoad: string[]): Set<string> {
  const seen = new Set<string>();
  const queue = firstLoad.map((path) =>
    path.startsWith(CHUNK_PREFIX) ? path.slice(CHUNK_PREFIX.length) : path,
  );
  while (queue.length > 0) {
    const name = queue.pop()!;
    const text = chunks.get(name);
    if (text === undefined || seen.has(name)) continue;
    seen.add(name);
    for (const other of chunks.keys()) {
      if (!seen.has(other) && text.includes(other)) queue.push(other);
    }
  }
  return seen;
}

const found: string[] = [];
const allowedReached = new Set<string>();
for (const { route, firstLoadChunkPaths } of routes) {
  const hits = [...reachable(firstLoadChunkPaths)].filter((name) => carrying.has(name));
  if (ALLOWED.has(route)) {
    if (hits.length > 0) allowedReached.add(route);
  } else if (hits.length > 0) {
    found.push(`${route}: ${hits.join(", ")}`);
  }
}

// The creator pages are the positive control: if the walk cannot find the
// module from them, it cannot find it from anywhere, and a pass would mean
// nothing (for example after Next changes how it writes chunk paths).
const unreached = [...ALLOWED].filter((route) => !allowedReached.has(route));
if (unreached.length > 0) {
  console.error(
    `The forms module was not found from ${unreached.join(" or ")}, so the walk cannot be trusted; nothing was checked.`,
  );
  process.exit(2);
}

if (found.length > 0) {
  console.error("The forms module reaches routes outside the creator pages:");
  for (const line of found) console.error(`  ${line}`);
  process.exit(1);
}
console.log(
  `The forms module reaches no route but ${[...ALLOWED].join(" and ")} (${routes.length} routes checked).`,
);
