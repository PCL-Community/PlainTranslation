# 后端

后端为 Rust workspace，入口二进制为 `pt-web`、`pt-sync`、`pt-parser` 与 `pt-migrate`。工作区配置见 `backend/Cargo.toml`。

## 1. Crate 职责

| Crate | 职责 |
|---|---|
| `pt-domain` | 领域值对象与纯逻辑：Git 远程 URL、分支与仓库路径校验；权限规则条件与匹配；投票判定；语言标签与邮箱域名校验；文本与 XAML 字符校验；HMAC、HKDF、XChaCha20-Poly1305、SSH 密钥生成。 |
| `pt-store` | PostgreSQL 连接、`sqlx` 迁移加载、同步队列入队、投票统计与定稿事务。 |
| `pt-xaml` | XAML 提取与渲染：限制文件大小、深度、节点与文本长度；拒绝 `DOCTYPE`、未知实体与重复 `x:Key`；渲染后重新提取校验不变量。 |
| `pt-git` | Git 子进程封装：临时 bare 仓库、浅层部分克隆、对象读取与写入、非强制推送、askpass 辅助进程、主机密钥固定、错误输出脱敏。 |
| `pt-web` | axum API、认证、授权、项目、部件、资源组、翻译、内容、管理接口与 GitHub 客户端。 |
| `pt-sync` | 同步 worker：拉取、导入、导出、冲突对账、投票自动定稿与定时调度。 |
| `pt-parser` | 解析 worker：消费 `parser_jobs`，在阻塞线程池中执行 XAML 提取或渲染。 |

## 2. 进程配置

配置从环境变量读取，`pt-web` 在 `backend/crates/pt-web/src/config.rs` 中校验并拒绝缺失或非法值。常用变量：

| 变量 | 用途 |
|---|---|
| `DATABASE_URL` | PostgreSQL 连接串；各服务使用对应角色的连接串。 |
| `PT_PUBLIC_URL` | 公开站点源，用于 OAuth 回调、`Origin` 校验与重定向；允许 HTTP，生产通常位于反向代理后。 |
| `PT_SESSION_KEY` / `PT_OAUTH_KEY` / `PT_GIT_CREDENTIAL_KEY` | 32 字节密钥，十六进制或 base64url 编码；分别用于会话与 CSRF、OAuth 令牌加密、Git 凭据加密。 |
| `PT_GITHUB_CLIENT_ID` / `PT_GITHUB_CLIENT_SECRET` | GitHub OAuth App 配置；两者同时存在时启用登录。 |
| `PT_GITHUB_OAUTH_BASE` / `PT_GITHUB_API_BASE` | GitHub OAuth 与 API 基地址；默认 HTTPS；测试环境通过 `PT_GITHUB_ALLOW_INSECURE_HTTP=true` 放开 HTTP。 |
| `PT_EGRESS_PROXY` | 出网代理地址，默认 `http://squid:3128`；为空时直连。 |
| `PT_BOOTSTRAP_ADMIN_GITHUB_IDS` | 初始平台管理员 GitHub 数字 ID，逗号分隔。 |
| `PT_COOKIE_SECURE` | 会话与登录 Cookie 是否带 `Secure`；默认 `true`，本地 HTTP 测试可设 `false`。 |
| `PT_SESSION_IDLE_HOURS` / `PT_SESSION_ABSOLUTE_HOURS` | 会话空闲与绝对有效期；默认 168 与 720 小时。 |
| `PT_GITHUB_FACTS_TTL_READ_SECONDS` / `PT_GITHUB_FACTS_TTL_WRITE_SECONDS` | GitHub 属性读/写 TTL；默认 86400 与 900 秒。 |
| `PT_MAX_BODY_BYTES` | 请求体上限；默认 262144 字节，范围 1024 至 4194304。 |

`pt-sync` 另读取 `PT_KNOWN_HOSTS_FILE`、`PT_SYNC_REQUIRE_PQ_KEX`（默认 `true`）以及仅测试用的 `PT_GIT_ALLOW_LOCAL_FOR_TESTS`、`PT_GIT_LOCAL_REMOTE_URL`。`pt-migrate` 读取 `DATABASE_URL` 与可选的 `PT_MIGRATE_WAIT_SECONDS`。

## 3. Web 请求管线

1. `security_and_context_middleware` 解析请求上下文：仅当对端为私有或回环地址时信任 `X-Real-IP`；生成请求 ID；为所有响应写入 `Cache-Control: no-store`、`X-Content-Type-Options`、`Referrer-Policy`、`X-Frame-Options`、`Permissions-Policy` 与 HSTS。
2. 受保护路由经过 `auth_middleware`：读取会话 Cookie，查询有效会话；对非 `GET`、`HEAD`、`OPTIONS` 请求校验 `Origin`、`Content-Type: application/json` 与 `X-CSRF-Token`；按需刷新 GitHub 属性。
3. 处理函数通过 `Extension<AuthSession>` 与 `Extension<RequestContext>` 获取当前用户与请求上下文；权限检查统一调用 `access::require_project_caps` 或 `ensure_platform_admin`。
4. 错误统一转换为 `ApiError`，响应体为 `{"error": {"code", "message", "details"}}`；数据库唯一约束冲突映射为 409，其他数据库错误只返回通用 500 信息。
5. 写请求使用 `Idempotency-Key` 的服务端保存 `(user_id, route, key)`、请求哈希、状态码与资源 ID；同一键不同请求返回 409。
6. 限流：OAuth start/callback 按客户端 IP 哈希计数；建议创建、投票变更与评审动作按用户 ID 哈希计数；无效会话 Cookie 的失败查询按 IP 做有界内存窗口限流（60 秒 120 次）。

## 4. 认证与授权

- OAuth 使用授权码流程、PKCE `S256`、一次性 `state` 与浏览器绑定 Cookie；`return_to` 仅接受站内相对路径。回调成功后创建新会话，不复用登录前会话。
- 会话令牌为 256 位随机值，数据库只存 HMAC；CSRF 令牌由会话 ID 经 `PT_SESSION_KEY` 派生的子密钥计算，不落库。
- 权限由人工授权与权限规则实时计算，不物化授权表。规则条件支持账号注册天数、主邮箱域名与子域、GitHub 组织 ID、GitHub 团队 ID。
- 平台角色为 `platform_admin`、`platform_reviewer`；项目角色按等级为 `member`（1）、`reviewer`（2）、`manager`（3）。项目能力由 `AccessSnapshot::project_caps` 计算，规则匹配要求 GitHub 属性状态为 `ok` 且未超过 TTL，否则 fail-closed。
- 认证、CSRF、密钥与数据库角色的完整约束见 [安全模型与威胁边界](../security.md)。

## 5. API 约定

- 基础路径为 `/api/v1`；OAuth 与登出路径为 `/auth/*`。成功响应为 `{"data": ...}`，错误响应为 `{"error": ...}`。
- JSON 请求与响应字段使用 `camelCase`；JSON 请求结构体启用 `deny_unknown_fields`；OAuth 查询参数除外。
- 列表接口使用固定页大小或显式 `LIMIT`；条目列表使用 `(key, id)` 游标，每页 50 条；搜索字符串上限 200 字符，`ILIKE` 特殊字符会转义。
- 公开路由：`GET /healthz`、`GET /readyz`、`GET /api/v1/meta`、`GET /auth/github/start`、`GET /auth/github/callback`。`/healthz` 与 `/readyz` 不经过 Caddy 代理，仅供容器内健康检查。

主要受保护路由分组：

| 分组 | 路由 |
|---|---|
| 会话 | `POST /auth/logout`、`GET /api/v1/session`、`GET /api/v1/session/context` |
| 项目与部件 | `/api/v1/projects`、`/api/v1/projects/{project_id}`、`/api/v1/projects/{project_id}/components`、`/api/v1/components/{component_id}`、`/api/v1/components/{component_id}/credential` |
| 资源组 | `/api/v1/components/{component_id}/resource-groups`、`/api/v1/resource-groups/{group_id}` |
| 同步 | `POST /api/v1/components/{component_id}/sync`、`GET /api/v1/components/{component_id}/sync-runs` |
| 翻译读取 | `/api/v1/components/{component_id}/units`、`.../units/counts`、`.../units/{unit_id}/neighbor`、`/api/v1/components/{component_id}/conflicts`、`/api/v1/units/{unit_id}` |
| 翻译写入 | `POST /api/v1/units/{unit_id}/suggestions`、`PUT /api/v1/rounds/{round_id}/vote`、`POST /api/v1/rounds/{round_id}/finalize`、`POST /api/v1/suggestions/{suggestion_id}/withdraw`、`POST /api/v1/finalizations/{finalization_id}/revoke`、`POST /api/v1/conflicts/{conflict_id}/resolve` |
| 内容 | `/api/v1/projects/{project_id}/glossary`、`/api/v1/glossary/{term_id}`、`/api/v1/announcements`、`/api/v1/announcements/{announcement_id}`、`/api/v1/projects/{project_id}/announcements`、`/api/v1/components/{component_id}/announcements` |
| 管理 | `/api/v1/admin/users`、`/api/v1/admin/rules`、`/api/v1/rules/{rule_id}`、`/api/v1/admin/grants`、`/api/v1/grants/{grant_id}/revoke`、`/api/v1/admin/host-keys`、`/api/v1/projects/{project_id}/rules`、`/api/v1/projects/{project_id}/grants` |

## 6. 同步 worker

- 主循环：领取 `jobs` 任务；每 2 秒处理到期投票轮次；每 30 秒扫描到期定时同步；空闲时等待 250 毫秒或退出信号。
- 任务领取：`FOR UPDATE SKIP LOCKED` 选择排队或租约过期的任务，租约 30 分钟，记录 `locked_by` 与 `attempts`。
- 部件串行化：使用 `pg_try_advisory_lock(hashtext(component_id), 20564)`；未取得锁时将任务放回队列并短暂等待。
- 同步流程：`start_run` 锁定部件行、清除 `resync_requested`、写入 `sync_runs` 阶段；`execute_run` 依次导入、导出、统计未解决冲突，最终写入 `status`、`error_code`、`message` 与计数。
- 导入：`import_source_file` 更新或插入 `units`，源哈希变化或条目变为 orphan 时取消开放轮次并失效建议；`import_reference_file` 更新 `unit_reference_texts`；`import_target_file` 更新 `repo_baselines` 并对账定稿与冲突。
- 导出：`export_pending` 读取未推送有效定稿，按目标路径分组，调用 `parser_jobs` 渲染；目标文件缺失时以源文件模板创建；推送使用 `commit-tree` 与 `git push --porcelain`，分支前进时重新拉取并最多重试 3 次；成功后在事务中更新基线与定稿推送状态。
- 自动定稿：`close_due_rounds` 对 `closes_at <= now()` 的 `open` 投票轮次调用 `decide_vote`；唯一领先且满足票数与参与人数阈值时自动定稿，否则转为 `manual_review`。
- 错误码包括 `sync_paused`、`git_timeout`、`git_failed`、`git_configuration_error`、`branch_protected`、`push_rejected`、`push_non_fast_forward`、`sync_partial_failure` 与 `credential_error`。

## 7. 解析 worker

`pt-parser` 以固定并发连接池轮询 `parser_jobs`，领取租约 120 秒，单任务最多尝试 5 次。`kind = extract` 时调用 `pt_xaml::extract`；`kind = render` 时解析 `replacements` 并调用 `pt_xaml::render`。任务在 `spawn_blocking` 中执行，结果、输出字节或错误信息写回同一行。解析队列由 `pt_sync` 入队与读取结果，`pt_parser` 领取并写回结果；`pt_web` 无访问权限。

## 8. Git 与 XAML 边界

- `pt-git` 只接受 `https://` 与 `ssh://` 远程地址，测试开关允许 `file://`；不检出工作树，使用临时 bare 仓库与临时 index；子进程环境清空后重建，禁用 hooks、credential helper、fsmonitor、重定向与交互提示。
- HTTPS 凭据通过一次性 Unix socket 与 `GIT_ASKPASS` 辅助进程传递，不写入 URL、argv 或环境变量；SSH 私钥写入临时目录 `0600` 文件，会话结束删除。
- SSH 主机密钥来自镜像内 `deploy/ssh/known_hosts` 与 `git_host_keys` 表；未固定主机密钥时 fail-closed。`git_host_keys` 新增时由服务端从公钥 blob 重算 SHA256 指纹并校验算法与指纹一致。
- 凭据绑定规范化后的完整远程仓库地址（scheme、用户、主机、端口、仓库路径）；修改远程地址会清除已存凭据。
- `pt-xaml` 限制文件 2 MiB、深度 256、节点 50000、键长度 1024、文本长度 20000 字符；拒绝 `DOCTYPE`、实体声明、未知实体、非 UTF-8、重复 `x:Key` 与非 `ResourceDictionary` 根节点；渲染使用跨度替换并在写回前重新提取校验。
