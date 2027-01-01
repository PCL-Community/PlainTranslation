# 运维手册

## 1. 服务与网络

生产 Compose 中，项目自身镜像从 GitHub Packages 拉取：`ghcr.io/pcl-community/plaintranslation-{web,sync-worker,parser-worker}`（标签由 `deploy/.env` 中 `PT_IMAGE_TAG` 控制，默认 `latest`）；PostgreSQL、Caddy、Squid 直接使用上游镜像 `docker.io/library/postgres:19-trixie`、`docker.io/library/caddy:latest`、`docker.io/ubuntu/squid:latest`。

| 服务 | 网络 | 说明 |
|---|---|---|
| `frontend-init` | 无网络 | 一次性初始化：复用 `web` 镜像，把静态 SPA 和构建期 Caddyfile 复制到 `site` 共享卷后退出 |
| `caddy` | `edge`、`webnet` | 官方 Caddy 镜像；唯一公网入口，80/443（或 `.env` 中映射端口）只读挂载 `site` 卷托管静态 SPA（`/` 与所有客户端路由回退 `/200.html`），`/api/*`、`/auth/*` 反向代理到 `web:8080` |
| `web` | `webnet`、`dbnet`、`gitnet`（后两者 internal） | axum API；GitHub API 经 Squid；数据库角色 `pt_web` |
| `sync-worker` | `dbnet`、`gitnet`（internal） | Git 拉取/直接推送、定时调度、自动定稿；角色 `pt_sync` |
| `parser-worker` | `dbnet`（internal） | 仅解析队列；角色 `pt_parser`；无出口、无凭据 |
| `postgres` | `dbnet`（internal） | 官方 PostgreSQL 19 镜像；不发布端口；数据卷 `/opt/pt/postgres`；只读挂载 `deploy/postgres/init` 做首次角色初始化 |
| `migrate` | `dbnet`（internal） | 一次性迁移；角色 `pt_owner`；复用 `web` 镜像 |
| `squid` | `gitnet`（internal）、`egressnet` | 上游 Ubuntu Squid 镜像 + 只读挂载的 `deploy/squid/squid.conf`；出口 CONNECT 代理，仅公网 443/22，阻断私网/回环/元数据 |

- 所有容器数据/运行临时目录都在容器内 `/opt/pt/` 下：PostgreSQL 数据卷挂 `/opt/pt/postgres`；Caddy 的 data/config 卷挂 `/opt/pt/caddy/data` 与 `/opt/pt/caddy/config`；前端静态文件位于 `site` 共享卷 `/opt/pt/site`；各服务临时目录为 `/opt/pt/tmp` tmpfs（HOME/TMPDIR 也指向这里）。除只读挂载的 `deploy/postgres/init` 与 `deploy/squid/squid.conf` 外，没有宿主机数据/密钥 bind mount，也没有 Compose secret 文件挂载；两个配置挂载在 SELinux 主机上使用 `security_opt: label=disable`。
- 后端镜像以 UID 65534 运行，根文件系统只读、`cap_drop: ALL`，无需额外能力。PostgreSQL 官方 entrypoint 需要 `CHOWN/DAC_OVERRIDE/FOWNER/SETGID/SETUID` 初始化数据卷。Caddy 仅保留 `NET_BIND_SERVICE`；Squid 以上游镜像内 `proxy` 用户（13:13）运行，不需要额外能力。
- 生产服务中**没有任何 Node 进程**：前端在构建阶段由 `pnpm generate` 输出静态 SPA，连同构建期生成的内联脚本 CSP 哈希 Caddyfile 一起打进项目 `web` 镜像；`frontend-init` 将这些文件复制到 `site` 卷，官方 Caddy 镜像只读挂载该卷。`tag` 推送 `vX.X.X` 时由 `.github/workflows/publish-images.yml` 构建并发布 3 个项目镜像到 GHCR（`web`、`sync-worker`、`parser-worker`）。后端二进制在 CI/构建机用全局 cargo 编译（本地开发时有 kache 缓存），生产运行时镜像不含编译器。
- 生产部署不需要 Rust、Node 或自建基础镜像；PostgreSQL/Caddy/Squid 使用上游镜像，只有项目应用镜像发布到 GHCR。

## 2. `.env` 与密钥

所有部署配置和密钥都在 `deploy/.env`（由 `deploy/.env.example` 复制），Compose 读取后注入容器环境变量；`deploy/.env` 已被 `.gitignore` 忽略，应设置 `chmod 600`。请勿提交或打印该文件。

| 变量 | 生成/说明 |
|---|---|
| `PT_SITE_ADDRESS` / `PT_PUBLIC_URL` | 站点地址，如 `https://translate.example.com` |
| `PT_GITHUB_CLIENT_ID` / `PT_GITHUB_CLIENT_SECRET` | GitHub OAuth App；回调地址 `https://域名/auth/github/callback` |
| `PT_BOOTSTRAP_ADMIN_GITHUB_IDS` | 初始平台管理员 GitHub **数字 ID**，逗号分隔 |
| `PT_DB_PASSWORD_OWNER` / `PT_DB_PASSWORD_WEB` / `PT_DB_PASSWORD_SYNC` / `PT_DB_PASSWORD_PARSER` | PostgreSQL 角色密码，分别用 `openssl rand -hex 24` 生成（十六进制可避免 SQL/URL 转义问题） |
| `PT_SESSION_KEY` / `PT_OAUTH_KEY` / `PT_GIT_CREDENTIAL_KEY` | 应用密钥，分别用 `openssl rand -hex 32` 生成；分别用于会话/CSRF/限流 HMAC（CSRF 由 session 子密钥派生）、OAuth verifier 与 refresh token 加密、Git 凭据加密 |
| `PT_IMAGE_TAG` | `latest` 或发布的 `vX.X.X` |
| `PT_HTTP_PORT` / `PT_HTTPS_PORT` | 可选，默认 80/443 |

- 环境变量对能访问宿主机或 Podman/Docker socket 的管理员可见；请限制部署机访问并保护 `.env`。数据库初始化脚本只在首次建立数据卷时设置角色密码；之后轮换数据库密码需要用 `psql` 执行 `ALTER ROLE ... PASSWORD ...`，再同步更新 `.env` 并重启服务。
- 替换密钥的后果：
  - `PT_GIT_CREDENTIAL_KEY`：所有部件需重新保存凭据（SSH 需把新公钥加到仓库并移除旧公钥）。
  - `PT_OAUTH_KEY`：用户需重新登录以获得新 refresh token。
  - `PT_SESSION_KEY`：所有用户被登出，CSRF/会话全部轮换并需重新登录。
- GitHub OAuth 过期令牌（access 8h / refresh 6 个月，refresh 轮换）：`sync-worker` 不读取 OAuth 凭据；`web` 在令牌过期时 fail closed 规则授权并提示重新登录。用户最后会话登出会删除 refresh token。

## 3. 数据库与迁移

- 迁移内嵌在 `pt-migrate` 二进制中，由 `migrate` 一次性服务在启动时执行。`backend/crates/pt-store/build.rs` 跟踪 `backend/migrations` 目录，新增 `000N_*.sql` 后会触发重新编译。
- 角色由官方 PostgreSQL 镜像首次初始化时只读挂载执行的 `deploy/postgres/init/01-roles.sh` 创建，密码来自 `.env` 注入的环境变量；迁移中的 `GRANT` 只在角色存在时执行。首次启动顺序为 `postgres` → `migrate` → 应用。已存在数据卷时初始化脚本不会重跑；新增角色/权限变更写入新迁移。
- 备份建议（宿主机运维执行，应用不自动做）：
  ```bash
  podman exec plaintranslation_postgres_1 pg_dump -U pt_owner -Fc plaintranslation > backup-$(date +%F).dump
  ```
  恢复前先停止 `web`/`sync-worker`/`parser-worker`；恢复后核对 `_sqlx_migrations` 版本。备份包含加密后的凭据密文，但**不包含** `.env` 中的密钥，需要分开安全保存。
- 数据卷 `pgdata` 挂载到容器 `/opt/pt/postgres`（`PGDATA=/opt/pt/postgres`）；升级 PostgreSQL 主版本必须 dump/restore 或 `pg_upgrade`，不要直接替换镜像。

## 4. 同步与故障处理

- 触发方式：项目管理页/部件页“立即同步”；worker 每 30s 扫描到期定时同步（项目 `syncIntervalMinutes`）；定稿/冲突重新应用后排队导出。无 webhook，最长外部变更感知延迟为一个同步间隔。
- 一次同步：模板先清 `components.resync_requested`；拉取/解析/导入后，再导出所有可推送定稿并直接推送配置分支。失败文件不会阻塞其他文件；错误记录在 `sync_runs.message/error_code`，敏感信息已脱敏。
- 常见 `error_code`：
  - `sync_paused`：部件同步已关闭。
  - `git_timeout`/`git_failed`/`git_configuration_error`：网络/凭据/主机密钥/协议问题（查看 `sync_runs.message` 与 worker 日志；不会记录秘密）。
  - `branch_protected`/`push_rejected`/`push_non_fast_forward`：远端分支保护、拒绝或持续竞争；平台不会强推。需要调整分支保护/配置或稍后重试。
  - `sync_partial_failure`：部分文件解析/导入失败，仍推送了其他可安全文件；修复文件或映射后重新同步。
  - `conflict` 状态不是异常：同一节点在定稿后被仓库外部修改，等待评审在部件页/工作台处理（接受仓库版本或重新应用平台版本）。
- 同步卡在 queued/running：查 `podman compose logs sync-worker parser-worker`；`jobs`/`sync_runs` 有租约与对账 trailer，worker 重启后可重领过期任务。检查数据库时间与 `sync_runs` 唯一活跃约束。
- 修改项目语言/资源组：移除语言映射不会删除历史单元；当前映射中被移除的目标文件不会自动回写/清理仓库文件。建议在上线前固定映射，变更后在部件页重新同步并关注 `orphan`/冲突。
- 暂停/应急：部件页“暂停同步”阻止队列新任务；撤销平台管理员/项目授权立即生效；替换仓库凭据后旧凭据不再使用；可疑情况下先暂停同步、撤销授权、轮换 `PT_GIT_CREDENTIAL_KEY` 并重新录入凭据。

## 5. 升级与回滚

1. 备份数据库。
2. 编辑 `deploy/.env`，把 `PT_IMAGE_TAG` 设为新发布标签（如 `v1.2.3`）或保留 `latest`。
3. 在 `deploy/` 目录执行 `podman compose pull && podman compose up -d`（Docker 用 `docker compose`）。`migrate` 会先执行数据库迁移，再启动新版本应用。
4. 回滚时把 `PT_IMAGE_TAG` 改回旧标签并 `pull && up -d`；注意迁移可能已前进，优先代码回滚保留新 schema，或恢复备份（会丢失备份之后的写操作）。
5. 变更后检查：`/api/v1/meta`、管理员登录、一次手动同步、一次公告/术语写入、worker 日志无错误。
6. 维护者发布：推送 `vX.X.X` 格式 tag 会触发 GitHub Actions 编译并推送 3 个项目 GHCR 镜像（`web`、`sync-worker`、`parser-worker`），同时更新 `latest`；PostgreSQL/Caddy/Squid 不重新打包，部署时直接拉取上游镜像。首次发布后请在 GitHub Packages 设置中把镜像包设为 public，匿名部署端才能直接 `podman compose pull`。本地自建测试镜像使用 `./deploy/build.sh` 后在 `compose.e2e.yaml` 覆盖层中构建。

## 6. 监控与日志

- 当前无内置指标/Tracing 导出；最小监控建议：
  - Caddy 访问日志/上游日志；`sync_runs` 最近失败与 conflict 数；`sync_conflicts` 未解决数；`jobs` 排队/过期数；`audit_events` 管理操作。
  - `podman compose ps`、`logs --tail`；`web` 健康检查 `/healthz`（存活）与 `/readyz`（数据库）。
  - 定期备份校验与恢复演练。
- 日志不输出 Cookie、令牌、授权头、请求体或 XML 原文；OAuth 回调 query 不进入日志（按 path 记录）。若需临时 debug 日志，不要打开 HTTP body/header 记录或 Git 凭证环境。

## 7. 资源与性能

- 数据库表：`units` 以 `(resource_group_id, key)` 唯一，删除或改名 key 不会物理删除历史（orphan 保留）。翻译工作台列表固定每页 50 条、游标 `(key,id)`，搜索使用 `ILIKE`（大数据量项目可后续加 trigram 索引）。
- 同步 worker 每部件串行（数据库 advisory lock + `sync_runs` 唯一活跃状态）；多副本可同时处理不同部件。
- 解析器每任务在 `spawn_blocking` 中执行；单文件 2MiB 上限，DB 队列有 `attempts < 5` 限制。过期任务超过重试次数时会滞留，需人工清理/重新触发。
- Compose 已限制 tmpfs 大小（sync 256MB、其他 16–64MB）；仓库很大时应先调整 `sync-worker` 的 tmpfs 限额，并确认部分克隆被远端支持（GitHub 支持；不支持时连接会明确失败，不会下载无界仓库）。

## 8. 容器内 E2E

本地端到端测试全程在容器内执行，不运行宿主机测试脚本：

```bash
# 仓库根目录：宿主机全局工具链编译 Rust、生成静态 SPA 和带 CSP 哈希的 Caddyfile
./deploy/build.sh

cd deploy
cp e2e.env.example .env.e2e
podman-compose --env-file .env.e2e \
  -f compose.yaml -f compose.e2e.yaml --profile e2e build
podman-compose --env-file .env.e2e \
  -f compose.yaml -f compose.e2e.yaml up -d
podman-compose --env-file .env.e2e \
  -f compose.yaml -f compose.e2e.yaml --profile e2e run --rm --no-deps e2e-runner
# 成功时日志包含 E2E OK

podman-compose --env-file .env.e2e \
  -f compose.yaml -f compose.e2e.yaml --profile e2e down -v --remove-orphans
```

`compose.e2e.yaml` 仅用于测试：把生产 GHCR 镜像替换成本地构建镜像，GitHub 端点指向容器内 `mock-github`，sync-worker 使用 `/opt/pt/fixture/remote.git` 本地 bare 夹具并开启测试用本地协议开关；夹具和临时文件也都在 `/opt/pt/` 的测试卷/tmpfs 中；PostgreSQL/Caddy/Squid 继续直接复用上游镜像。生产部署不要带 `-f compose.e2e.yaml` 或 `--profile e2e`。

## 9. 当前已知运维限制

- Caddy 与 Squid 使用上游镜像的 `latest` 标签，PostgreSQL 固定 19 主版本；部署端建议固定 `PT_IMAGE_TAG` 为 `vX.X.X`，对上游镜像有更高可重复性要求时可通过 digest 固定。
- GHCR 镜像包首次发布后默认可能不是 public；维护者需在 GitHub Packages 中设置公开，或由部署者先 `podman login ghcr.io`。
- `.env` 方式注入密钥使环境变量对部署主机管理员/容器运行时可见，必须限制宿主机与 Podman/Docker socket 访问并保护 `.env` 文件权限。
- 尚未接入外部反向代理前置；若使用外部代理，请确保 `/api/*`、`/auth/*` 与其余路径路由正确、传递 Cookie/Set-Cookie、设置 Host 与真实客户端 IP，并且不要缓存认证页面。
- 当前无邮件/Webhook 通知；公告与工作台是主要通知渠道。
