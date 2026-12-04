<script setup lang="ts">
import { ref } from 'vue'
import { api } from '../api'
import Icon from './Icon.vue'

defineProps<{ forced?: boolean }>()
const emit = defineEmits<{ changed: []; failure: [error: unknown] }>()
const current = ref('')
const next = ref('')
const repeat = ref('')
const busy = ref(false)
const error = ref('')

async function submit() {
  error.value = ''
  if (busy.value) return
  if (next.value !== repeat.value) { error.value = '两次输入的新密码不一致。'; return }
  if ([...next.value].length < 12 || new TextEncoder().encode(next.value).length > 128) {
    error.value = '新密码须至少 12 个字符，且不超过 128 字节。'; return
  }
  busy.value = true
  try {
    await api('/me/password', 'POST', { current_password: current.value, new_password: next.value })
    current.value = next.value = repeat.value = ''
    emit('changed')
  } catch (e) {
    error.value = e instanceof Error ? e.message : '无法修改密码。'
    emit('failure', e)
  } finally { busy.value = false }
}
</script>

<template>
  <form class="stack-form" @submit.prevent="submit">
    <p v-if="error" class="feedback danger" role="alert">{{ error }}</p>
    <label class="field">{{ forced ? '临时密码' : '当前密码' }}<input v-model="current" type="password" autocomplete="current-password" required /></label>
    <label class="field">新密码<input v-model="next" type="password" autocomplete="new-password" placeholder="至少 12 个字符" required /></label>
    <label class="field">确认新密码<input v-model="repeat" type="password" autocomplete="new-password" required /></label>
    <button class="primary" :disabled="busy">{{ busy ? '正在更新…' : '更新密码' }}<Icon v-if="forced" name="arrow" :size="18" /></button>
  </form>
</template>
