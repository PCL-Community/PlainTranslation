# 前端

前端是 Nuxt 4 静态 SPA，源码位于 `frontend/app`。生产环境只部署构建产物，由 `caddy` 托管，不运行 Node 或 SSR 服务。

## 1. 运行时形态

- `frontend/nuxt.config.ts` 设置 `ssr: false`，使用 `@nuxt/ui`，关闭 `fonts` 与 `colorMode`，图标由 `clientBundle` 本地打包。
- 构建命令为 `pnpm generate`，输出 `frontend/.output/public`；`deploy/build.sh` 负责生成 `200.html`、清理顶层路由目录并复制到 `deploy/.build/frontend`。
- 生产构建在 CI 或构建机执行；运行时镜像只包含静态文件与后端二进制。

## 2. 目录与模块

| 路径 | 内容 |
|---|---|
| `app/pages` | 页面路由：登录、项目列表、项目详情、设置、术语表、公告、部件详情、翻译工作台、全站公告、平台管理。 |
| `app/layouts` | `default` 与 `dashboard` 布局。 |
| `app/middleware/auth.global.ts` | 全局路由守卫；加载会话上下文，未登录跳转 `/login`，已登录访问 `/login` 跳转 `/projects`。 |
| `app/composables/useApi.ts` | 统一请求封装；读取并缓存 CSRF 令牌，写请求自动附加 `X-CSRF-Token` 与 `Idempotency-Key`，统一解析 `{"data": ...}` 与错误。 |
| `app/composables/useAuthSession.ts` | 会话状态加载、刷新与登出。 |
| `app/composables/useTranslateWorkspace.ts` | 翻译工作台状态：项目与部件加载、条目列表分页与筛选、条目详情、相邻条目、计数、草稿持久化与查询参数同步。 |
| `app/composables/useTranslateUnitActions.ts` | 建议提交、投票、撤回建议、定稿、撤回定稿与冲突解决动作。 |
| `app/components/translate` | 工作台卡片组件：原文、参考语言、目标译文、建议列表、术语命中、定稿历史、冲突、公告、列表与筛选。 |
| `app/i18n` | 轻量国际化实现与 `zh-CN`、`en-US` 消息表。 |
| `app/types/api.ts` | 后端 API 响应类型定义。 |
| `app/utils` | API 错误类型与规则条件显示辅助函数。 |

## 3. 路由

| 路由 | 页面 |
|---|---|
| `/` | 重定向到 `/projects` 或 `/login`。 |
| `/login` | GitHub 登录入口。 |
| `/projects` | 项目列表与新建项目。 |
| `/projects/{id}` | 项目详情、部件与项目公告。 |
| `/projects/{id}/settings` | 项目设置、权限规则与人工授权。 |
| `/projects/{id}/glossary` | 项目术语表。 |
| `/projects/{id}/announcements` | 项目与部件公告。 |
| `/projects/{id}/components/{componentId}` | 部件详情、同步记录、冲突、资源组、凭据与部件公告。 |
| `/projects/{id}/components/{componentId}/translate` | 翻译工作台。 |
| `/announcements` | 全站公告。 |
| `/admin` | 平台管理：用户、权限规则、人工授权与 SSH 主机密钥。 |

所有客户端路由由 `caddy` 回退到 `200.html`；构建脚本会删除 `.output/public` 下除 `_nuxt` 外的顶层目录，避免依赖逐路由预渲染文件。

## 4. 请求与认证

- `useApi` 使用相对路径 `$fetch`，默认携带 Cookie（`credentials: "include"`）；首次写请求前调用 `GET /api/v1/session` 获取 `csrfToken`。
- 写请求必须同时满足后端的 `Origin`、`Content-Type` 与 `X-CSRF-Token` 校验；每个写请求生成新的 `Idempotency-Key`。
- 错误统一转换为 `ApiClientError`，界面通过 `errorMessage` 显示；认证失败由 `useAuthSession` 清空会话并跳转登录页。
- 登录页跳转 `/auth/github/start?return_to=%2Fprojects`；后端仅接受站内相对 `return_to`，并拒绝 `//`、反斜线、控制字符以及 `/auth/`、`/api/` 前缀。

## 5. 翻译工作台

- `useTranslateWorkspace` 以项目、部件、目标语言、状态筛选、搜索词与选中条目为状态核心；列表使用后端 `(key, id)` 游标分页，每页 50 条。
- 目标语言与状态来自项目配置与固定状态集合；搜索词截断到 200 字符；URL 查询参数与状态双向同步。
- 条目详情从 `/api/v1/units/{unit_id}` 加载；切换条目或语言时保留本地草稿，草稿以 `projectId:componentId:targetLocale:unitId` 为键写入 `localStorage`，提交成功后清除对应草稿。
- 相邻条目优先使用已加载列表；跨页、过滤后条目离开列表或通过链接打开条目时调用 `.../units/{unit_id}/neighbor`。
- 状态计数通过 `.../units/counts` 按需加载；筛选菜单显示非零状态计数。
- 建议、投票、定稿与冲突操作由 `useTranslateUnitActions` 封装，所有写操作依赖后端返回的最新条目详情刷新界面。

## 6. 国际化与界面

- 界面文案位于 `app/i18n/messages/zh-CN.ts` 与 `en-US.ts`；新增文案需同时补齐两种语言。
- 语言选择保存到 `localStorage`，并同步 `document.documentElement.lang` 与 `UApp` 的 locale。
- 页面只使用 Vue 文本插值与属性绑定，不使用 `v-html`；公告、术语、译文与错误消息按纯文本渲染。

## 7. 构建与 CSP

- `./deploy/build.sh` 执行 `pnpm generate`，校验 `index.html` 存在，必要时生成 `200.html`，复制静态文件到 `deploy/.build/frontend`。
- 构建脚本扫描 `.output/public/**/*.html` 中的内联脚本，计算 SHA-256 并替换 `deploy/Caddyfile` 中的 `PT_CSP_SCRIPT_HASHES_PLACEHOLDER`；最终 Caddyfile 随镜像发布。
- `caddy` 托管 `/opt/pt/site/frontend`：`/` 与所有客户端路由回退 `/200.html`，SPA 外壳使用 `Cache-Control: no-cache`，`/_nuxt/*` 使用一年 immutable 缓存。
- CSP 设置 `script-src 'self'` 加构建期内联脚本哈希，`style-src 'self' 'unsafe-inline'`，`object-src`、`base-uri`、`frame-ancestors` 为 `none`；完整响应头见 `deploy/Caddyfile` 与 [安全模型与威胁边界](../security.md)。
- 修改内联脚本、页面外壳或静态资源路径后必须重新执行 `./deploy/build.sh`；直接部署旧 Caddyfile 会导致脚本被 CSP 拦截。

## 8. 开发注意事项

- `pnpm dev` 启动 Nuxt 开发服务器，但 `nuxt.config.ts` 未配置 API 代理；本地联调需自行将 `/api/*` 与 `/auth/*` 反向代理到 `pt-web`，并保持同源。
- 前端不保存会话令牌或刷新令牌；会话只通过 `HttpOnly` Cookie 传递。
- 组件与组合式函数中不得记录凭据、Cookie 或请求体到控制台或持久化存储。
