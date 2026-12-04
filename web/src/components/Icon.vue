<script setup lang="ts">
defineProps<{ name: string; size?: number }>()
// 原生描边图标：统一比例，装饰图标交给按钮外的文字或 aria-label 命名。
const paths: Record<string, string> = {
  arrow: 'M4 12h15m-6-6 6 6-6 6', diagonal: 'M6 18 18 6M8 6h10v10',
  grid: 'M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z',
  people: 'M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2m20 0v-2a4 4 0 0 0-3-3.9M13 7a4 4 0 1 1-8 0 4 4 0 0 1 8 0Zm3-3.9a4 4 0 0 1 0 7.8',
  shield: 'M12 22s7-3.5 7-10V5l-7-3-7 3v7c0 6.5 7 10 7 10Zm-3-10 2 2 4-4',
  lock: 'M7 11V7a5 5 0 0 1 10 0v4M4 11h16v10H4zM12 15v2',
  exit: 'M10 17l5-5-5-5m5 5H3m9-9h7a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-7',
  database: 'M3 5a9 3 0 1 0 18 0 9 3 0 0 0-18 0Zm0 0v14a9 3 0 0 0 18 0V5M3 12a9 3 0 0 0 18 0',
  pulse: 'M2 12h5l3-7 4 14 3-7h5', network: 'M8 6h8M8 18h8M6 8v8m12-8v8M4 4h4v4H4zm12 0h4v4h-4zM4 16h4v4h-4zm12 0h4v4h-4z',
  eye: 'M2 12s3.5-6 10-6 10 6 10 6-3.5 6-10 6-10-6-10-6Zm13 0a3 3 0 1 1-6 0 3 3 0 0 1 6 0Z',
  eyeoff: 'M3 3l18 18M9 6.4a11 11 0 0 1 3-.4c6.5 0 10 6 10 6a15 15 0 0 1-3.2 3.6M6.2 7.8C3.5 9.5 2 12 2 12s3.5 6 10 6c1.5 0 2.9-.3 4-.8',
  organization: 'M9 3h6v5H9zM3 16h6v5H3zm12 0h6v5h-6zM12 8v4m-6 4v-4h12v4',
  folder: 'M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1z',
  person: 'M3 21v-2a4 4 0 0 1 4-4h10a4 4 0 0 1 4 4v2M16 7a4 4 0 1 1-8 0 4 4 0 0 1 8 0z',
  chevron: 'm9 5 7 7-7 7',
  plus: 'M12 5v14M5 12h14', search: 'M16 10a6 6 0 1 1-12 0 6 6 0 0 1 12 0Zm-1.8 4.2L20 20', close: 'm6 6 12 12M18 6 6 18',
  check: 'm5 12 4 4L19 6', clock: 'M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0ZM12 6v6l4 2',
}
</script>

<template>
  <svg :width="size ?? 20" :height="size ?? 20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path :d="paths[name]" /></svg>
</template>
