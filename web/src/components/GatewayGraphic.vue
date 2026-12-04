<script setup lang="ts">
defineProps<{ compact?: boolean }>()
</script>

<template>
  <!-- 自绘网络拓扑仅作品牌插图，不暗示已有模型或实时监控数据。 -->
  <svg class="gateway-art" :class="{ compact }" viewBox="0 0 600 400" fill="none" aria-hidden="true" focusable="false">
    <defs>
      <pattern id="grid-gateway" width="25" height="25" patternUnits="userSpaceOnUse"><path d="M25 0H0V25" stroke="#d6f3da" stroke-opacity=".08" /></pattern>
      <radialGradient id="orb-halo"><stop stop-color="#8dd9a0" stop-opacity=".22"/><stop offset="1" stop-color="#8dd9a0" stop-opacity="0"/></radialGradient>
      <linearGradient id="core-face" x1="230" y1="120" x2="370" y2="270" gradientUnits="userSpaceOnUse"><stop stop-color="#345d4c"/><stop offset="1" stop-color="#16362d"/></linearGradient>
    </defs>
    <path fill="url(#grid-gateway)" d="M0 0h600v400H0z"/>
    <circle cx="300" cy="198" r="191" fill="url(#orb-halo)"/>
    <g stroke="#a5d6ab" stroke-opacity=".29"><circle cx="300" cy="198" r="156" stroke-dasharray="3 7"/><circle cx="300" cy="198" r="128"/><circle cx="300" cy="198" r="100"/><path d="M300 26v345M114 198h372" stroke-dasharray="4 7"/><path d="M27 59h24m-12-12v24m510 270h24m-12-12v24M47 340h18m-9-9v18m474-302h18m-9-9v18"/></g>
    <g stroke="#c6eccc" stroke-opacity=".72" stroke-width="1.4"><path d="M81 108h104l58 60m-158 119h112l54-58m268-123H420l-64 65m158 116H409l-60-60m-49 45v65"/><rect x="52" y="92" width="70" height="32" rx="8" fill="#203f35"/><rect x="49" y="271" width="70" height="32" rx="8" fill="#203f35"/><rect x="478" y="90" width="70" height="32" rx="8" fill="#203f35"/><rect x="480" y="271" width="70" height="32" rx="8" fill="#203f35"/></g>
    <g fill="#c7edc9" font-family="monospace" font-size="11" letter-spacing="1"><text x="66" y="112">MODEL</text><text x="62" y="291">CLIENT</text><text x="493" y="110">ROUTE</text><text x="491" y="291">POLICY</text></g>
    <g fill="#f0b183"><circle cx="185" cy="108" r="4"/><circle cx="409" cy="287" r="4"/><circle cx="300" cy="337" r="4"/></g>
    <g fill="#c1eac5"><circle cx="197" cy="287" r="4"/><circle cx="420" cy="106" r="4"/></g>
    <path d="M300 113l77 43v85l-77 43-77-43v-85l77-43Z" fill="#112d26" stroke="#9aca9e" stroke-width="1.5"/>
    <path d="M300 125l66 37v73l-66 37-66-37v-73l66-37Z" fill="url(#core-face)" stroke="#c1eac5" stroke-opacity=".37"/>
    <path d="M267 224l33-55 33 55m-54-19h42m-21-36v55" stroke="#d7f5d7" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>
    <text x="300" y="367" fill="#a1bdae" text-anchor="middle" font-family="monospace" font-size="10" letter-spacing="3">AIVEXIS / CONTROL PLANE</text>
  </svg>
</template>
