import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import tailwindcss from '@tailwindcss/vite'
import { resolve } from 'path'

export default defineConfig({
  plugins: [vue(), tailwindcss()],
  clearScreen: false,
  resolve: {
    alias: {
      '@': resolve(import.meta.dirname, 'src'),
      '@purdia/ui': resolve(import.meta.dirname, 'packages/ui/src/index.ts'),
      '@purdia/tailwind': resolve(import.meta.dirname, 'packages/tailwind'),
    },
  },
  server: {
    port: 5173,
    strictPort: true,
    watch: {
      ignored: ['**/src-tauri/**'],
    },
  },
})
