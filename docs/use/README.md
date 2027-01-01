# 使用文档

本目录说明 PlainTranslation 的部署、配置入口与日常使用。运维细节见 [运维手册](../operations.md)，安全模型见 [安全模型与威胁边界](../security.md)，开发文档见 [开发文档](../dev/README.md)。

## 1. 镜像

项目镜像发布在 GitHub Packages：

- `ghcr.io/pcl-community/plaintranslation-web`
- `ghcr.io/pcl-community/plaintranslation-sync-worker`
- `ghcr.io/pcl-community/plaintranslation-parser-worker`

PostgreSQL、Caddy 与出口代理直接使用上游镜像：`postgres:19-trixie`、`caddy:latest`、`ubuntu/squid:latest`。

## 2. 部署准备

需要一台装有 Podman（或 Docker）及 Compose 的机器、一个可访问域名，以及 GitHub OAuth App。OAuth App 的回调地址填写 `https://你的域名/auth/github/callback`。

部署配置集中在 `deploy/.env`，由 `deploy/.env.example` 复制而来。服务按反向代理部署，`PT_PUBLIC_URL` 使用 HTTP 属于预期行为。

## 3. 启动

```bash
cd deploy
cp .env.example .env
chmod 600 .env
# 编辑 .env：填写域名、GitHub OAuth App 信息、初始管理员 GitHub 数字 ID，
# 并按注释用 openssl rand -hex 24 / openssl rand -hex 32 生成数据库密码和应用密钥
podman compose pull
podman compose up -d
# 使用 Docker 时换成 docker compose pull && docker compose up -d
```

`PT_IMAGE_TAG` 默认是 `latest`，也可设为已发布的 `vX.X.X` 固定版本。环境变量说明、密钥轮换与备份见 [运维手册第 2 节](../operations.md#2-env-与密钥) 与 [运维手册第 3 节](../operations.md#3-数据库与迁移)。

## 4. 首次使用

1. 用初始管理员 GitHub 账号登录。`PT_BOOTSTRAP_ADMIN_GITHUB_IDS` 中的账号会在首次登录时获得 `platform_admin` 角色；该授权被撤销后不会因重新登录复活。
2. 创建项目。设置可见性（`登录用户可见` 或 `受限项目`）、源语言、参考语言、目标语言、定稿方式（`人工评审定稿` 或 `按票数自动定稿`）、投票阈值与定时同步间隔。
3. 创建部件。填写安全的 `https://` 或 `ssh://` 远程地址与分支。私有仓库需保存凭据：HTTPS 令牌，或在平台生成 SSH 密钥并把公钥加入远端仓库。
4. 创建资源组。把源语言与各目标语言映射到仓库内的 `.xaml` 或 `.axaml` 文件路径；同一部件内的仓库路径不能重复。
5. 触发首次同步。同步拉取源字典、导入条目，并按映射读取目标文件与参考文件。

后续操作见 [翻译协作与权限](workbench.md)。若同步失败，先查看部件页的同步记录与错误码，排查方式见 [运维手册第 4 节](../operations.md#4-同步与故障处理)。
