# 数据模型

数据库为 PostgreSQL 19，完整结构与权限位于 `backend/migrations/0001_init.sql`。角色由 `deploy/postgres/init/01-roles.sh` 在首次初始化数据卷时创建。

## 1. 通用约定

- 主键使用 UUID v7（`pt_domain::new_id`）；时间列使用 `timestamptz`，默认 `now()`。
- 枚举值通过 `CHECK` 约束实现，不创建 PostgreSQL 枚举类型。
- 结构化决策快照、规则条件与任务载荷使用 `jsonb`。
- 所有查询使用参数绑定；动态排序与比较符号只来自固定枚举映射。
- 唯一约束与部分唯一索引承担并发 CAS 约束；写事务使用行锁与一致的加锁顺序。

## 2. 表分组

| 分组 | 表 | 用途 |
|---|---|---|
| 身份与认证 | `users`、`github_org_memberships`、`github_team_memberships`、`github_oauth_credentials`、`oauth_login_attempts`、`sessions` | GitHub 用户、组织与团队属性、加密的 refresh token、一次性 OAuth 登录尝试、会话 HMAC 与有效期。 |
| 权限 | `manual_role_grants`、`permission_rules` | 平台与项目角色的人工授权及按 GitHub 属性的动态规则。 |
| 项目与部件 | `projects`、`project_locales`、`components`、`component_credentials`、`component_credential_secrets`、`git_host_keys`、`resource_groups`、`resource_group_files` | 项目语言与策略、部件 Git 配置、凭据元数据与密文、固定的 SSH 主机密钥、资源组与文件映射。 |
| 翻译与投票 | `units`、`unit_reference_texts`、`repo_baselines`、`rounds`、`suggestions`、`votes`、`vote_events`、`finalizations`、`sync_conflicts` | 条目源文本、参考文本、仓库基线、轮次、建议、投票与事件、定稿历史、同步冲突。 |
| 同步与任务 | `sync_runs`、`jobs`、`parser_jobs` | 同步运行记录、同步任务队列、解析任务队列。 |
| 内容 | `glossary_terms`、`glossary_translations`、`announcements` | 项目术语与翻译、三级公告（全站、项目、部件）。 |
| 基础设施 | `idempotency_keys`、`rate_limits`、`audit_events` | 幂等键、窗口限流计数、审计事件。 |

## 3. 状态与取值

| 表或字段 | 取值 |
|---|---|
| `projects.visibility` | `authenticated`（所有已登录用户可读）、`restricted`（仅平台管理员或有项目授权/规则匹配的用户可读）。 |
| `projects.finalize_mode` | `manual`（人工定稿）、`vote`（投票定稿）。 |
| `units.status` | `active`、`orphan`。 |
| `rounds.mode` / `rounds.state` | 模式 `manual`、`vote`；状态 `open`、`manual_review`、`finalized`、`cancelled`。 |
| `suggestions` | `withdrawn_at` 表示作者撤回；`invalidated_at` 表示源文本变化等导致的失效。 |
| `votes` | 主键 `(round_id, voter_id)`；支持 `invalidated_at` 与无效原因。 |
| `finalizations.method` | `manual`、`vote`；有效定稿由 `superseded_at IS NULL AND revoked_at IS NULL` 判定。 |
| `sync_conflicts.resolution` | `accept_repo`、`reapply_final`。 |
| `sync_runs.status` / `trigger` | 状态 `queued`、`running`、`succeeded`、`failed`、`conflict`；触发 `manual`、`export`、`periodic`。 |
| `jobs.status` | `queued`、`running`、`done`、`failed`；租约与重试由 `attempts`、`max_attempts`、`lease_until` 控制。 |
| `parser_jobs.kind` / `status` | 类型 `extract`、`render`；状态 `queued`、`running`、`done`、`failed`。 |
| `manual_role_grants` | `scope` 为 `platform` 或 `project`；平台角色 `platform_admin`、`platform_reviewer`；项目角色 `member`、`reviewer`、`manager`。 |
| `permission_rules.conditions` | 条件数组，元素类型 `account_age_days`、`email_domain`、`github_org`、`github_team`；数量 1 至 16。 |
| `announcements.scope` | `global`、`project`、`component`；通过外键与 `CHECK` 保证范围与关联列一致。 |

## 4. 关键约束与索引

- `rounds_one_active_uq`：`(unit_id, locale) WHERE state IN ('open', 'manual_review')` 唯一，保证同一条目与语言至多一个开放轮次。
- `finalizations_active_uq`：`(unit_id, locale) WHERE superseded_at IS NULL AND revoked_at IS NULL` 唯一，保证有效定稿唯一。
- `finalizations_round_uq`：每个轮次至多一条定稿记录。
- `sync_conflicts_active_uq`：`(unit_id, locale) WHERE resolved_at IS NULL` 唯一。
- `sync_runs_one_active_uq`：`component_id WHERE status IN ('queued', 'running')` 唯一。
- `components_remote_branch_uq`：`(git_scheme, git_host, git_port, git_path, branch)` 在未归档部件中唯一。
- `components_project_name_uq` 与 `resource_groups(component_id, name)`：名称唯一。
- `components` 的 `git_host`、`resource_group_files.repo_path` 与 `units.key` 有格式与长度 `CHECK`；仓库路径拒绝绝对路径、`..`、`.git`、反斜线与控制字符。
- `units` 以 `(resource_group_id, key)` 唯一；条目源文本变化或键被移除时，历史条目保留为 `orphan`。
- `component_credentials.bound_origin` 长度 8 至 2048，保存完整规范化远程仓库地址。
- `git_host_keys` 以 `(host, port, key_type, fingerprint_sha256)` 唯一。
- `sessions.token_hmac`、`oauth_login_attempts.state_hmac`、`users.github_id` 唯一。
- `idempotency_keys` 以 `(user_id, route, key)` 为主键；`rate_limits` 以 `(bucket, window_start)` 为主键。
- 常用查询索引包括 `units_group_status_idx`、`suggestions_round_idx`、`votes_suggestion_idx`、`sync_runs_component_idx`、`parser_jobs_claim_idx`、`announcements_active_idx`、`audit_events_actor_idx` 与 `audit_events_target_idx`。

## 5. 数据库角色与权限

| 角色 | 用途 | 权限要点 |
|---|---|---|
| `pt_owner` | 迁移与数据库所有者 | 由 PostgreSQL 初始化创建，执行 `pt-migrate`；拥有 DDL 权限。 |
| `pt_web` | `web` 服务 | 对业务表通常拥有 `SELECT`、`INSERT`、`UPDATE`；仅对会话、OAuth 尝试、幂等键、限流、成员关系、项目语言、凭据元数据与密文、资源组文件、投票、术语等需要清理或替换的表拥有 `DELETE`；公告只能插入、查询与更新，归档通过 `archived_at` 实现；`units` 只有 `SELECT` 与列级 `UPDATE (updated_at)`；`unit_reference_texts` 与 `repo_baselines` 只读；`sync_runs` 与 `jobs` 只有 `SELECT`、`INSERT`；`component_credential_secrets` 允许 `INSERT`、`UPDATE`、`DELETE` 与列级 `SELECT (component_id)`，不能读取密文；`audit_events` 允许 `SELECT`、`INSERT`。 |
| `pt_sync` | `sync-worker` | 只读 `projects`、`project_locales`、`git_host_keys`、`resource_groups`、`resource_group_files`、`votes`、`component_credential_secrets`；读写 `components`、`component_credentials`、`rounds`、`suggestions`；读写 `units`、`unit_reference_texts`、`repo_baselines`、`finalizations`、`sync_conflicts`、`sync_runs`、`jobs`；可删除 `unit_reference_texts`、`repo_baselines`；对 `parser_jobs` 可查询、插入与删除；`audit_events` 仅可插入；不能访问 `users`、成员关系、授权、规则、公告与术语表。 |
| `pt_parser` | `parser-worker` | 仅 `SELECT`、`UPDATE` `parser_jobs`。 |

- 迁移中的 `GRANT` 仅在对应角色存在时执行；角色不存在时跳过，便于非 Compose 环境复用迁移。
- 敏感列隔离：Git 凭据密文仅 `pt_sync` 可读；GitHub refresh token 密文由 `pt_web` 读取用于刷新；日志与接口不返回明文。

## 6. 迁移流程

- `backend/crates/pt-store/build.rs` 监听 `backend/migrations` 目录变化并触发重新编译；`pt-store` 通过 `sqlx::migrate!` 将迁移内嵌到二进制。
- 当前基线只有 `0001_init.sql`。后续结构或权限变更必须新增 `000N_*.sql`，不得修改已应用的迁移文件。
- Compose 启动顺序为 `postgres` → `migrate` → 应用服务；`migrate` 使用 `pt_owner` 连接并等待数据库就绪。
- 已存在数据卷时 `deploy/postgres/init/01-roles.sh` 不会重跑；新增角色或权限调整必须写入新迁移。
- 备份与恢复流程见 [运维手册](../operations.md)。
