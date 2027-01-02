import { svelte } from "@sveltejs/vite-plugin-svelte";
import { svelteTesting } from "@testing-library/svelte/vite";
import { defineConfig } from "vitest/config";

export default defineConfig({
  // The Svelte plugin otherwise searches process.cwd() for the Svelte packages Vitest must inline.
  root: import.meta.dirname,
  plugins: [svelte({ configFile: false }), svelteTesting()],
  test: {
    environment: "jsdom",
    setupFiles: ["./test/setup.ts"],
    include: ["{primitives,patterns,providers}/**/*.test.ts"],
  },
});
