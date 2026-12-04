export interface User {
  id: string
  name: string
  email: string
  username: string | null
  role: 'admin' | 'member'
  status: 'active' | 'disabled'
  must_change: number
  created_at: number
  last_login: number | null
}

export interface Audit {
  id: string
  actor_email: string
  action: string
  target_email: string
  target_label?: string | null
  created_at: number
}

export interface Dashboard {
  active_users: number | null
  administrators: number | null
  my_sessions: number
  database: string
  cache: string
  audit: Audit[]
}

export interface Users { items: User[]; total: number; page: number; page_size: number }
export interface TemporaryPassword { user: User; temporary_password: string }

export interface Department { id: string; name: string; parent_id: string | null }
export type DepartmentMember = Pick<User, 'id' | 'name' | 'email' | 'status'>
export interface DepartmentMembers { items: DepartmentMember[]; has_more: boolean }

export class ApiError extends Error {
  readonly status: number
  constructor(status: number, message: string) { super(message); this.status = status }
}

// Cookie 由浏览器管理，前端不读写会话令牌；写操作携带服务端要求的同源标记。
export async function api<T>(path: string, method = 'GET', payload?: unknown): Promise<T> {
  let response: Response
  try {
    response = await fetch(`/api${path}`, {
      method,
      credentials: 'same-origin',
      headers: method === 'GET' ? {} : { 'Content-Type': 'application/json', 'X-Aivexis-Action': '1' },
      body: payload === undefined ? undefined : JSON.stringify(payload),
    })
  } catch {
    throw new ApiError(0, '无法连接网关，请检查网络后重试。')
  }
  if (response.status === 204) return undefined as T
  const data = await response.json().catch(() => null)
  if (!response.ok || data === null) throw new ApiError(response.status, data?.message || '请求失败，请稍后再试。')
  return data as T
}

export function displayTime(value: number | null) {
  return value ? new Intl.DateTimeFormat('zh-CN', { dateStyle: 'medium', timeStyle: 'short' }).format(value * 1000) : '尚未登录'
}
