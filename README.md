# PlainTranslation

PlainTranslation 是一个面向 WPF 和 Avalonia `ResourceDictionary`（`.xaml` / `.axaml`）文件的自托管翻译平台。用户通过 GitHub 登录，按项目、部件和资源组组织翻译内容，可以提交建议、投票，由评审定稿或按投票结果自动定稿；定稿后的译文会由后台任务直接提交并推送到配置的 Git 分支。平台同时提供术语表、三级公告，以及基于 GitHub 账号属性的权限规则。

前端是纯静态页面，由 Caddy 托管，生产环境不运行 Node；后端使用 Rust 和 PostgreSQL。

## 部署

项目镜像发布在 GitHub Packages：

- `ghcr.io/pcl-community/plaintranslation-web`
- `ghcr.io/pcl-community/plaintranslation-sync-worker`
- `ghcr.io/pcl-community/plaintranslation-parser-worker`

PostgreSQL、Caddy 和出口代理直接使用上游镜像（`postgres:19-trixie`、`caddy:latest`、`ubuntu/squid:latest`）。

需要一台装有 Podman（或 Docker）及 Compose 的机器、一个域名，以及 GitHub OAuth App。OAuth App 的回调地址填 `https://你的域名/auth/github/callback`。

```bash
cd deploy
cp .env.example .env
# 编辑 .env：填写域名、GitHub OAuth App 信息、初始管理员 GitHub 数字 ID，
# 并按注释用 openssl rand -hex 24 / openssl rand -hex 32 生成数据库密码和应用密钥
podman compose pull
podman compose up -d
# 使用 Docker 时换成 docker compose pull && docker compose up -d
```

启动后用管理员 GitHub 账号登录，创建项目、绑定部件仓库并配置资源组映射即可开始使用。`PT_IMAGE_TAG` 默认是 `latest`，也可以设成发布过的 `vX.X.X` 固定版本。更详细的配置和运维说明见 `docs/` 目录。

## 许可证

本项目采用 GNU Affero General Public License v3.0（AGPL-3.0-only），完整条款见 [LICENSE](LICENSE)。
