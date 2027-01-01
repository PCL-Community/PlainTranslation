# 安全模型与威胁边界

本文档对应实现中的具体控制措施，目标是让设计取舍可审计，而不是罗列所有理论攻击。

## 1. 资产与信任边界

- **不可信输入**：Git 远程仓库内容（XML/路径/提交元数据）、GitHub 返回的 JSON、浏览器请求体、webhook 无关（当前无 webhook）。
- **高价值资产**：Git 写凭据、GitHub OAuth refresh token、会话令牌、用户 GitHub 属性与授权、译文/定稿状态、审计日志。
- **信任边界**：
  - `web` 持有 web 密钥与 OAuth 子密钥，数据库角色不能 `SELECT` Git 凭据密文。
  - `sync-worker` 唯一持有 Git 凭据解密能力，不解析 XML；只能经 Squid 出网。
  - `parser-worker` 无外网、无凭据，数据库角色仅访问 `parser_jobs`；解析结果经数据库队列回传。
  - `postgres` 不发布端口；`caddy` 使用官方镜像并只读挂载 `site` 卷，托管由 `frontend-init` 从项目 `web` 镜像复制出的静态 SPA，同时代理 `/api/*`、`/auth/*`；生产环境不运行 Node 运行时或 SSR 服务。

## 2. 登录与会话

- GitHub OAuth App 授权码流程：PKCE `S256` + 一次性 `state`（服务端存 HMAC，10 分钟 TTL）+ 浏览器绑定 Cookie + 精确 `redirect_uri`；`return_to` 仅允许站内相对路径，拒绝 `//`、反斜线、`/auth/`、`/api/`。
- 登录后新建随机会话，不在登录前会话上复用；会话 Cookie 为 `HttpOnly + Secure + SameSite=Lax + Path=/` 且生产使用 `__Host-` 前缀。`PT_COOKIE_SECURE=false` 只用于本地 HTTP 测试环境。
- 会话令牌 256 位随机，数据库只保存带独立服务端密钥的 HMAC；空闲/绝对过期，登出撤销并清除 Cookie。GitHub 刷新令牌 AEAD 加密，最后会话登出时删除。
- GitHub access token 只在登录/刷新时短暂使用，不写数据库。请求 scope 最小化为 `read:user user:email read:org offline_access`；不请求仓库权限，仓库写权限使用部件级独立凭据。
- GitHub OAuth/API 基地址默认必须 HTTPS；只有测试容器显式设置 `PT_GITHUB_ALLOW_INSECURE_HTTP=true` 时才允许 HTTP mock 端点。
- 规则权限每次请求实时计算，不物化“规则授权”表：规则修改立即生效；GitHub 属性过期（读 24h，所有写操作含建议/投票/评审/管理 15m，可配）时规则权限 fail-closed，人工授权不受影响。

## 3. CSRF、重放与 Web 防护

- 写请求必须同时满足：精确 `Origin` 等于公开站点源、`Content-Type: application/json`、`X-CSRF-Token`（由会话 ID 经服务端 CSRF 子密钥 HMAC 得到，不落库，常数时间比较）。未启用 CORS；不使用表单 mutation；OAuth 回调是唯一的 GET 类型会话变更且一次性 state 绑定。
- 防重放：OAuth state/授权码一次性；关键写 API（建项目/部件/资源组/建议/同步/凭据等）要求 `Idempotency-Key`，服务端以 `(user, route, key)` 唯一保存请求哈希与结果，同 key 不同请求返回冲突；投票为 upsert，定稿为带行锁与唯一约束的 CAS。重复提交不会重复生效。
- 限流：OAuth start/callback 按 HMAC 哈希后的客户端 IP（仅信任来自私有网络的 Caddy `X-Real-IP`）做窗口计数；建议创建、投票变更和评审动作按 HMAC 哈希后的用户 ID 做窗口计数，超限返回 429；不保存原始 IP。无效会话 Cookie 导致的登录失败查询按客户端 IP 做有界内存窗口限流（60 秒 120 次），避免伪造 Cookie 把每次请求都放大成数据库查询。
- 过期数据清理：`web` 进程每小时清理已过期/已撤销的会话、过期的 OAuth 登录尝试、旧限流窗口和过期幂等键，避免外部可触发表无限增长；幂等键到期后允许以同一 key 重新使用。
- 响应安全：严格 CSP `script-src 'self'` + 构建期计算的内联脚本 SHA-256 哈希（Nuxt SPA 的 importmap 与运行时配置脚本；无 `unsafe-inline` 脚本；Nuxt UI color-mode 与远程字体已关闭）；`object-src`/`base-uri`/`frame-ancestors` 为 none；`X-Content-Type-Options`、`Referrer-Policy`、`Permissions-Policy`、HSTS（由 Caddy 与后端同时兜底）。静态 SPA 外壳 `200.html` 统一回退并设置 `Cache-Control: no-cache`，认证数据与 CSRF 只通过 API 响应获取，不写入静态 HTML；`/_nuxt/*` 使用 immutable 长缓存。生产镜像不含 Node，前端只在宿主机构建期静态生成，消除了 Node 服务端的攻击面。
- XSS：译文、公告、术语均为纯文本，经 Vue 文本插值渲染，不使用 `v-html`；公告不支持 Markdown/HTML。

## 4. 秘密与密钥

| 数据 | 处理 |
|---|---|
| GitHub OAuth refresh token、Git HTTPS 令牌、SSH 私钥 | 独立 256 位密钥 + XChaCha20-Poly1305；AAD 绑定用途/记录 ID；密钥从 `.env` 通过环境变量注入容器，带 key_id 支持轮换 |
| 会话、state、浏览器绑定、CSRF | 高熵随机值；数据库/校验存 HMAC-SHA-256（CSRF 使用 HKDF 从会话密钥派生的独立子密钥，其他令牌使用会话密钥做 HMAC） |
| GitHub access token、OAuth verifier 明文解封结果 | 仅内存使用后清零；verifier 短时加密存储并在消费后过期 |

- **Argon2 的真实位置**：Argon2id 只适用于低熵、人工输入、只需核对的秘密（如未来加入恢复短码/访问码）。当前平台没有本地口令或短验证码；256 位随机会话/CSRF/state 用 Argon2 只会把每次请求变成 KDF DoS，因此明确不用。若后续引入人工短码，统一使用版本化参数 Argon2id（例如 m=64MiB,t=3,p=1）并对日志脱敏。
- 秘密不进入日志、URL、argv 或提交信息；`pt-git` 捕获的所有 stderr/stdout 经已知秘密替换、URL userinfo 脱敏与截断后才反馈。部署者用 `openssl rand -hex 24` 生成 PostgreSQL 角色密码、`openssl rand -hex 32` 生成应用密钥并写入 `deploy/.env`（权限 600、不入库）；Compose 通过环境变量注入容器，镜像内不保存密钥文件。环境变量对能访问宿主机或 Podman/Docker socket 的管理员可见，这属于部署主机信任边界；后端容器以 UID 65534 运行且根文件系统只读。
- Postgres 角色最小权限：`pt_web` 无 DDL、不能读取 Git 凭据密文列；`units` 仅授予列级 `UPDATE (updated_at)` 以满足 `SELECT ... FOR UPDATE` 行锁，不能改写 `source_text`/`source_hash`/`status`；`unit_reference_texts`/`repo_baselines` 对 `pt_web` 只读。`pt_sync` 只能按表访问同步所需的列/表，不能访问 `users`、GitHub 成员关系、角色授权与权限规则、公告与术语表，audit 仅可 INSERT；`pt_parser` 只能访问解析队列表。迁移以独立 owner 一次性执行。
- Git 凭据绑定完整远程仓库：保存 HTTPS/SSH 凭据时记录规范化后的 `scheme://[user@]host[:port]/path`（不含分支），同步 worker 读取凭据前校验完整远程地址必须一致；修改组件的 scheme、主机、端口、SSH 用户或仓库路径会在同一事务中删除已存凭据，避免旧凭据被发往其他仓库或主机。SSH 主机密钥仍需管理员核对固定（服务端会从公钥重算并校验 SHA256 指纹），并对非法 `known_hosts` 行 fail-closed。
- 登录 Cookie：`__Host-` 前缀仅在 `Secure + Path=/` 下使用；OAuth 绑定 Cookie 与重建后的会话 Cookie 均满足浏览器前缀约束；Bootstrap 平台管理员仅在从未有过 `platform_admin` 授权记录时授予一次，人工撤销后不会因重新登录复活。

## 5. Git 同步与 SSRF

- 远程 URL 只接受规范化 `https://`（443）或 `ssh://`（22/443，或部署放开）；拒绝 userinfo、query/fragment、本地路径、`ext::`、`-` 开头参数；分支名与仓库相对路径按白名单校验（拒绝 `..`、绝对路径、`.git`、反斜线、控制字符）。
- Git 命令一律参数数组直调，不经过 shell；子进程环境清空后重建，`GIT_CONFIG_NOSYSTEM=1`、独立 `HOME`、`GIT_TERMINAL_PROMPT=0`、禁 credential helper/hooks/fsmonitor、协议白名单 `https:ssh`。
- HTTPS 令牌通过一次性 Unix socket 与 `GIT_ASKPASS` 辅助进程传递，不写 URL/argv/环境变量；SSH 私钥只在临时目录 0600 存在，命令结束即删。
- SSH 主机密钥固定：GitHub.com 官方主机密钥随镜像提供；自建主机必须人工核对 SHA256 指纹后固定。StrictHostKeyChecking=yes，不使用 accept-new/TOFU。SSH KEX 默认只允许混合后量子算法。
- 仓库不检出工作树：临时 bare 仓库、浅层部分克隆（`blob:none`）、`ls-tree` 检查 type/mode/size，拒绝 symlink/submodule/超限文件；写回用临时 index + `read-tree/update-index/write-tree/commit-tree`。路径只作为 Git 对象参数出现，永不作为本机文件系统路径。
- 推送只做非强制 fast-forward 到精确 `refs/heads/<branch>`；分支前进时重新 fetch、重算、最多重试 3 次，仍冲突则阻塞。推送成功前先写 DB 候选 SHA，成功后带 `Translation-Sync-Id` trailer，崩溃重跑可对账。
- 出口隔离：`web`/`sync-worker` 只加入内部网络 `gitnet`，必须经 Squid CONNECT 访问公网 443/22；Squid 拒绝解析后的私网/回环/链路本地/元数据地址，且不终止 TLS。`caddy` 仅在 `edge`/`webnet`，静态 SPA 无外网依赖；`parser-worker`/`postgres` 只在 `dbnet`，没有外网路由。自建私有 Git 主机必须由部署者在出口层显式放行。

## 6. XAML 解析与写回

- 深度/节点/键长度/文本长度/文件 2MiB 上限；UTF-8（BOM 可）检查；拒绝 `DOCTYPE`、实体声明、未知实体、非 UTF-8、重复 `x:Key`、未知根节点。
- 仅处理可证明安全的字符串节点；解析结果包含不可编辑诊断，不猜测改写。写回为跨度替换并重新解析验证“只改了目标文本、key/结构/不可编辑集合与其余字节不变”；失败则整个文件不推送。
- 输出时对 XML 文本做转义、按文件原 EOL 还原、必要时生成 XAML 前导 `{}` 字面量转义；对未 `xml:space="preserve"` 的节点拒绝多行/首尾空白/双空格译文。解析器无网络、无凭据。

## 7. 后量子边界（截至 2026-12）

- 对称密码：XChaCha20-Poly1305 / HMAC-SHA-256 使用 256 位密钥，Grover 下约 128 位余量。应用内没有自造非对称原语。
- TLS：Caddy（Go 1.24+）与 rustls + aws-lc-rs 客户端优先 `X25519MLKEM768`。**GitHub `github.com` HTTPS 在 2026-12 实测不支持该混合组**，因此 GitHub OAuth/API 该段会回退到 X25519；这是外部服务限制。GitHub 官方 TLS 签名仍是传统证书体系。
- SSH：GitHub 已支持 `mlkem768x25519-sha256` 等混合 KEX，平台同步客户端强制只提供混合 KEX；但 GitHub 与公共 Web PKI 均不提供后量子 SSH/证书签名，SSH 主机和用户认证为 Ed25519/RSA/ECDSA，这是已接受的兼容例外，不能消除。
- 自建 Git 主机默认同样要求混合后量子 KEX；若其不支持，需升级服务端或由管理员显式接受降低安全等级（当前以独立主机白名单/部署配置实现，不允许项目管理者豁免）。
- 如果未来需要第三方可验证签名（审批凭证、审计记录跨组织验证等），应使用经审计的标准 ML-DSA/混合方案，不自行拼接信封。

## 8. 已知限制

- 不提供本地口令找回或 second factor；安全强度依赖 GitHub 账号与 OAuth 授权。
- 无 Webhook：同步通过定时与手动触发感知外部提交；最长延迟等于项目配置的同步间隔（默认 15 分钟）。
- 直接推送配置分支依赖仓库保护策略；若分支受保护，推送失败会被记录，不会绕过。
- 审计日志只追加且数据库权限受限，但数据库超级用户仍可修改；它不是对外可验证的透明日志。
- 规则只使用 GitHub 暴露且 OAuth App 可读的属性；组织限制 OAuth App 时对应规则不会匹配。
- 备份、磁盘加密与宿主机安全不在应用边界内，见运维手册。
