import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

// Tauri: 固定端口、忽略 src-tauri 变更、构建输出 renderer-dist
export default defineConfig({
  plugins: [vue()],
  base: './',
  clearScreen: false,
  server: { port: 5173, strictPort: true, watch: { ignored: ['**/src-tauri/**'] } },
  build: { outDir: 'renderer-dist', emptyOutDir: true }
})
