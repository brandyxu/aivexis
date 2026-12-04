<script setup lang="ts">
// 相邻曲线的控制点逐步拉开，形成有疏密变化的线束；挂载时生成几何，动画不重复计算路径。
const contours = Array.from({ length: 12 }, (_, i) => (
  `M-120 ${387 + i * 11} C40 ${320 + i * 13} 153 ${463 + i * 10} 326 ${382 + i * 12}`
    + ` S554 ${112 + i * 13} 730 ${116 + i * 12} S956 ${262 + i * 14} 1080 ${163 + i * 12}`
))
const fields = ['upper', 'lower'] as const
const signalLines = [3, 8] as const
</script>

<template>
  <!-- 纯装饰层不会进入无障碍树、接收点击或参与表单的滚动布局。 -->
  <div class="login-backdrop" aria-hidden="true">
    <div class="signal-grid"></div>
    <div v-for="field in fields" :key="field" class="signal-field" :class="`signal-field--${field}`">
      <svg class="signal-drift" viewBox="0 0 960 560" fill="none" focusable="false">
        <path v-for="d in contours" :key="d" :d="d" class="signal-contour" vector-effect="non-scaling-stroke" />
        <!-- 归一化路径长度，让亮段沿既有曲线移动，而不是闪烁或改变表单周围的亮度。 -->
        <path v-for="line in signalLines" :key="line" :d="contours[line]" class="signal-pulse" pathLength="1000" vector-effect="non-scaling-stroke" />
      </svg>
    </div>
  </div>
</template>

<style scoped>
.login-backdrop {
  position: absolute;
  inset: 0;
  overflow: hidden;
  pointer-events: none;
  color: var(--accent);
}

.signal-grid {
  position: absolute;
  inset: 0;
  background-image: radial-gradient(circle, currentColor .75px, transparent 1.15px);
  background-size: 24px 24px;
  opacity: .18;
  mask-image: radial-gradient(ellipse 66% 67% at center, transparent 38%, #000 94%);
}

.signal-field {
  position: absolute;
  inline-size: clamp(510px, 72vw, 1120px);
  /* 线束靠近画面内侧时渐隐；旋转后的下方线束沿相反方向渐隐。 */
  mask-image: linear-gradient(to right, transparent, #000 25%);
}
.signal-field--upper { inset-block-start: -13%; inset-inline-end: -8%; }
.signal-field--lower { inset-block-end: -13%; inset-inline-start: -8%; transform: rotate(180deg); }

.signal-drift {
  display: block;
  inline-size: 100%;
  overflow: visible;
  animation: login-signal-drift 17s ease-in-out infinite alternate;
  animation-play-state: var(--login-motion-state, running);
}
.signal-field--lower .signal-drift { animation-delay: -8s; }
.signal-contour { stroke: currentColor; stroke-width: 1; opacity: .24; }
.signal-pulse {
  stroke: currentColor;
  stroke-width: 1.65;
  stroke-linecap: round;
  stroke-dasharray: 22 978;
  opacity: .48;
  animation: login-signal-flow 19s linear -5s infinite;
  animation-play-state: var(--login-motion-state, running);
}
.signal-pulse:last-child { animation-delay: -13s; }
.signal-field--lower .signal-pulse:not(:last-child) { animation-delay: -9s; }

@keyframes login-signal-drift { to { transform: translate(24px, -17px); } }
@keyframes login-signal-flow { from { stroke-dashoffset: 1000; } to { stroke-dashoffset: 0; } }

@media (max-width: 600px) {
  .signal-field--upper { inset-block-start: -11%; inset-inline-end: -18%; }
  .signal-field--lower { inset-block-end: -11%; inset-inline-start: -18%; }
  .signal-grid { background-size: 20px 20px; }
}

/* 系统要求减少动态效果时，保留静态线条，不播放漂移或流光。 */
@media (prefers-reduced-motion: reduce) {
  .signal-drift { animation: none; }
  .signal-pulse { display: none; animation: none; }
}
</style>
