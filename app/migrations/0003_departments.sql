-- 根不是一条可编辑的记录：parent_id 为 NULL 的部门直接位于组织根下。
CREATE TABLE departments (
    id TEXT PRIMARY KEY,
    parent_id TEXT REFERENCES departments(id) ON DELETE RESTRICT,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 64),
    CHECK (parent_id IS NULL OR parent_id <> id)
);
-- 用同一表达式约束顶级与普通兄弟节点，避免 NULL 绕过唯一索引。
CREATE UNIQUE INDEX department_sibling_name ON departments (COALESCE(parent_id, ''), name);
CREATE INDEX department_parent ON departments (parent_id);

-- 人与部门多对多；没有归属的成员在逻辑根显示，角色和登录信息不受归属影响。
CREATE TABLE department_members (
    department_id TEXT NOT NULL REFERENCES departments(id) ON DELETE RESTRICT,
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    PRIMARY KEY (department_id, user_id)
);
CREATE INDEX department_member_user ON department_members (user_id);

-- 附加可选的部门名称快照；旧实例仍可照常写入和读取原字段。
ALTER TABLE audit_log ADD COLUMN target_label TEXT;
