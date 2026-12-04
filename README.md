# Aivexis · 企业 AI 网关

Aivexis 是面向企业的 AI 网关。首版交付网关的**身份与访问控制台**，不包含模型转发、上游适配、API 密钥、配额或用量统计。

- **登录与账号安全**：支持企业邮箱或已配置的用户名登录。已配置用户名的账号使用用户名，邮箱仍保留为资料。支持首登强制修改临时密码、个人资料、密码管理、单设备或全设备退出。
- **成员治理**：管理员创建成员、分配角色、启用/停用、重置密码、搜索成员和查看操作日志。没有开放注册或邮箱自助找回；请联系组织管理员。临时密码生成时只在界面显示一次，请经安全渠道转交。
- **部门管理**：管理员可在控制台维护多级组织树，新增、改名、移动或删除空部门。展开部门时，子部门与直属成员同级显示；成员可归属多个部门，未分配成员显示在组织根目录。移除归属不会删除账号，部门操作会写入审计日志。此功能不自动同步飞书。
- **工作台**：展示真实的成员、会话和操作记录，以及当前数据库和登录限流后端。退出或切换账号时不会沿用上一会话的工作台数据。
- **界面与滚动**：登录页的浅色渐变、轨道和粒子沿用按钮与图标的靛蓝、蓝紫配色，表单保持不透明。编辑表单或切到后台时暂停，系统启用减少动态效果时显示静态画面。控制台沿用白底和深青绿主题；工作台、成员管理和账号安全铺满导航以外的可用宽度，窄屏按空间重排。登录、首登改密、控制台内容、成员表格和弹窗按需局部滚动，滚动条隐藏，仍可用触摸、滚轮或键盘浏览。

## 本地启动

准备 Rust 1.93、Node.js 24，首次启动前配置空库管理员：

```sh
cp .env.example .env
# 编辑 .env：设置 BOOTSTRAP_ADMIN_EMAIL 和强随机 BOOTSTRAP_ADMIN_PASSWORD
cargo run --locked
# 另开终端
cd web && npm ci && npm run dev
```

访问 `http://localhost:5173`。默认使用 `data/aivexis.db` 和进程内限流；应用启动时自动迁移，初始化凭据仅空库使用。`cargo test --locked` 验证 SQLite 账户与部门管理流程。PostgreSQL 集成测试通过 `AIVEXIS_TEST_DATABASE_URL` 指向专用空测试库，分别运行 `cargo test --locked accounts_postgresql -- --ignored` 或 `cargo test --locked departments_postgresql -- --ignored`。每次使用独立空库，**不要用生产库**。

## Docker 与部署

`app/` 是 Rust/Axum 后端，`web/` 是 Vue 3 前端。容器内 Nginx 在 `8080` 同源提供页面和 `/api`。部署时设置 `DATABASE_URL` 使用 PostgreSQL 18；缺省则使用 SQLite，并需持久化 `/data`。设置 `REDIS_URL` 启用 Redis 登录限流，未设置则使用内存模式。明确传入但无法连接的依赖不会静默回退。公网部署应启用 `COOKIE_SECURE=true` 并配置 `PUBLIC_ORIGIN`。

`cx` 使用 Ubuntu 26.04 的私有构建/运行基础镜像。基础镜像更新时，在服务器上运行 `deploy/build-base.sh`；日常发布复用基础镜像、Cargo 和 npm 缓存。推送 `main` 后运行 `ssh cx /opt/aivexis/release.sh "$(git rev-parse HEAD)"`，脚本按 Git SHA 构建、检查候选容器，再切换宿主 Nginx HTTPS 路由。生产配置位于 `cx:/opt/aivexis/app.env`，不入库。数据库迁移须保持向后兼容，因为自动回滚只恢复应用路由，不回退数据。

项目协作规则见 [AGENTS.md](AGENTS.md)。
