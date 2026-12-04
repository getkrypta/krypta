// Records the core's parser; regenerate only when the format deliberately
// changes, and review the diff.
//
// The fixtures in packages/forms-core/tests/markdown/fixtures.json were first
// recorded from the TypeScript parser, which the Rust port was written
// against and then replaced. parseFormMarkdown in lib/form-markdown.ts now
// calls the core, so a run records the core reading its own behaviour back:
// it can no longer catch a regression in the core, only write down a change.
// Runs form-markdown.test.ts once under a fixed time zone with every
// parseFormMarkdown call recorded (see the setup file beside this).
import { spawnSync } from "node:child_process"
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import path from "node:path"
import { fileURLToPath } from "node:url"

const webRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..")
const out = path.resolve(
  webRoot,
  "../../packages/forms-core/tests/markdown/fixtures.json"
)
const dir = mkdtempSync(path.join(tmpdir(), "markdown-fixtures-"))
const raw = path.join(dir, "raw.json")

try {
  const run = spawnSync(
    "bunx",
    [
      "vitest",
      "run",
      "--config",
      "scripts/record-markdown-fixtures.vitest.config.ts",
    ],
    {
      cwd: webRoot,
      stdio: "inherit",
      env: {
        ...process.env,
        TZ: "America/New_York",
        MARKDOWN_FIXTURES_RAW: raw,
      },
    }
  )
  if (run.status !== 0) throw new Error("the suite failed; nothing was written")

  const seen = new Set<string>()
  const cases = (JSON.parse(readFileSync(raw, "utf8")) as unknown[]).filter(
    (c) => {
      const key = JSON.stringify(c)
      if (seen.has(key)) return false
      seen.add(key)
      return true
    }
  )
  mkdirSync(path.dirname(out), { recursive: true })
  writeFileSync(out, JSON.stringify(cases, null, 2) + "\n")
  console.log(`wrote ${cases.length} cases to ${out}`)
} finally {
  rmSync(dir, { recursive: true, force: true })
}
