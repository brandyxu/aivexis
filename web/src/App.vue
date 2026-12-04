<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import brandMark from './assets/mark.svg'
import { api, ApiError, displayTime, type Dashboard, type User } from './api'
import Departments from './components/Departments.vue'
import Icon from './components/Icon.vue'
import LoginPanel from './components/LoginPanel.vue'
import Members from './components/Members.vue'
import PasswordForm from './components/PasswordForm.vue'

const viewer = ref<User | null>(null)
const loading = ref(true)
const startupError = ref('')
const error = ref('')
const notice = ref('')
const profileMessage = ref('')
const name = ref('')
const busy = ref(false)
const dashboard = ref<Dashboard | null>(null)
const dashboardBusy = ref(false)
let sessionGeneration = 0
const section = ref('overview')
const content = ref<HTMLElement | null>(null)
const titles: Record<string, string> = { overview: '工作台', departments: '部门管理', members: '成员管理', account: '账号安全' }
const auditLabels: Record<string, string> = { login: '登录控制台', logout_all: '退出所有设备', profile_updated: '更新个人资料', password_changed: '修改密码', user_created: '新增成员', user_enabled: '启用成员', user_disabled: '停用成员', role_updated: '调整成员角色', password_reset: '重置成员密码', department_created: '新增部门', department_updated: '更新部门', department_deleted: '删除部门', department_member_added: '添加部门成员', department_member_removed: '移除部门成员' }
const initial = computed(() => [...(viewer.value?.name ?? 'A')][0]?.toUpperCase())
const admin = computed(() => viewer.value?.role === 'admin')
const nav = computed(() => [{ id: 'overview', icon: 'grid' }, ...(admin.value ? [{ id: 'departments', icon: 'organization' }, { id: 'members', icon: 'people' }] : []), { id: 'account', icon: 'shield' }])

function route() {
  const hash = window.location.hash.slice(1)
  section.value = nav.value.some(item => item.id === hash) ? hash : 'overview'
  error.value = profileMessage.value = ''
}
// 切换登录身份时丢弃仍在途的工作台响应，避免新账号看到上个会话的数据。
function invalidateDashboard() {
  sessionGeneration++
  dashboard.value = null
  dashboardBusy.value = false
}
function accept(user: User) {
  invalidateDashboard()
  viewer.value = user
  name.value = user.name
  notice.value = ''
  route()
  if (section.value === 'overview' && !user.must_change) void loadDashboard()
}
function failure(e: unknown) {
  if (e instanceof ApiError && e.status === 401) {
    viewer.value = null
    invalidateDashboard()
    notice.value = '会话已结束，请重新登录。'
  }
}
async function initialize() {
  loading.value = true
  startupError.value = ''
  try { accept(await api<User>('/me')) }
  catch (e) { if (!(e instanceof ApiError && e.status === 401)) startupError.value = e instanceof Error ? e.message : '无法连接。' }
  finally { loading.value = false }
}
async function loadDashboard() {
  if (dashboardBusy.value) return
  const generation = sessionGeneration
  dashboardBusy.value = true
  error.value = ''
  try {
    const data = await api<Dashboard>('/dashboard')
    if (generation === sessionGeneration) dashboard.value = data
  } catch (e) {
    if (generation !== sessionGeneration) return
    failure(e)
    error.value = e instanceof Error ? e.message : '无法加载工作台。'
  } finally {
    if (generation === sessionGeneration) dashboardBusy.value = false
  }
}
async function logout(all = false) {
  if (busy.value) return
  busy.value = true
  error.value = profileMessage.value = ''
  try {
    await api(all ? '/auth/logout-all' : '/auth/logout', 'POST')
    viewer.value = null
    invalidateDashboard()
    notice.value = all ? '已退出所有设备。' : '已安全退出。'
  } catch (e) { failure(e); error.value = e instanceof Error ? e.message : '退出失败。' }
  finally { busy.value = false }
}
async function saveProfile() {
  if (busy.value) return
  busy.value = true
  error.value = profileMessage.value = ''
  try { viewer.value = await api<User>('/me', 'PATCH', { name: name.value }); name.value = viewer.value.name; profileMessage.value = '资料已更新。' }
  catch (e) { failure(e); error.value = e instanceof Error ? e.message : '保存失败。' }
  finally { busy.value = false }
}
function passwordChanged() {
  viewer.value = null
  invalidateDashboard()
  notice.value = '密码已更新，其他会话已撤销。请用新密码登录。'
}
watch(section, (value) => { if (value === 'overview' && viewer.value && !viewer.value.must_change) void loadDashboard() })
// 标签切换只重置内容区的位置，不移动文档或替换浏览器的历史记录。
watch(section, () => content.value?.scrollTo(0, 0), { flush: 'post' })
onMounted(() => { window.addEventListener('hashchange', route); void initialize() })
onUnmounted(() => window.removeEventListener('hashchange', route))
</script>

<template>
  <main v-if="loading || startupError" class="center-stage local-scroll" tabindex="0" aria-labelledby="startup-title">
    <section class="panel startup">
      <img :src="brandMark" width="40" height="40" alt="Aivexis" />
      <h1 id="startup-title">{{ loading ? '正在检查会话' : '无法连接控制台' }}</h1>
      <p v-if="startupError" role="alert">{{ startupError }}</p>
      <button v-if="startupError" class="primary" @click="initialize">重试</button>
    </section>
  </main>
  <LoginPanel v-else-if="!viewer" :notice="notice" @login="accept" />
  <main v-else-if="viewer.must_change" class="center-stage local-scroll" tabindex="0" aria-labelledby="force-title">
    <section class="panel startup force-panel">
      <img :src="brandMark" width="40" height="40" alt="Aivexis" />
      <h1 id="force-title">设置新密码</h1>
      <p>首次登录需要更换临时密码。</p>
      <p v-if="error" role="alert" class="feedback danger">{{ error }}</p>
      <PasswordForm forced @changed="passwordChanged" @failure="failure" />
      <button class="text-button" :disabled="busy" @click="logout()">退出登录</button>
    </section>
  </main>
  <div v-else class="console">
    <a class="skip-link" href="#console-content" @click.prevent="content?.focus()">跳到主内容</a>
    <aside class="sidebar local-scroll" aria-label="侧栏">
      <div class="brand-lockup"><img :src="brandMark" width="36" height="36" alt="" /> Aivexis</div>
      <nav aria-label="控制台导航">
        <a v-for="item in nav" :key="item.id" :href="`#${item.id}`" :aria-current="section === item.id ? 'page' : undefined"><Icon :name="item.icon" :size="18" />{{ titles[item.id] }}</a>
      </nav>
      <div class="sidebar-account">
        <span class="avatar" aria-hidden="true">{{ initial }}</span>
        <span class="sidebar-identity"><strong :title="viewer.name">{{ viewer.name }}</strong><small>{{ admin ? '管理员' : '成员' }}</small></span>
        <button class="icon-button" aria-label="退出登录" title="退出登录" :disabled="busy" @click="logout()"><Icon name="exit" :size="19" /></button>
      </div>
    </aside>
    <main class="console-main">
      <!-- 视口只承载壳层；切页、触摸和键盘滚动均在主内容区内完成。 -->
      <section id="console-content" ref="content" class="console-scroll local-scroll" tabindex="0" aria-labelledby="page-title">
        <div class="console-content">
          <p v-if="error" class="feedback danger" role="alert">{{ error }} <button v-if="section === 'overview'" class="text-button" @click="loadDashboard">重试</button></p>
          <template v-if="section === 'overview'">
            <header class="page-heading">
              <div><h1 id="page-title">工作台</h1><p>欢迎回来，{{ viewer.name }}。</p></div>
              <a :href="admin ? '#members' : '#account'" class="secondary">{{ admin ? '管理成员' : '账号安全' }}<Icon name="diagonal" :size="16" /></a>
            </header>
            <p v-if="dashboardBusy && !dashboard" class="empty" role="status">正在加载工作台…</p>
            <template v-if="dashboard">
              <!-- 真实指标共享同一概览区，用名称和值配对；成员只显示自己的会话数据。 -->
              <dl class="panel stats-grid" :class="{ 'stats-grid--admin': admin }" aria-label="访问概览">
                <div v-if="admin" class="stat"><dt><Icon name="people" :size="18" />启用成员</dt><dd>{{ dashboard.active_users }}</dd></div>
                <div v-if="admin" class="stat"><dt><Icon name="shield" :size="18" />启用管理员</dt><dd>{{ dashboard.administrators }}</dd></div>
                <div class="stat"><dt><Icon name="pulse" :size="18" />我的活动会话</dt><dd>{{ dashboard.my_sessions }}</dd></div>
              </dl>
              <div class="detail-grid">
                <section class="panel detail-panel" aria-labelledby="audit-title">
                  <header class="panel-heading"><h2 id="audit-title">{{ admin ? '操作日志' : '我的操作日志' }}</h2><Icon name="clock" :size="19" /></header>
                  <p v-if="!dashboard.audit.length" class="empty">暂无操作记录</p>
                  <ol v-else class="activity">
                    <li v-for="item in dashboard.audit" :key="item.id">
                      <div><strong>{{ auditLabels[item.action] ?? item.action }}</strong><small>{{ item.actor_email }}<template v-if="item.actor_email !== item.target_email"> → {{ item.target_email }}</template><template v-if="item.target_label"> · {{ item.target_label }}</template></small></div>
                      <time :datetime="new Date(item.created_at * 1000).toISOString()">{{ displayTime(item.created_at) }}</time>
                    </li>
                  </ol>
                </section>
                <section class="panel detail-panel" aria-labelledby="storage-title">
                  <header class="panel-heading"><h2 id="storage-title">存储与缓存</h2><Icon name="network" :size="19" /></header>
                  <dl class="system-rows">
                    <div><dt>持久化</dt><dd>{{ dashboard.database }}</dd></div>
                    <div><dt>登录限流</dt><dd>{{ dashboard.cache === 'Memory' ? '内存' : dashboard.cache }}</dd></div>
                  </dl>
                </section>
              </div>
            </template>
          </template>
          <template v-else-if="section === 'departments' && admin">
            <header class="page-heading"><div><h1 id="page-title">部门管理</h1><p>维护组织层级与成员归属。</p></div></header>
            <Departments @failure="failure" />
          </template>
          <template v-else-if="section === 'members' && admin">
            <header class="page-heading"><div><h1 id="page-title">成员管理</h1><p>管理成员、角色与访问状态。</p></div></header>
            <Members :viewer="viewer" @failure="failure" />
          </template>
          <template v-else>
            <header class="page-heading"><div><h1 id="page-title">账号安全</h1><p>管理个人资料、密码和会话。</p></div></header>
            <div class="settings-grid">
              <section class="panel detail-panel" aria-labelledby="profile-title">
                <header class="panel-heading"><h2 id="profile-title">个人资料</h2><Icon name="people" :size="19" /></header>
                <form class="stack-form" @submit.prevent="saveProfile">
                  <p v-if="profileMessage" class="feedback success" role="status">{{ profileMessage }}</p>
                  <label class="field">显示名称<input v-model="name" required maxlength="64" /></label>
                  <label v-if="viewer.username" class="field">登录用户名<input :value="viewer.username" readonly /></label>
                  <label class="field">{{ viewer.username ? '联系邮箱' : '登录邮箱' }}<input :value="viewer.email" type="email" readonly /></label>
                  <button class="primary" :disabled="busy">保存资料</button>
                </form>
              </section>
              <section class="panel detail-panel" aria-labelledby="password-title">
                <header class="panel-heading"><h2 id="password-title">修改密码</h2><Icon name="lock" :size="19" /></header>
                <p class="section-note">修改后，所有设备需要重新登录。</p>
                <PasswordForm @changed="passwordChanged" @failure="failure" />
              </section>
              <section class="panel detail-panel settings-wide" aria-labelledby="logout-title">
                <div class="panel-heading"><div><h2 id="logout-title">登录会话</h2><p class="section-note">撤销此账号在所有设备上的登录。</p></div><button class="secondary" :disabled="busy" @click="logout(true)">退出所有设备</button></div>
              </section>
            </div>
          </template>
        </div>
      </section>
    </main>
  </div>
</template>
