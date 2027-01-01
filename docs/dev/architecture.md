# 架构

## 1. 进程与职责

| 服务 | 职责 | 数据与网络 |
|---|---|---|
| `web` | axum HTTP API；GitHub OAuth；会话、授权、项目、翻译、内容与管理接口；定时清理过期数据。 | 连接 `postgres`；经 `squid` 访问 GitHub；角色 `pt_web`；网络 `webnet`、`dbnet`、`gitnet`。 |
| `sync-worker` | 拉取与推送 Git 仓库；导入源文件与参考文件；导出定稿；处理同步冲突；投票到期自动定稿；定时入队同步任务。 | 连接 `postgres`；经 `squid` 访问 Git 远端；角色 `pt_sync`；网络 `dbnet`、`gitnet`。 |
| `parser-worker` | 消费 `parser_jobs`，执行 XAML 提取与渲染。 | 仅连接 `postgres`；角色 `pt_parser`；网络 `dbnet`；无外网、无 Git 凭据。 |
| `migrate` | 启动时执行内嵌迁移。 | 连接 `postgres`；角色 `pt_owner`；一次性任务。 |
| `postgres` | 唯一持久化数据库。 | 仅 `dbnet`；不发布端口。 |
| `caddy` | 唯一公网入口；托管静态 SPA；将 `/api/*` 与 `/auth/*` 代理到 `web:8080`；设置安全响应头。 | 网络 `edge`、`webnet`；只读挂载 `site` 卷。 |
| `squid` | 出口 CONNECT 代理；仅允许公网 443/22；阻断私网、回环、链路本地与元数据地址。 | 网络 `gitnet`、`egressnet`。 |
| `frontend-init` | 将 `web` 镜像内的静态 SPA 与构建期 Caddyfile 复制到 `site` 卷后退出。 | 无网络。 |

## 2. 数据流

### 2.1 登录与会话

1. 浏览器访问 `/auth/github/start`，`web` 生成一次性 `state`、PKCE `S256` verifier 与浏览器绑定令牌，并写入 `oauth_login_attempts`。
2. 浏览器跳转 GitHub 授权页；回调 `/auth/github/callback` 校验 `state`、浏览器绑定 Cookie 与一次性消费状态。
3. `web` 用授权码换取 GitHub access/refresh token，读取用户身份与组织、团队、主邮箱属性，创建或更新 `users` 及成员关系表。
4. `web` 新建随机会话，数据库只保存令牌 HMAC，浏览器收到 `HttpOnly`、`Secure`、`SameSite=Lax` 会话 Cookie。刷新令牌用 `PT_OAUTH_KEY` 加密保存。
5. 后续请求由 `auth_middleware` 查询会话；写请求额外校验 `Origin`、`Content-Type` 与 `X-CSRF-Token`。GitHub 属性按读 TTL 24 小时、写 TTL 15 分钟刷新，过期或失败时规则权限 fail-closed。

### 2.2 同步导入

1. `web` 或定时扫描调用 `enqueue_sync_run`，在 `sync_runs` 与 `jobs` 中入队。
2. `sync-worker` 领取 `jobs`，按部件获取数据库 advisory lock，更新 `sync_runs` 状态并清除 `components.resync_requested`。
3. `sync-worker` 读取部件远程地址、分支与凭据，建立临时 bare 仓库，执行浅层部分克隆（`--depth=1`、`--filter=blob:none`）。
4. 按资源组读取源文件与参考文件，经 `parser_jobs` 交给 `parser-worker` 提取条目；源文本变化时取消该条目的开放轮次与建议。
5. 读取目标语言文件并更新 `repo_baselines`，调用对账逻辑创建、保留或解决 `sync_conflicts`。

### 2.3 翻译协作与定稿

1. `web` 读取项目可见性与访问快照，计算平台能力与项目能力：`can_read`、`can_suggest_vote`、`can_review`、`can_manage`。
2. 用户创建建议时，`web` 在 `rounds` 中查找或创建开放轮次，写入 `suggestions`；同一轮次内建议作者不能给自己的建议投票。
3. 投票写入 `votes`，并追加 `vote_events`。投票为 upsert，撤回投票会删除当前投票记录。
4. 评审手动定稿或投票到期自动定稿时，`finalize_suggestion` 锁定条目与轮次，写入或替换 `finalizations`，把轮次置为 `finalized`，并排队 `export` 同步任务。
5. 定稿、撤回定稿或冲突重新应用均通过事务与行锁保证同一 `unit` 与语言只有一条有效定稿。

### 2.4 定稿导出

1. `sync-worker` 重新拉取远程分支，读取所有未推送的有效定稿。
2. 按目标文件分组；目标文件不存在时以源文件为模板。经 `parser-worker` 渲染替换文本，并校验“只修改目标条目、其余内容不变”。
3. `pt-git` 通过临时 index 与 `commit-tree` 生成提交，执行非强制 fast-forward 推送；分支前进时重新拉取并重试，最多 3 次。
4. 推送成功后在事务中更新 `repo_baselines` 与 `finalizations.pushed_at`；推送前或渲染时发现基线不一致，则写入 `sync_conflicts` 等待评审处理。
5. 同步任务失败信息写入 `sync_runs.message` 与 `sync_runs.error_code`，敏感信息在进入数据库前脱敏。

### 2.5 投票自动定稿

`sync-worker` 每 2 秒扫描到期投票轮次，计算票数与参与人数；满足阈值且唯一领先时自动定稿，否则转为 `manual_review`。每 30 秒扫描到期部件并入队定时同步。

## 3. 信任边界与隔离

- 不可信输入包括 Git 仓库内容、GitHub API 响应、浏览器请求体与 OAuth 查询参数。
- 高价值资产包括 Git 写凭据、GitHub refresh token、会话令牌、权限数据与定稿状态。
- `web` 不能读取 `component_credential_secrets.ciphertext`；`sync-worker` 唯一具备 Git 凭据解密能力；`parser-worker` 无网络与凭据。
- `web`、`sync-worker` 无公网出口，只能经 `squid` 访问公网 443/22；`parser-worker` 与 `postgres` 无出口。
- 静态 SPA 由 `caddy` 直接托管，生产环境不运行 Node 或 SSR 服务。
- 详细控制与已知限制见 [安全模型与威胁边界](../security.md)。

## 4. 关键不变量

- 同一 `unit` 与语言至多一个开放轮次（`rounds_one_active_uq`）。
- 同一 `unit` 与语言至多一条有效定稿（`finalizations_active_uq`）。
- 同一 `unit` 与语言至多一条未解决同步冲突（`sync_conflicts_active_uq`）。
- 同一部件至多一个排队或运行中的同步任务（`sync_runs_one_active_uq`）。
- 同一部件的同步任务由 advisory lock 串行化；多个 worker 副本可并行处理不同部件。
- 每个条目的目标语言导出以仓库基线为前置条件；基线不匹配时进入冲突，不自动覆盖仓库修改。
- 写操作的行锁顺序统一为 `unit -> round/finalization/conflict`，避免死锁。
