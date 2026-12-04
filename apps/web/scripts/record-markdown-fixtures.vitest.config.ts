import { defineConfig } from "vitest/config"

export default defineConfig({
  test: {
    include: ["lib/form-markdown.test.ts"],
    // The parser runs in the crypto core, which test/setup.ts readies.
    setupFiles: ["test/setup.ts", "scripts/record-markdown-fixtures.setup.ts"],
  },
})
