<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, shallowReactive } from 'vue'
import { api, type Department, type DepartmentMember, type DepartmentMembers, type Users } from '../api'
import Icon from './Icon.vue'

type Parent = string | null
interface Branch { items: DepartmentMember[]; page: number; more: boolean; loading: boolean; error: string }
type Row =
  | { kind: 'department'; department: Department; level: number; key: string }
  | { kind: 'member'; member: DepartmentMember; parent: Parent; level: number; key: string }
  | { kind: 'branch'; parent: Parent; level: number; key: string }
type Mode = 'create' | 'edit' | 'delete' | 'add' | 'assign' | 'remove'
const headings: Record<Mode, string> = { create: '新增部门', edit: '管理部门', delete: '删除部门', add: '添加成员', assign: '分配部门', remove: '移除成员' }
const buttons: Record<Mode, string> = { create: '创建部门', edit: '保存部门', delete: '确认删除', add: '添加到部门', assign: '确认分配', remove: '确认移除' }
const emit = defineEmits<{ failure: [error: unknown] }>()
const departments = ref<Department[]>([])
const expanded = ref(new Set<string>())
const branches = shallowReactive(new Map<Parent, Branch>())
const busy = ref(true)
const ready = ref(false)
const error = ref('')
const message = ref('')
let mounted = true
const collator = new Intl.Collator('zh-CN', { numeric: true })
const topAction = ref<HTMLButtonElement>()
const dialog = ref<HTMLDialogElement>()
const mode = ref<Mode>('create')
const editing = ref<Department | null>(null)
const person = ref<DepartmentMember | null>(null)
const parent = ref('')
const name = ref('')
const dialogError = ref('')
const saving = ref(false)
const needle = ref('')
const submittedNeedle = ref('')
const matches = ref<Users>()
const chosenUser = ref('')
const searching = ref(false)
let searchVersion = 0
const byId = computed(() => new Map(departments.value.map(dept => [dept.id, dept])))
const children = computed(() => {
  const map = new Map<Parent, Department[]>()
  for (const dept of departments.value) {
    let group = map.get(dept.parent_id)
    if (!group) map.set(dept.parent_id, group = [])
    group.push(dept)
  }
  for (const group of map.values()) group.sort((a, b) => collator.compare(a.name, b.name) || a.id.localeCompare(b.id))
  return map
})

// 用栈按展开状态生成可见行，不用递归组件。侧移只限制缩进，不限制树深或人员归属。
function pushDepartments(stack: Row[], id: Parent, level: number) {
  const group = children.value.get(id) ?? []
  for (let i = group.length - 1; i >= 0; i--) {
    const department = group[i]!
    stack.push({ kind: 'department', department, level, key: `d:${department.id}` })
  }
}
function pushBranch(stack: Row[], id: Parent, level: number) {
  const branch = branches.get(id)
  const items = branch?.items ?? []
  if (branch?.loading || branch?.error || branch?.more || (!items.length && !children.value.get(id)?.length)) {
    stack.push({ kind: 'branch', parent: id, level, key: `b:${id}` })
  }
  for (let i = items.length - 1; i >= 0; i--) {
    const member = items[i]!
    stack.push({ kind: 'member', member, parent: id, level, key: `m:${id}:${member.id}` })
  }
  pushDepartments(stack, id, level)
}
const rows = computed(() => {
  const visible: Row[] = [], work: Row[] = []
  pushBranch(work, null, 1)
  while (work.length) {
    const row = work.pop()!
    visible.push(row)
    if (row.kind === 'department' && expanded.value.has(row.department.id)) pushBranch(work, row.department.id, row.level + 1)
  }
  return visible
})
const parents = computed(() => {
  const options: { id: string; label: string }[] = [], work: Row[] = []
  pushDepartments(work, null, 1)
  while (work.length) {
    const row = work.pop()!
    // 将编辑对象及其整支子树从上级列表中移除，后端仍独立验证防环。
    if (row.kind !== 'department' || (mode.value === 'edit' && row.department.id === editing.value?.id)) continue
    options.push({ id: row.department.id, label: `${'　'.repeat(Math.min(row.level - 1, 5))}${row.department.name}${row.level > 6 ? `（第 ${row.level} 层）` : ''}` })
    pushDepartments(work, row.department.id, row.level + 1)
  }
  return options
})

function explain(e: unknown) {
  if (mounted) emit('failure', e)
  return e instanceof Error ? e.message : '操作失败，请重试。'
}

async function loadBranch(id: Parent, reset = false) {
  const previous = reset ? undefined : branches.get(id)
  if (previous?.loading) return
  const next: Branch = { items: previous?.items ?? [], page: previous?.page ?? 0, more: previous?.more ?? false, loading: true, error: '' }
  branches.set(id, next)
  const query = new URLSearchParams({ page: String(next.page + 1) })
  if (id !== null) query.set('department_id', id)
  try {
    const { items, has_more } = await api<DepartmentMembers>(`/departments/members?${query}`)
    // 本地新增/移除会重取该分支；较早返回的分页响应不能覆盖刷新后的成员名单。
    if (branches.get(id) !== next) return
    const seen = new Set(next.items.map(item => item.id))
    branches.set(id, { items: [...next.items, ...items.filter(item => !seen.has(item.id))], page: next.page + 1, more: has_more, loading: false, error: '' })
  } catch (e) {
    if (branches.get(id) === next) branches.set(id, { ...next, loading: false, error: explain(e) })
  }
}

async function refreshTree() {
  // 用后端同一查询的完整快照替换树，不能把单条写入结果拼进其他管理员可能已调整的旧层级。
  const snapshot = await api<Department[]>('/departments')
  departments.value = snapshot
  const ids = new Set(snapshot.map(department => department.id))
  for (const id of expanded.value) if (!ids.has(id)) expanded.value.delete(id)
  for (const id of branches.keys()) if (id !== null && !ids.has(id)) branches.delete(id)
}

async function refreshAfterWrite(parent: Parent = null) {
  error.value = ''
  try {
    await refreshTree()
    reveal(parent)
  } catch (e) { error.value = `变更已保存，但组织架构刷新失败：${explain(e)}` }
}

async function load() {
  busy.value = true
  error.value = ''
  try {
    await refreshTree()
    ready.value = true
    await loadBranch(null, true)
  } catch (e) { error.value = explain(e) }
  finally { busy.value = false }
}

function toggle(id: string) {
  if (expanded.value.delete(id)) return
  expanded.value.add(id)
  if (!branches.has(id)) void loadBranch(id)
}

function reveal(id: Parent) {
  while (id !== null && byId.value.has(id)) {
    expanded.value.add(id)
    if (!branches.has(id)) void loadBranch(id)
    id = byId.value.get(id)?.parent_id ?? null
  }
}

async function searchPeople(page = 1) {
  if (saving.value) return
  const token = ++searchVersion
  searching.value = true
  dialogError.value = ''
  chosenUser.value = ''
  if (page === 1) submittedNeedle.value = needle.value.trim()
  try {
    const result = await api<Users>(`/users?${new URLSearchParams({ q: submittedNeedle.value, page: String(page) })}`)
    if (token === searchVersion) matches.value = result
  } catch (e) {
    if (token === searchVersion) {
      matches.value = undefined
      dialogError.value = explain(e)
    }
  } finally { if (token === searchVersion) searching.value = false }
}

async function open(which: Mode, dept: Department | null = null, member: DepartmentMember | null = null) {
  mode.value = which
  editing.value = dept
  person.value = member
  name.value = which === 'edit' ? dept?.name ?? '' : ''
  parent.value = which === 'edit' ? dept?.parent_id ?? '' : which === 'create' ? dept?.id ?? '' : ''
  searchVersion++
  searching.value = false
  needle.value = chosenUser.value = dialogError.value = ''
  matches.value = undefined
  await nextTick()
  if (!dialog.value?.open) dialog.value?.showModal()
  dialog.value?.querySelector<HTMLElement>('[data-org-initial]')?.focus()
  if (which === 'add') void searchPeople()
}

function close() {
  searchVersion++
  if (document.activeElement === document.body) topAction.value?.focus()
}

async function save() {
  if (saving.value) return
  saving.value = true
  dialogError.value = ''
  message.value = ''
  const which = mode.value
  const id = editing.value?.id ?? ''
  try {
    if (which === 'create' || which === 'edit') {
      const result = await api<Department>(which === 'create' ? '/departments' : `/departments/${id}`, which === 'create' ? 'POST' : 'PUT', { name: name.value, parent_id: parent.value || null })
      message.value = which === 'create' ? '部门已创建。' : '部门已更新。'
      await refreshAfterWrite(result.parent_id)
    } else if (which === 'delete') {
      await api(`/departments/${id}`, 'DELETE')
      message.value = '部门已删除。'
      await refreshAfterWrite()
    } else {
      const target = which === 'assign' ? parent.value : id
      const userId = which === 'add' ? chosenUser.value : person.value?.id
      if (!target || !userId) return
      await api(`/departments/${target}/members/${userId}`, which === 'remove' ? 'DELETE' : 'PUT')
      // 归属改变只影响目标分支及未分配根目录；其他部门的展开和分页状态保持不变。
      void loadBranch(target, true)
      void loadBranch(null, true)
      reveal(target)
      message.value = which === 'remove' ? '已移除部门归属，账号不受影响。' : '成员已分配到部门。'
    }
    dialog.value?.close()
  } catch (e) { dialogError.value = explain(e) }
  finally { saving.value = false }
}

onMounted(() => void load())
onUnmounted(() => { mounted = false; searchVersion++ })
</script>

<template>
  <section class="panel org-panel" aria-labelledby="org-title">
    <header class="org-heading">
      <div class="org-title-block"><span class="org-mark"><Icon name="organization" :size="22" /></span><div><h2 id="org-title">组织架构</h2><p>子部门与直属成员在同一层展示。</p></div></div>
      <div class="org-actions">
        <button type="button" class="text-button" :disabled="!expanded.size" @click="expanded.clear()">全部折叠</button>
        <button ref="topAction" type="button" class="primary" :disabled="!ready" @click="open('create')"><Icon name="plus" :size="17" /> 新增部门</button>
      </div>
    </header>
    <p v-if="message" class="feedback success org-feedback" role="status">{{ message }}</p>
    <p v-if="error" class="feedback danger org-feedback" role="alert">{{ error }} <button type="button" class="text-button" @click="load">重试</button></p>
    <p v-if="busy && !ready" class="empty org-feedback" role="status">正在加载组织架构…</p>
    <template v-if="ready">
      <div class="org-root"><Icon name="organization" :size="18" /> <strong>组织根目录</strong><span class="chip">未分配成员在此显示</span></div>
      <!-- 使用原生折叠按钮和列表，保留键盘焦点；每条人员记录可在不同部门分别出现。 -->
      <ul class="org-tree" role="list" aria-label="部门与直属成员">
        <li v-for="row in rows" :key="row.key" class="org-node" :class="{ 'org-node--nested': row.level > 1 }" :style="{ '--org-indent': Math.min(row.level - 1, 7) }">
          <div v-if="row.kind === 'department'" class="org-row" :class="{ 'org-row--open': expanded.has(row.department.id) }">
            <button type="button" class="org-toggle" :aria-expanded="expanded.has(row.department.id)" :aria-label="`${expanded.has(row.department.id) ? '折叠' : '展开'} ${row.department.name}，第 ${row.level} 层`" @click="toggle(row.department.id)">
              <Icon class="org-chevron" name="chevron" :size="15" /><Icon name="folder" :size="19" /><strong>{{ row.department.name }}</strong><span v-if="row.level > 8" class="org-depth">第 {{ row.level }} 层</span>
            </button>
            <button type="button" class="text-button org-row-action" :aria-label="`管理部门 ${row.department.name}`" @click="open('edit', row.department)">管理</button>
          </div>
          <div v-else-if="row.kind === 'member'" class="org-row org-member">
            <div class="org-person">
              <span class="org-person-icon"><Icon name="person" :size="16" /></span>
              <span><span class="org-person-name"><strong>{{ row.member.name }}</strong><span v-if="row.member.status === 'disabled'" class="chip muted">已停用</span></span><small>{{ row.member.email }}</small></span>
            </div>
            <button v-if="row.parent" type="button" class="text-button org-row-action" :aria-label="`移除 ${row.member.name} 的部门归属`" @click="open('remove', byId.get(row.parent) ?? null, row.member)">移除</button>
            <button v-else-if="departments.length" type="button" class="text-button org-row-action" :aria-label="`为 ${row.member.name} 分配部门`" @click="open('assign', null, row.member)">分配部门</button>
          </div>
          <div v-else class="org-branch">
            <span v-if="branches.get(row.parent)?.loading" role="status">正在加载成员…</span>
            <template v-else-if="branches.get(row.parent)?.error"><span role="alert">{{ branches.get(row.parent)?.error }}</span> <button type="button" class="text-button" @click="loadBranch(row.parent)">重试</button></template>
            <button v-else-if="branches.get(row.parent)?.more" type="button" class="text-button" @click="loadBranch(row.parent)">加载更多直属成员</button>
            <span v-else>{{ row.parent ? '暂无子部门或直属成员' : '暂无部门或未分配成员' }}</span>
          </div>
        </li>
      </ul>
    </template>
  </section>

  <dialog ref="dialog" class="modal org-modal local-scroll" aria-labelledby="org-dialog-title" @close="close" @cancel="saving && $event.preventDefault()">
    <header class="panel-heading"><h2 id="org-dialog-title">{{ headings[mode] }}</h2><button type="button" class="icon-button" aria-label="关闭" :disabled="saving" @click="dialog?.close()"><Icon name="close" /></button></header>
    <p v-if="dialogError" class="feedback danger" role="alert">{{ dialogError }}</p>
    <form v-if="mode === 'add'" class="org-search" @submit.prevent="searchPeople()">
      <input v-model="needle" type="search" aria-label="按姓名或邮箱搜索成员" placeholder="姓名或邮箱" maxlength="128" data-org-initial autofocus />
      <button class="secondary" :disabled="searching || saving">搜索</button>
    </form>
    <form class="stack-form" @submit.prevent="save">
      <template v-if="mode === 'create' || mode === 'edit'">
        <label class="field">部门名称<input v-model="name" required maxlength="64" autofocus data-org-initial /></label>
        <label class="field">上级部门<select v-model="parent"><option value="">组织根目录</option><option v-for="option in parents" :key="option.id" :value="option.id">{{ option.label }}</option></select></label>
        <div v-if="mode === 'edit'" class="org-actions org-edit-actions">
          <button type="button" class="text-button" :disabled="saving" @click="open('create', editing)">新增子部门</button>
          <button type="button" class="text-button" :disabled="saving" @click="open('add', editing)">添加成员</button>
          <button type="button" class="text-button org-danger" :disabled="saving" @click="open('delete', editing)">删除部门</button>
        </div>
      </template>
      <template v-else-if="mode === 'add'">
        <p>将已有账号添加到「{{ editing?.name }}」，不会移除其原有部门。</p>
        <p v-if="searching" role="status">正在搜索…</p>
        <fieldset v-else-if="matches?.items.length" class="org-matches">
          <legend>选择成员</legend>
          <label v-for="entry in matches.items" :key="entry.id"><input v-model="chosenUser" type="radio" :value="entry.id" name="department-member" /><span><strong>{{ entry.name }}</strong><small>{{ entry.email }}</small></span></label>
        </fieldset>
        <p v-else-if="!dialogError">没有符合条件的成员。</p>
        <div v-if="matches && matches.total > matches.page_size" class="org-actions">
          <button type="button" class="secondary" :disabled="saving || searching || matches.page <= 1" @click="searchPeople(matches.page - 1)">上一页</button>
          <button type="button" class="secondary" :disabled="saving || searching || matches.page * matches.page_size >= matches.total" @click="searchPeople(matches.page + 1)">下一页</button>
        </div>
      </template>
      <template v-else-if="mode === 'assign'">
        <p>为「{{ person?.name }}」添加部门归属。</p>
        <label class="field">目标部门<select v-model="parent" required autofocus data-org-initial><option value="" disabled>请选择部门</option><option v-for="option in parents" :key="option.id" :value="option.id">{{ option.label }}</option></select></label>
      </template>
      <p v-else-if="mode === 'delete'">仅空部门可以删除。确定删除「{{ editing?.name }}」？</p>
      <p v-else>确定将「{{ person?.name }}」从「{{ editing?.name }}」移除？此操作不会删除账号或影响其他部门归属。</p>
      <div class="org-actions org-dialog-actions"><button type="button" class="secondary" :disabled="saving" :autofocus="mode === 'delete' || mode === 'remove'" :data-org-initial="mode === 'delete' || mode === 'remove' ? '' : undefined" @click="dialog?.close()">取消</button><button class="primary" :class="{ 'org-danger-button': mode === 'delete' || mode === 'remove' }" :disabled="saving || (mode === 'add' && (searching || !chosenUser)) || (mode === 'assign' && !parent)">{{ saving ? '正在保存…' : buttons[mode] }}</button></div>
    </form>
  </dialog>
</template>
