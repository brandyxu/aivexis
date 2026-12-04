-- SQLite 和 PostgreSQL 共用此迁移。时间统一为 Unix 秒，布尔状态用带约束的整数表示。
CREATE TABLE users (
    id TEXT PRIMARY KEY,
    email TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    password_hash TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('admin', 'member')),
    status TEXT NOT NULL CHECK (status IN ('active', 'disabled')),
    must_change INTEGER NOT NULL CHECK (must_change IN (0, 1)),
    created_at BIGINT NOT NULL,
    last_login BIGINT
);

-- 数据库存放随机令牌的摘要而非令牌明文；删除记录立即撤销对应会话。
CREATE TABLE sessions (
    token_hash TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    expires_at BIGINT NOT NULL
);
CREATE INDEX sessions_user ON sessions(user_id);
CREATE INDEX sessions_expiry ON sessions(expires_at);

-- 串行化账户写操作：先锁定这行，再检查操作者权限和活跃管理员数量。
CREATE TABLE account_guard (id INTEGER PRIMARY KEY, marker INTEGER NOT NULL);
INSERT INTO account_guard (id, marker) VALUES (1, 0);

-- 为审计保留当时的邮箱快照，不保存密码、会话令牌或其它凭据。
CREATE TABLE audit_log (
    id TEXT PRIMARY KEY,
    actor_id TEXT NOT NULL,
    actor_email TEXT NOT NULL,
    action TEXT NOT NULL,
    target_email TEXT NOT NULL,
    created_at BIGINT NOT NULL
);
CREATE INDEX audit_recent ON audit_log(created_at, id);
CREATE INDEX audit_actor ON audit_log(actor_id, created_at);
