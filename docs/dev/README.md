# 开发文档

本目录面向 PlainTranslation 的维护者与二次开发者。部署与运维见 [运维手册](../operations.md)，安全模型见 [安全模型与威胁边界](../security.md)。

## 1. 文档索引

- [架构](architecture.md)：进程职责、网络边界、数据流与关键不变量。
- [后端](backend.md)：Rust 工作区、Web 请求管线、API、同步与解析 worker、Git 与 XAML。
- [前端](frontend.md)：静态 SPA、路由、API 调用、国际化、构建与 CSP。
- [数据模型](data-model.md)：表结构、状态机、约束、数据库角色与迁移流程。
- [测试](testing.md)：单元测试、构建检查、容器内 E2E 与调试。

## 2. 术语

| 代码或英文 | 中文 | 定义 |
|---|---|---|
| `project` | 项目 | 翻译工作的顶层范围，包含语言配置、定稿策略、权限规则、公告与部件。 |
| `component` | 部件 | 项目下的 Git 仓库配置，包含远程地址、分支、凭据与资源组。 |
| `resource group` | 资源组 | 部件内按语言映射到仓库文件路径的一组资源文件。 |
| `unit` | 条目（翻译单元） | 资源组内一个 `x:Key` 对应的源文本、状态与历史；界面称“条目”。 |
| `suggestion` | 建议 | 用户在某轮次内提交的候选译文。 |
| `round` | 轮次 | 同一 `unit` 与目标语言的建议集合；状态为 `open`、`manual_review`、`finalized` 或 `cancelled`。 |
| `vote` | 投票 | 用户对轮次内某条建议的选择；每个用户每轮次至多一票。 |
| `finalization` | 定稿 | 某 `unit` 与目标语言的当前生效译文，记录定稿方式 `manual` 或 `vote` 及决策快照。 |
| `sync conflict` | 同步冲突 | 导出时发现仓库目标文件文本与预期基线不一致。 |
| `repo baseline` | 仓库基线 | 最近一次从仓库读取的某 `unit` 目标语言文本、哈希与提交。 |
| `reference text` | 参考文本 | 非目标语言的参考译文，来自参考文件或平台定稿。 |
| `manual grant` | 人工授权 | 平台管理员或项目管理员直接授予的平台或项目角色。 |
| `permission rule` | 权限规则 | 按 GitHub 账号属性动态授予平台或项目角色的条件集合。 |
| `sync run` | 同步任务 | 一次部件同步运行，包含拉取、导入、导出与推送。 |
| `parser job` | 解析任务 | `parser-worker` 队列中的 XAML 提取或渲染任务。 |

## 3. 仓库结构

| 路径 | 内容 |
|---|---|
| `backend/crates/pt-domain` | 领域类型、规则判定、投票判定、Git 地址与路径校验、加密原语、文本与语言标签校验。 |
| `backend/crates/pt-store` | 数据库连接、迁移加载、投票存储、同步队列入队。 |
| `backend/crates/pt-xaml` | XAML 提取、渲染与写回校验。 |
| `backend/crates/pt-git` | Git 会话、凭据传递、主机密钥校验、非强制推送。 |
| `backend/crates/pt-web` | axum HTTP API、认证、授权、项目、翻译、内容与管理接口。 |
| `backend/crates/pt-sync` | 同步 worker、Git 导入导出、冲突对账、投票自动定稿与定时调度。 |
| `backend/crates/pt-parser` | 解析 worker。 |
| `backend/migrations` | PostgreSQL 迁移；当前只有 `0001_init.sql`。 |
| `backend/scripts` | 容器 E2E 测试脚本与 mock GitHub 服务。 |
| `frontend/app` | Nuxt 静态 SPA 源码。 |
| `deploy` | Compose、Caddyfile、Squid 配置、后端 Dockerfile、构建脚本与部署环境示例。 |
| `docs` | 运维、安全与开发文档。 |

## 4. 开发环境

- Rust 工具链：使用工作区 `backend/Cargo.toml` 与 `Cargo.lock`；构建命令使用 `--locked`。
- pnpm：版本以 `frontend/package.json` 的 `packageManager` 为准。
- Python 3：`deploy/build.sh` 用其生成 CSP 哈希；容器 E2E 使用其运行测试脚本。
- Podman 或 Docker 及 Compose：用于容器 E2E 与部署。
- 生产服务不运行 Node；Node 仅用于构建静态 SPA。

## 5. 常用命令

```bash
# 构建发布产物：Rust release 二进制、静态前端、带 CSP 哈希的 Caddyfile
./deploy/build.sh

# 后端单元测试
cd backend && cargo test --workspace --locked

# 前端类型检查
cd frontend && pnpm typecheck

# 前端开发服务器；需自行将 /api/* 与 /auth/* 反向代理到 pt-web
cd frontend && pnpm dev
```

构建产物输出到 `deploy/.build`。容器内 E2E 命令见 [测试](testing.md)。

## 6. 开发约定

- 数据库迁移：当前基线只有 `backend/migrations/0001_init.sql`。后续结构或权限变更新增 `000N_*.sql`，不要修改已执行过的迁移文件。
- 后端接口：JSON 请求与响应字段使用 `camelCase`，JSON 请求结构体启用 `deny_unknown_fields`；成功响应统一为 `{"data": ...}`，错误响应统一为 `{"error": {"code", "message", "details"}}`。
- 敏感数据：令牌、凭据、Cookie、请求体与 XML 原文不得写入日志；新增日志字段前检查脱敏边界。
- 前端：新增文案同时写入 `zh-CN.ts` 与 `en-US.ts`；不使用 `v-html`；请求通过 `useApi` 发出；修改内联脚本或静态资源结构后重新执行 `./deploy/build.sh`。
- 安全相关变更：修改认证、CSRF、加密、Git 凭据、XAML 解析、出口代理或数据库权限时，同步更新 `docs/security.md` 与对应测试。
- 提交：仓库默认启用 GPG 签名；不得绕过签名。
