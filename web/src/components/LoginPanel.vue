<script setup lang="ts">
import { ref } from 'vue'
import brandMark from '../assets/mark-login.svg'
import { api, type User } from '../api'
import Icon from './Icon.vue'
import LoginBackdrop from './LoginBackdrop.vue'

const props = defineProps<{ notice: string }>()
const emit = defineEmits<{ login: [user: User] }>()
const identifier = ref('')
const password = ref('')
const reveal = ref(false)
const busy = ref(false)
const error = ref('')
const motionPaused = ref(false)

// 键盘在表单内部切换焦点时继续暂停；只有焦点真正离开登录区才恢复动效。
function resumeIfLeaving(event: FocusEvent) {
  const next = event.relatedTarget
  if (!(next instanceof Node) || !(event.currentTarget as HTMLElement).contains(next)) motionPaused.value = false
}

async function submit() {
  if (busy.value) return
  busy.value = true
  error.value = ''
  try {
    const user = await api<User>('/auth/login', 'POST', { identifier: identifier.value, password: password.value })
    emit('login', user)
  } catch (e) {
    error.value = e instanceof Error ? e.message : '登录失败，请重试。'
  } finally {
    busy.value = false
    password.value = ''
  }
}
</script>

<template>
  <div class="login-stage" @focusin="motionPaused = true" @focusout="resumeIfLeaving">
    <LoginBackdrop :paused="motionPaused" />
    <!-- 登录页自身是可键盘操作的滚动区；软键盘或短视口下仍能访问全部表单内容。 -->
    <main class="login-main local-scroll" tabindex="0" aria-labelledby="login-title">
      <div class="login-content">
        <header class="login-heading">
          <div class="brand-lockup login-brand"><img :src="brandMark" width="40" height="40" alt="" /> Aivexis</div>
          <h1 id="login-title">登录控制台</h1>
        </header>
        <form class="login-form" aria-labelledby="login-title" @submit.prevent="submit">
          <p v-if="props.notice && !error" class="feedback success" role="status">{{ props.notice }}</p>
          <p v-if="error" class="feedback danger" role="alert">{{ error }}</p>
          <!-- 用户名和邮箱共用登录字段，保留密码管理器识别并避免浏览器拦截非邮箱账号。 -->
          <label class="field">账号<input v-model="identifier" name="username" type="text" placeholder="用户名或工作邮箱" autocomplete="username" autocapitalize="none" spellcheck="false" maxlength="254" required /></label>
          <div class="field">
            <label for="login-password">密码</label>
            <div class="password-field">
              <input id="login-password" v-model="password" name="password" :type="reveal ? 'text' : 'password'" autocomplete="current-password" required />
              <button class="icon-button" type="button" :aria-label="reveal ? '隐藏密码' : '显示密码'" @click="reveal = !reveal"><Icon :name="reveal ? 'eyeoff' : 'eye'" :size="19" /></button>
            </div>
          </div>
          <button type="submit" class="primary login-submit" :disabled="busy">{{ busy ? '正在登录…' : '登录' }}</button>
        </form>
        <p class="login-help">忘记密码？请联系管理员。</p>
      </div>
    </main>
  </div>
</template>
