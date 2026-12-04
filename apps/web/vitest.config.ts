import { configDefaults, defineConfig } from "vitest/config"

// Vitest's defaults (the Node environment, its usual include and exclude),
// plus one setup file that readies the crypto core before any test runs. The
// e2e directory holds Playwright specs: the `test:unit` script leaves it out,
// and so does this file, because a project's own exclude replaces the one
// given on the command line.
//
// Two files must start with nothing ready, because they check what a page
// opened in a fresh tab does: the recovery code input (/recover) and reading
// a markdown file (New form). They run as a project of their own without the
// setup.
const UNREADY = [
  "lib/recovery-code-input.test.ts",
  "lib/form-markdown-file.cold.test.ts",
]

export default defineConfig({
  test: {
    projects: [
      {
        extends: true,
        test: {
          name: "unit",
          exclude: [...configDefaults.exclude, "e2e/**", ...UNREADY],
          setupFiles: ["test/setup.ts"],
        },
      },
      {
        extends: true,
        test: { name: "unready", include: UNREADY },
      },
    ],
  },
})
