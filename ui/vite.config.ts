import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vitest/config';

const bridge = 'http://127.0.0.1:4711';

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: {
    port: 4710,
    strictPort: true,
    // Only used in a plain browser, together with `cargo run -p cho-dev-bridge`.
    proxy: { '/api': bridge, '/book': bridge },
  },
  build: { target: 'safari17', chunkSizeWarningLimit: 1500 },
  test: { environment: 'jsdom' },
});
