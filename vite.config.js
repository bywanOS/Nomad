import { defineConfig } from "vite";
import { resolve } from "path";

// https://vitejs.dev/config/
export default defineConfig({
  root: "src",
  publicDir: "../public",
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    target: "esnext",
    minify: true,
    rollupOptions: {
      input: {
        main: resolve(__dirname, "src/index.html"),
        workspace: resolve(__dirname, "src/workspace.html")
      }
    }
  },
  server: {
    port: 5173,
    strictPort: false,
    host: "127.0.0.1",
    watch: {
      usePolling: false
    }
  }
});
