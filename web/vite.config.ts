import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vite'

// 本地与线上同源访问 /api；开发服务器不开放独立的跨域入口。
export default defineConfig({
  plugins: [vue()],
  server: { proxy: { '/api': 'http://127.0.0.1:8081' } },
})
