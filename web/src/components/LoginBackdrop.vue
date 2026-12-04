<script setup lang="ts">
// 固定的装饰拓扑：网关汇聚请求，再向不同模型节点分发。不读取任何真实路由、用量或状态。
type Trace = [path: string, period?: number, delay?: number]
const networks: { side: 'gateway' | 'models'; traces: Trace[]; taps: [number, number][] }[] = [
  {
    side: 'gateway',
    traces: [
      ['M0 132H90L196 238', 5.8, -2.1],
      ['M0 252H196', 4.6, -.8],
      ['M0 372H90L196 266', 6.2, -4.2],
      ['M90 58H142L222 138V212', 6.8, -3.9],
      ['M250 292V330L327 407H452', 6.4, -2.7],
      ['M276 238H318L382 174H522', 6, -3.2],
      ['M276 252H354L410 308H560'],
      ['M236 292V374L277 415V486'],
      ['M0 192H80L140 252'],
      ['M75 452H147L222 377V292'],
    ],
    taps: [[90, 58], [90, 132], [140, 252], [90, 372], [75, 452], [277, 486], [452, 407], [522, 174]],
  },
  {
    side: 'models',
    traces: [
      ['M27 198H133L193 258H289', 5.4, -1.6],
      ['M84 312H170L224 258', 5.9, -3.2],
      ['M322 225V194L398 118H442', 5.6, -4.1],
      ['M355 258H459', 4.3, -2.3],
      ['M322 291V322L398 398H442', 6.1, -3.4],
      ['M460 100V86L486 60H560'],
      ['M495 258H560'],
      ['M460 416L512 468H560'],
      ['M371 145H297L261 109H192'],
      ['M371 371H289L266 394H198'],
    ],
    taps: [[84, 312], [133, 198], [224, 258], [192, 109], [371, 145], [371, 371], [198, 394], [512, 468]],
  },
]
</script>

<template>
  <!-- 纯装饰层独立于登录表单，不进入无障碍树、不接收点击，也不参与滚动。 -->
  <div class="login-backdrop" aria-hidden="true">
    <div class="routing-grid"></div>
    <svg v-for="{ side, traces, taps } in networks" :key="side"
      class="routing-field" :class="`routing-field--${side}`" viewBox="0 0 560 520" fill="none" focusable="false">
      <template v-for="[d, period, delay] in traces" :key="d">
        <path :d="d" class="routing-trace" vector-effect="non-scaling-stroke" />
        <!-- 归一化长度后让光包沿现有折线移动，保持连线与节点的位置稳定。 -->
        <path v-if="period" :d="d" class="routing-packet" pathLength="1000" vector-effect="non-scaling-stroke"
          :style="{ animationDuration: `${period}s`, animationDelay: `${delay}s` }" />
      </template>
      <circle v-for="[x, y] in taps" :key="`${x}-${y}`" :cx="x" :cy="y" r="3.3" class="routing-tap" />

      <g v-if="side === 'gateway'" transform="translate(236 252)">
        <circle r="60" class="routing-orbit" />
        <circle r="52" class="routing-halo" />
        <path d="M-40-14h8m-8 14h8m-8 14h8M32-14h8m-8 14h8M-14-40v8m14-8v8m14-8v8M-14 32v8m14-8v8m14-8v8" class="routing-pins" />
        <rect x="-32" y="-32" width="64" height="64" rx="12" class="routing-node" />
        <rect x="-24" y="-24" width="48" height="48" rx="8" class="routing-node-inner" />
        <path d="M-14-10h6l8 10h14m-28 10h6L0 0" class="routing-glyph" />
        <circle cx="-14" cy="-10" r="2.5" class="routing-port" />
        <circle cx="-14" cy="10" r="2.5" class="routing-port" />
        <circle cx="14" r="2.5" class="routing-port" />
      </g>
      <g v-else>
        <g transform="translate(322 258)">
          <circle r="62" class="routing-orbit" />
          <circle r="51" class="routing-halo" />
          <rect x="-27" y="-27" width="54" height="54" rx="10" transform="rotate(45)" class="routing-node" />
          <path d="M-14 8 0-12 14 8ZM-14 8h28" class="routing-glyph" />
          <circle cy="-12" r="2.6" class="routing-port" />
          <circle cx="-14" cy="8" r="2.6" class="routing-port" />
          <circle cx="14" cy="8" r="2.6" class="routing-port" />
        </g>
        <g v-for="[x, y] in [[460, 118], [477, 258], [460, 398]]" :key="y" :transform="`translate(${x} ${y})`">
          <rect x="-18" y="-18" width="36" height="36" rx="7" class="routing-node" />
          <path d="M-8-6h16M-8 0h16M-8 6h16" class="routing-glyph" />
          <circle cx="5" cy="-6" r="2" class="routing-port" />
          <circle cx="-3" r="2" class="routing-port" />
          <circle cx="3" cy="6" r="2" class="routing-port" />
        </g>
      </g>
    </svg>
  </div>
</template>

<style scoped>
.login-backdrop { position: absolute; inset: 0; overflow: hidden; pointer-events: none; color: var(--accent); }
.routing-grid {
  position: absolute;
  inset: 0;
  background-image: radial-gradient(circle, currentColor .7px, transparent 1.1px);
  background-size: 24px 24px;
  opacity: .17;
  mask-image: radial-gradient(ellipse 64% 72% at center, transparent 35%, #000 94%);
}

/* 两侧图形朝表单方向渐隐，左右高度错开，避免边缘形成硬切线。 */
.routing-field { position: absolute; display: block; inline-size: min(45vw, 800px); }
.routing-field--gateway { inset-block-start: 54%; inset-inline-start: -2.5%; transform: translateY(-50%); mask-image: linear-gradient(to right, #000 72%, transparent 100%); }
.routing-field--models { inset-block-start: 45%; inset-inline-end: -2.5%; transform: translateY(-50%); mask-image: linear-gradient(to left, #000 76%, transparent 100%); }
.routing-trace { stroke: currentColor; stroke-width: 1; opacity: .30; stroke-linejoin: round; }
.routing-tap { fill: var(--paper); stroke: currentColor; stroke-opacity: .46; stroke-width: 1; }
.routing-pins { stroke: currentColor; stroke-width: 1.4; opacity: .55; }
.routing-node { fill: var(--paper); stroke: currentColor; stroke-width: 1.2; stroke-opacity: .56; }
.routing-node-inner { fill: var(--accent-soft); }
.routing-glyph { stroke: currentColor; stroke-width: 1.3; stroke-linecap: round; stroke-linejoin: round; opacity: .76; }
.routing-port { fill: currentColor; opacity: .76; }
.routing-orbit { stroke: currentColor; stroke-width: .8; stroke-dasharray: 2 5; opacity: .33; }
.routing-halo {
  stroke: currentColor;
  stroke-width: 1;
  opacity: .18;
  animation: login-routing-breathe 5.6s ease-in-out infinite alternate;
  animation-play-state: var(--login-motion-state, running);
}
.routing-field--models .routing-halo { animation-delay: -2.6s; }
.routing-packet {
  stroke: currentColor;
  stroke-width: 2.8;
  stroke-linecap: round;
  stroke-dasharray: 19 981;
  opacity: .85;
  animation: login-routing-send 5s linear infinite;
  animation-play-state: var(--login-motion-state, running);
}
@keyframes login-routing-send { from { stroke-dashoffset: 1020; } to { stroke-dashoffset: 19; } }
@keyframes login-routing-breathe { from { opacity: .14; } to { opacity: .47; } }

@media (max-width: 820px) {
  /* 窄屏改为上下对角构图，给全宽表单留出不被图形穿过的中心区。 */
  .routing-field { inline-size: min(110vw, 560px); }
  .routing-field--gateway { inset-block-start: 0; inset-inline-start: -12%; transform: translateY(-30%); }
  .routing-field--models { inset-block-start: auto; inset-block-end: 0; inset-inline-end: -10%; transform: translateY(31%); }
  .routing-grid { background-size: 20px 20px; }
}

/* 系统请求减少动态效果时仅显示静态拓扑，不传输光包。 */
@media (prefers-reduced-motion: reduce) {
  .routing-halo { animation: none; }
  .routing-packet { display: none; animation: none; }
}
</style>
