<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { createLoginOrbit } from './loginOrbit'

const props = defineProps<{ paused: boolean }>()
const surface = ref<HTMLCanvasElement | null>(null)
let syncMotion: (() => void) | undefined
let disconnect: (() => void) | undefined

onMounted(() => {
  const canvas = surface.value
  if (!canvas) return
  // 画布不会自动继承 CSS 颜色；挂载时读取按钮同款色值，避免维护一套独立色板。
  const theme = getComputedStyle(canvas)
  const primary = theme.getPropertyValue('--accent').trim()
  const secondary = theme.getPropertyValue('--login-accent-end').trim()
  if (!primary || !secondary) return
  const orbit = createLoginOrbit(canvas, { primary, secondary })
  if (!orbit) return // 不支持 Canvas 时仍保留 CSS 的静态底图。
  const motion = window.matchMedia('(prefers-reduced-motion: reduce)')
  const forcedColors = window.matchMedia('(forced-colors: active)')
  let frame = 0, last = 0, elapsed = 0

  function render(now: number) {
    if (!last) last = now
    // 装饰动画最多约 30 帧，不占用表单输入所需的刷新预算。
    if (now - last >= 32) {
      elapsed += Math.min(now - last, 80) / 1000
      last = now
      orbit?.draw(elapsed)
    }
    frame = requestAnimationFrame(render)
  }

  function stop() {
    if (frame) cancelAnimationFrame(frame)
    frame = 0
    last = 0
  }

  syncMotion = () => {
    // 聚焦、切到后台或减少动态效果时取消调度；恢复时从原时间继续，不跳帧。
    if (props.paused || document.hidden || motion.matches || forcedColors.matches) stop()
    else if (!frame) frame = requestAnimationFrame(render)
  }

  const observer = new ResizeObserver(([entry]) => {
    if (!entry || !entry.contentRect.width || !entry.contentRect.height) return
    const { width, height } = entry.contentRect
    orbit.resize(width, height)
    orbit.draw(elapsed)
  })
  observer.observe(canvas)
  const sync = syncMotion
  motion.addEventListener('change', sync)
  forcedColors.addEventListener('change', sync)
  document.addEventListener('visibilitychange', sync)
  sync()

  disconnect = () => {
    stop()
    observer.disconnect()
    motion.removeEventListener('change', sync)
    forcedColors.removeEventListener('change', sync)
    document.removeEventListener('visibilitychange', sync)
  }
})

watch(() => props.paused, () => syncMotion?.())
onBeforeUnmount(() => disconnect?.())
</script>

<template>
  <!-- 画布只在登录页装饰背景，不接收交互，不进入无障碍树，也不读取账户或模型数据。 -->
  <div class="login-backdrop" aria-hidden="true">
    <canvas ref="surface" class="login-orbit"></canvas>
  </div>
</template>

<style scoped>
.login-backdrop {
  position: absolute;
  inset: 0;
  overflow: hidden;
  pointer-events: none;
  background:
    radial-gradient(ellipse at 84% 12%, color-mix(in srgb, var(--login-accent-end) 22%, var(--paper)), transparent 57%),
    radial-gradient(ellipse at 14% 86%, color-mix(in srgb, var(--accent) 20%, var(--paper)), transparent 58%),
    radial-gradient(ellipse at 50% 46%, var(--paper), transparent 66%);
}
.login-orbit { display: block; inline-size: 100%; block-size: 100%; }
@media (forced-colors: active) { .login-backdrop { display: none; } }
</style>
