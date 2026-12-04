<script setup lang="ts">
import { ref } from 'vue'
import { api, type User } from '../api'
import Icon from './Icon.vue'
import GatewayGraphic from './GatewayGraphic.vue'

const props = defineProps<{ notice: string }>()
const emit = defineEmits<{ login: [user: User] }>()
const identifier = ref('')
const password = ref('')
const reveal = ref(false)
const busy = ref(false)
const error = ref('')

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
  <main class="login-shell">
    <section class="login-brand" aria-label="关于 Aivexis">
      <div class="brand-lockup"><img src="/mark.svg" width="42" height="42" alt="" /><span>Aivexis<small>企业 AI 网关</small></span></div>
      <div class="brand-story">
        <div class="eyebrow green"><span class="signal-dot"></span> CONTROL PLANE <span class="hairline"></span> 01</div>
        <h1>统一接入。<br /><em>有序治理。</em></h1>
        <p>从同一个控制台管理企业 AI 网关的访问权限。</p>
        <div class="art-board"><GatewayGraphic /></div>
      </div>
      <div class="brand-foot"><span>01 / IDENTITY & ACCESS</span><span>ENTERPRISE WORKSPACE</span></div>
    </section>
    <section class="login-main" aria-labelledby="login-title">
      <div class="login-top"><Icon name="shield" :size="16" /> 私有工作空间</div>
      <form class="login-form" aria-labelledby="login-title" @submit.prevent="submit">
        <div class="login-glyph"><Icon name="lock" :size="21" /></div>
        <div class="eyebrow">WORKSPACE ACCESS</div>
        <h2 id="login-title">登录控制台</h2>
        <p class="intro">使用组织管理员分配的企业账号继续。</p>
        <p v-if="props.notice && !error" class="feedback success" role="status">{{ props.notice }}</p>
        <p v-if="error" class="feedback danger" role="alert">{{ error }}</p>
        <!-- 用户名和邮箱共用登录字段，保留密码管理器识别并避免浏览器拦截非邮箱账号。 -->
        <label class="field">登录账号<input v-model="identifier" name="username" type="text" placeholder="用户名或工作邮箱" autocomplete="username" autocapitalize="none" spellcheck="false" maxlength="254" required /></label>
        <label class="field" for="login-password">密码</label>
        <div class="password-field">
          <input id="login-password" v-model="password" name="password" :type="reveal ? 'text' : 'password'" placeholder="输入账号密码" autocomplete="current-password" required />
          <button class="icon-button" type="button" :aria-label="reveal ? '隐藏密码' : '显示密码'" @click="reveal = !reveal"><Icon :name="reveal ? 'eyeoff' : 'eye'" :size="19" /></button>
        </div>
        <button class="primary login-submit" :disabled="busy">{{ busy ? '正在登录…' : '进入控制台' }}<Icon name="arrow" :size="18" /></button>
        <div class="login-help">忘记密码？请联系组织管理员重置。</div>
      </form>
      <div class="login-footer"><span>AIVEXIS / CONSOLE</span><span>仅限授权成员</span></div>
    </section>
  </main>
</template>
