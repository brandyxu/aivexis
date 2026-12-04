<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from 'vue'
import { api, displayTime, type TemporaryPassword, type User, type Users } from '../api'
import Icon from './Icon.vue'

const props = defineProps<{ viewer: User }>()
const emit = defineEmits<{ failure: [error: unknown] }>()
const list = ref<Users | null>(null)
const q = ref('')
const term = ref('')
const loading = ref(false)
const error = ref('')
const dialog = ref<HTMLDialogElement | null>(null)
const mode = ref<'create' | 'edit' | 'reset' | 'issued'>('create')
const selected = ref<User | null>(null)
const issued = ref<TemporaryPassword | null>(null)
const form = ref({ name: '', email: '', role: 'member', status: 'active' })
const saving = ref(false)
const dialogError = ref('')
const copied = ref(false)
const pageCount = computed(() => Math.max(1, Math.ceil((list.value?.total ?? 0) / (list.value?.page_size ?? 15))))

async function load(page = 1) {
  loading.value = true
  error.value = ''
  try { list.value = await api<Users>(`/users?${new URLSearchParams({ q: term.value, page: String(page) })}`) }
  catch (e) { error.value = e instanceof Error ? e.message : '无法加载成员。'; emit('failure', e) }
  finally { loading.value = false }
}

async function open(next: 'create' | 'edit' | 'reset', item?: User) {
  mode.value = next
  selected.value = item ?? null
  issued.value = null
  copied.value = false
  dialogError.value = ''
  form.value = { name: item?.name ?? '', email: item?.email ?? '', role: item?.role ?? 'member', status: item?.status ?? 'active' }
  await nextTick()
  dialog.value?.showModal()
}

// 临时密码只存在此弹窗的响应内存中；关闭即清除，不写入浏览器持久存储。
function discard() { issued.value = null; selected.value = null; copied.value = false }

async function submit() {
  if (saving.value) return
  saving.value = true
  dialogError.value = ''
  try {
    if (mode.value === 'create') {
      issued.value = await api<TemporaryPassword>('/users', 'POST', { name: form.value.name, email: form.value.email, role: form.value.role })
      term.value = q.value = ''
    } else if (mode.value === 'reset' && selected.value) {
      issued.value = await api<TemporaryPassword>(`/users/${selected.value.id}/password`, 'POST')
    } else if (mode.value === 'edit' && selected.value) {
      await api(`/users/${selected.value.id}`, 'PATCH', { role: form.value.role, status: form.value.status })
      dialog.value?.close()
    }
    if (issued.value) mode.value = 'issued'
    await load(1)
  } catch (e) {
    dialogError.value = e instanceof Error ? e.message : '操作失败。'
    emit('failure', e)
  } finally { saving.value = false }
}

async function copy() {
  if (!issued.value) return
  try { await navigator.clipboard.writeText(issued.value.temporary_password); copied.value = true }
  catch { dialogError.value = '剪贴板不可用，请选中密码后手动复制。' }
}

onMounted(() => void load())
</script>

<template>
  <section class="panel members-panel" aria-labelledby="members-title">
    <header class="panel-heading"><h2 id="members-title">成员目录</h2><button class="primary" @click="open('create')"><Icon name="plus" :size="18" /> 新增成员</button></header>
    <form class="search-row" @submit.prevent="term = q; load()">
      <label class="search-box"><Icon name="search" :size="18" /><input v-model="q" aria-label="按姓名或邮箱搜索" placeholder="按姓名或邮箱搜索" maxlength="128" /></label>
      <button class="secondary" :disabled="loading">搜索</button>
      <button v-if="term" class="text-button" type="button" @click="q = term = ''; load()">清除</button>
    </form>
    <p v-if="error" role="alert" class="feedback danger">{{ error }}</p>
    <p v-if="loading && !list" class="empty" role="status">正在加载成员…</p>
    <!-- 同一份成员数据在窄屏按行重排，保留表格语义和同一组操作；中等宽度仍可局部横滑。 -->
    <div v-if="list?.items.length" class="table-scroll local-scroll" role="region" tabindex="0" aria-label="成员列表">
      <table class="member-table" role="table" aria-labelledby="members-title">
        <thead role="rowgroup">
          <tr role="row"><th scope="col" role="columnheader">成员</th><th scope="col" role="columnheader">角色</th><th scope="col" role="columnheader">状态</th><th scope="col" role="columnheader">最近登录</th><th scope="col" role="columnheader">操作</th></tr>
        </thead>
        <tbody role="rowgroup">
          <tr v-for="item in list.items" :key="item.id" role="row">
            <td class="member-person" role="cell"><strong>{{ item.name }} <small v-if="item.id === viewer.id">（你）</small></strong><small>{{ item.email }}</small></td>
            <td class="member-role" role="cell"><span class="chip">{{ item.role === 'admin' ? '管理员' : '成员' }}</span></td>
            <td class="member-status" role="cell"><span class="chip" :class="item.status === 'disabled' ? 'muted' : item.must_change ? 'pending' : 'good'">{{ item.status === 'disabled' ? '已停用' : item.must_change ? '待改密' : '已启用' }}</span></td>
            <td class="member-time" role="cell"><span class="member-time-label" aria-hidden="true">最近登录：</span>{{ displayTime(item.last_login) }}</td>
            <td class="member-actions" role="cell">
              <div v-if="item.id !== viewer.id" class="row-actions"><button class="text-button" @click="open('edit', item)">编辑</button><button class="text-button" @click="open('reset', item)">重置密码</button></div>
              <span v-else class="member-self-action" aria-label="无可用操作">—</span>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
    <p v-else-if="list && !loading && !error" class="empty">没有找到符合条件的成员。</p>
    <p v-if="list?.items.length" class="table-hint" aria-hidden="true">横向滑动查看更多 <Icon name="arrow" :size="14" /></p>
    <footer v-if="list" class="pagination"><span>共 {{ list.total }} 位成员 · 第 {{ list.page }} / {{ pageCount }} 页</span><div><button class="secondary" :disabled="loading || list.page <= 1" @click="load(list.page - 1)">上一页</button><button class="secondary" :disabled="loading || list.page >= pageCount" @click="load(list.page + 1)">下一页</button></div></footer>
  </section>
  <dialog ref="dialog" aria-labelledby="member-dialog-title" class="modal local-scroll" @close="discard" @cancel="saving && $event.preventDefault()">
    <header class="panel-heading"><h2 id="member-dialog-title">{{ { create: '新增成员', edit: '编辑成员', reset: '重置成员密码', issued: '临时密码已生成' }[mode] }}</h2><button class="icon-button" type="button" aria-label="关闭" :disabled="saving" @click="dialog?.close()"><Icon name="close" /></button></header>
    <p v-if="dialogError" class="feedback danger" role="alert">{{ dialogError }}</p>
    <div v-if="mode === 'issued' && issued" class="stack-form">
      <p>请通过安全渠道将临时密码发送给 <strong>{{ issued.user.email }}</strong>。关闭后不会再次显示；成员首次登录必须修改密码。</p>
      <code class="temporary-password">{{ issued.temporary_password }}</code>
      <button class="primary" @click="copy"><Icon v-if="copied" name="check" :size="17" />{{ copied ? '已复制' : '复制临时密码' }}</button>
    </div>
    <form v-else class="stack-form" @submit.prevent="submit">
      <template v-if="mode === 'create'"><label class="field">显示名称<input v-model="form.name" maxlength="64" required /></label><label class="field">工作邮箱<input v-model="form.email" type="email" maxlength="254" required /></label></template>
      <p v-else-if="mode === 'edit'">正在编辑 <strong>{{ selected?.email }}</strong>。角色或状态改变后，该成员的现有会话会退出。</p>
      <p v-else>重置后，<strong>{{ selected?.email }}</strong> 的旧密码和所有会话将立即失效。</p>
      <label v-if="mode !== 'reset'" class="field">角色<select v-model="form.role"><option value="member">成员</option><option value="admin">管理员</option></select></label>
      <label v-if="mode === 'edit'" class="field">状态<select v-model="form.status"><option value="active">已启用</option><option value="disabled">已停用</option></select></label>
      <button class="primary" :disabled="saving">{{ saving ? '正在保存…' : mode === 'reset' ? '确认重置' : '保存成员' }}</button>
    </form>
  </dialog>
</template>
