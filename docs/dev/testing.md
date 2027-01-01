# 测试

## 1. 测试层次

| 层次 | 范围 | 命令或入口 |
|---|---|---|
| 后端单元测试 | 领域逻辑、规则匹配、投票判定、Git 地址与路径校验、XAML 提取与渲染、Git 会话与推送。 | `cd backend && cargo test --workspace --locked` |
| 前端类型检查 | Vue 与 TypeScript 类型。 | `cd frontend && pnpm typecheck` |
| 构建检查 | Rust release 二进制、静态 SPA、`200.html`、CSP 哈希与 Caddyfile。 | `./deploy/build.sh` |
| 容器 E2E | 完整 OAuth、API、PostgreSQL、同步 worker、解析 worker、Caddy、mock GitHub 与 Git 夹具。 | `deploy/compose.e2e.yaml` 与 `backend/scripts/e2e_test.py` |

前端目前没有独立单元测试，界面与请求流程由类型检查和容器 E2E 覆盖。

## 2. 后端单元测试

现有测试分布在以下模块：

- `pt-domain`：权限规则匹配与 TTL、邮箱域名边界、投票判定、文本校验、语言标签规范化、Git 远程地址与分支/路径校验。
- `pt-git`：使用临时 bare 仓库验证浅层部分克隆、文件读取、提交与非强制推送；验证符号链接路径被拒绝。
- `pt-xaml`：验证 WPF 与 Avalonia 样本提取、跨度替换保留原字节与 EOL、前导大括号转义、哈希冲突、空白冲突、`DOCTYPE`、未知实体、重复 `x:Key`、错误根节点、非法编码与超限文件。

测试不依赖外部网络；`pt-git` 测试需要本机存在 `git`。

## 3. 构建检查

`./deploy/build.sh` 在宿主机或 CI 中执行：

1. `cargo build --release --locked --bins` 编译 `pt-web`、`pt-sync`、`pt-parser`、`pt-migrate`。
2. 若 `frontend/node_modules` 不存在则执行 `pnpm install --frozen-lockfile`；随后执行 `pnpm generate`。
3. 校验 `frontend/.output/public/index.html` 存在，必要时由 `index.html` 生成 `200.html`，删除顶层路由目录（保留 `_nuxt`）。
4. 复制二进制、静态文件与 Caddyfile 到 `deploy/.build`，并用 Python 脚本计算内联脚本 SHA-256 哈希替换 `PT_CSP_SCRIPT_HASHES_PLACEHOLDER`。

构建成功后，`deploy/.build` 是容器镜像与 E2E 的输入。

## 4. 容器 E2E

E2E 全程在容器内运行，不运行宿主机测试脚本。完整命令见 [运维手册第 8 节](../operations.md#8-容器内-e2e)，基本流程：

```bash
./deploy/build.sh

cd deploy
cp e2e.env.example .env.e2e
podman-compose --env-file .env.e2e -f compose.yaml -f compose.e2e.yaml --profile e2e build
podman-compose --env-file .env.e2e -f compose.yaml -f compose.e2e.yaml up -d
podman-compose --env-file .env.e2e -f compose.yaml -f compose.e2e.yaml --profile e2e run --rm --no-deps e2e-runner
podman-compose --env-file .env.e2e -f compose.yaml -f compose.e2e.yaml down -v --remove-orphans
```

最后一条命令会停止并删除 E2E 容器与数据卷；不要在生产环境或生产 Compose 项目上执行。

### 4.1 测试脚本结构

`backend/scripts` 下的模块：

| 文件 | 职责 |
|---|---|
| `e2e_test.py` | 主流程编排与断言；按步骤验证登录、项目、同步、条目列表、建议、投票、定稿、导出、冲突、权限与凭据。 |
| `e2e_support.py` | 环境变量、`E2EFailure`、`require`、`step`、`psql`、`http_json`、mock GitHub 用户切换与就绪等待。 |
| `e2e_fixture.py` | `GitFixture`：创建临时 bare 仓库与工作目录、写入源 XAML、提交、推送、调整仓库权限、克隆外部编辑副本。 |
| `e2e_client.py` | `Client`：CookieJar、OAuth 登录、CSRF 与幂等头、API 请求、错误断言、同步轮询与条目详情等待。 |
| `e2e_web_checks.py` | CSP 响应头、内联脚本哈希、静态 SPA 外壳、缓存头与 JS 资源检查。 |
| `mock_github.py` | 测试用 GitHub OAuth/API 模拟服务；支持 `/__mock/user` 切换 mock 用户。 |

E2E 使用 `mock-admin`（GitHub ID 1001，初始平台管理员）、`mock-bob`、`mock-carol` 三个用户。测试通过 `psql` 直接把投票轮次 `closes_at` 调整到过去，触发同步 worker 的自动定稿。Git 夹具位于 `/opt/pt/fixture/remote.git`，`sync-worker` 通过测试开关使用本地 `file://` 远程地址。

### 4.2 E2E 覆盖范围

- OAuth 登录、平台管理员初始化、项目/部件/资源组创建、术语与三级公告创建。
- 首次同步导入、条目状态与计数、搜索、相邻条目、筛选与越权隔离。
- 建议创建、禁止自投、投票计数、投票到期自动定稿与 Git 推送、人工定稿与目标文件更新。
- 静态 SPA 外壳、CSP 哈希、静态资源缓存与 `/api/*` 路由。
- 外部修改仓库触发同步冲突、`reapplyFinal` 解决冲突、定稿历史。
- GitHub 属性规则授予与撤销平台评审权限、受限项目可见性与人工项目授权/撤销。
- HTTPS 凭据在仓库路径或主机变化时清除。

## 5. 调试

- `web` 访问日志只记录请求方法、路径、状态码与耗时，不记录查询串、Cookie、授权头或请求体；业务日志不得输出令牌、凭据或请求体。
- 同步失败优先查看 `sync_runs.error_code`、`sync_runs.message` 与 `sync_runs.phase`；解析失败查看 `parser_jobs.error`、`attempts` 与 `lease_until`。
- `web` 健康检查为 `GET /healthz`（存活）与 `GET /readyz`（数据库）；这两个路径不经过 Caddy，仅用于容器内检查。
- 浏览器端问题先检查 `/api/v1/session/context` 返回、Cookie 的 `Secure`/`SameSite` 属性与 `Origin` 是否等于 `PT_PUBLIC_URL`。
- 静态页面脚本被 CSP 拦截时，确认已重新执行 `./deploy/build.sh` 且部署的 Caddyfile 包含最新内联脚本哈希。
- E2E 失败时查看 `e2e-runner` 输出与 `web`、`sync-worker`、`parser-worker` 日志；脚本会打印失败步骤与断言信息。

## 6. 新增测试的要求

- 修改认证、CSRF、权限规则、Git 凭据、XAML 解析或导出逻辑时，补充对应单元测试或 E2E 步骤。
- 修改数据库结构或权限时，先在临时 PostgreSQL 或 E2E 中验证迁移与角色权限。
- 新增内联脚本或修改静态资源结构后，必须重新构建并检查 CSP。
- 测试代码不得写入真实凭据、真实域名或生产环境地址。
