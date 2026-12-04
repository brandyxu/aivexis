# Aivexis 项目 AI 协作规则

<!-- CODEGRAPH_START -->
## CodeGraph

In repositories indexed by CodeGraph (a `.codegraph/` directory exists at the repo root), reach for it BEFORE grep/find or reading files when you need to understand or locate code:

- **MCP tool** (when available): `codegraph_explore` answers most code questions in one call — the relevant symbols' verbatim source plus the call paths between them, including dynamic-dispatch hops grep can't follow. Name a file or symbol in the query to read its current line-numbered source. If it's listed but deferred, load it by name via tool search.
- **Shell** (always works): `codegraph explore "<symbol names or question>"` prints the same output.

If there is no `.codegraph/` directory, skip CodeGraph entirely — indexing is the user's decision.
<!-- CODEGRAPH_END -->

## CodeGraph Sync Policy

After making code changes in an indexed repository, run `codegraph sync` once before the final response so the local graph reflects the edits. If `codegraph sync` fails, report the failure instead of silently ignoring it.

## 项目约定

- `app/` 放 Rust/Axum 服务；`web/` 放 Vue 前端；`deploy/` 放镜像和运维脚本。业务代码保持 PostgreSQL 18 与 SQLite 兼容；本地默认 SQLite，生产按环境选择数据库和 Redis。
- 每次代码改动为关键业务规则、并发边界和安全约束补充清晰的中文注释，并更新根目录 README。README 说明新增/变更的功能和必要使用方式，不展开具体实现。
- 账户、路由等控制台页保持既有主题、响应式布局和键盘可用性；组件配色复用 `web/src/style.css` 的语义变量，状态同时保留文字。禁止文档级纵向滚动；新增页面须沿用可键盘操作且隐藏滚动条的局部滚动容器。不用模拟数据冒充线上指标。模型接入迭代要区分上游协议适配、路由决策、身份和密钥管理。
- 不提交 `.env`、数据库文件、证书、连接密码、上游密钥或会话令牌；不得在终端日志和交付说明中打印真实凭据。共享 PostgreSQL、Redis、Nginx 和镜像仓库不能为项目发布而重启、清空或覆盖。
- 代码修改完成后，默认先运行相关测试和前端构建，再提交、推送 `origin/main`，随后通过 `ssh cx /opt/aivexis/release.sh <Git SHA>` 自动发布并检查 `https://aivexis.muyangxinghe.com/api/health`。用户当次要求不推送/不部署则遵从。测试或发布失败应说明失败阶段，不能声称已上线。
- 修改工具链或容器入口时升级基础镜像版本并先发布对应镜像；日常功能改动不重做基础镜像。迁移需兼容发布期间的新旧应用，涉及破坏性数据变更时先确认备份和回退方案。
