import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    setupFiles: ["./test/setup.ts"],
    include: ["reference/**/*.test.ts", "test/**/*.test.ts"],
  },
});
