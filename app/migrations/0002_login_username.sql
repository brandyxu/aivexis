-- 登录用户名独立于联系邮箱和用户 ID；旧账号为空时仍通过邮箱登录。
-- 两种数据库的唯一索引均允许多个 NULL，不影响现有用户或滚动发布。
ALTER TABLE users ADD COLUMN username TEXT;
CREATE UNIQUE INDEX users_username_unique ON users (username);
