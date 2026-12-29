# Agent2WebProviders

[English](README.md) · **简体中文** · [开发网页提供商插件](./docs/writing-web-provider-plugin.md)

> [!NOTE]
> 本仓库已关闭 Issues，所有 Bug 反馈、插件异常与方案讨论请统一前往主程序仓库提交：[aimod-cc/Agent2API Issues](https://github.com/aimod-cc/Agent2API/issues)。欢迎按规范提交 PR，动手前请先阅读 [提 PR 指南](./.agents/skills/pr-guide/SKILL.md)（目标分支选 `beta`）。

**网页提供商**是 [Agent2API](https://github.com/aimod-cc/Agent2API) 的官方网页提供商插件。
它将智谱清言、DeepSeek 网页、Tabbit 与 OrcaTerm 账号接入网关的统一模型接口。
网关以独立进程运行插件，统一管理账号、路由与请求报表。

具体能力取决于账号与适配实现。本插件使用网页账号凭证，不使用提供商的收费 API Key。
网关安装与部署说明见 [Agent2API 安装文档](https://github.com/aimod-cc/Agent2API/blob/main/docs/install.md)。

## 支持的提供商

下表描述当前实现，不代表所有能力都已通过真实账号验证。

| 提供商 | LLM 请求 | Token 自动续期 | 模型列表 | 余额查询 | 签到 | 领取类 |
| --- | :--: | :--: | :--: | :--: | :--: | :--: |
| 智谱清言 | 文本；网关模拟工具调用（待实测） | ✓ | 在线目录 + 静态兜底 | 仅登录账号 | 仅登录账号 | 仅登录账号 |
| DeepSeek 网页 | 文本与图片输入；网关模拟工具调用（待实测） | 未声明 | 在线配置 + 静态兜底 | 未声明 | 未声明 | 未声明 |
| Tabbit 国内版 | 文本；网关模拟工具调用（待实测） | ✗（7 天 JWT，过期重新导入） | 在线目录 + 静态兜底 | 百分比 | ✓ | — |
| Tabbit 国际版 | 文本；网关模拟工具调用（待实测） | ✗（7 天 JWT，过期重新导入） | 在线目录 + 静态兜底 | 百分比 | ✓ | — |
| OrcaTerm | 文本、图片输入与思考；网关模拟工具调用（均待 WASM 实测） | 已实现，待实测 | 在线配置 + 静态兜底 | 已实现，待实测（AI 助手次数额度） | 不支持 / 未声明 | 不支持 / 未声明 |

「未声明」表示该能力尚未确认或接入，不等于上游没有此能力。

### 智谱清言

- 支持访客模式、粘贴令牌与 Windows 本机登录态导入。
- 支持在线拉取模型目录，另有内置静态清单兜底。
- 登录账号有刷新令牌时，可自动续期凭证。
- 访客可对话并换发凭证，但没有积分、签到与奖励体系。
- 积分查询、每日签到、会员活动与任务领取仅对登录账号有效。
- 已有账号沿用提供商标识 `chatglm`。
- 文本工具契约由新版主程序统一模拟，包含历史与结果回传；不是网页原生能力，尚未实测。

### DeepSeek 网页

- 使用本人 `chat.deepseek.com` 的 `userToken.value`，必要时附上 Cookie。
- 仅展示一个模型 `deepseek-web-flash`（展示名：DeepSeek 网页），从官方账号配置选择当前默认模式；已关闭的专家模式与识图模式不再列为独立模型。
- 支持流式正文、思考内容与真实图片上传，文件解析成功后通过 `ref_file_ids` 传入对话。
- 图片支持 PNG、JPEG、GIF、WebP，可使用 base64 data URL 或公网 HTTP(S) URL；拒绝本机、内网地址及重定向，下载图片时不发送账号凭证。
- 网页接口没有原生工具调用能力；插件逐模型声明文本工具契约，由新版主程序统一模拟并校验工具与历史。关闭模拟或使用旧主程序时仍拒绝工具请求；模拟能力尚未用真实账号验收。
- 不接受收费 API Key；遇到人机验证须在官方网页手动登录。
- 已使用真实账号验证文本、流式回复、模型配置和图片形状、颜色、文字识别；续期、余额、签到与领取仍未声明支持。

### Tabbit

- 两家提供商：`tabbit` 对应 `web.tabbit.com`（国内站），`tabbit-intl` 对应 `web.tabbit.ai`（国际站）。两站令牌与签名 key 不通用。
- 国内站支持手机号验证码登录（推荐），也可以导入已有网页登录态（Cookie 里的 `token` 与 `user_id`，或 DevTools 的 Copy as cURL 整段）。国际站没有可复刻的网页授权回调，手机号登录仍处在上游灰度里，只能导入已有登录态。
- 上游使用 v3 房间协议：建会话 → join 订阅 SSE → runs 投递消息；回复由事件流翻译。
- 仅支持纯文本。上游没有原生工具调用契约，由新版主程序统一模拟；工具说明与完整历史最多 16000 字符，超限明确报错、不裁剪工具结果。图片输入尚未接入，工具模拟尚未实测。
- 没有续期接口：JWT 约 7 天有效，过期后重新导入。
- 额度是百分比制（已用 %、会员等级、重置时间）。每日签到走真实的 `daily_sign_in` 接口。
- `unlockPro` 默认开启：在 `unique-uuid` 里发送「已设为默认浏览器」标记以解锁 Premium 模型；关闭后 Premium 模型可能返回 492。

### OrcaTerm

- 独立 WASM 包 `agent2api-wasm-orcaterm` 已从 `Agent2Providers` 迁入本仓库（分类声明为 `web`，保留既有提供商标识 `orcaterm`）；目前为 `verified: false`（尚未完成 WASM 真实账号实测）。
- 支持微信 OAuth 扫码登录（桌面内嵌窗口拦截自定义回调）、手动粘贴 `ot_session` / Bearer / `data.bin`，以及经明确授权读取本机桌面端 `data.bin`；有真续期接口，到期前后自动换发并比较写回。
- 从公共 Rainbow 配置拉取按账号分桶的模型清单（附静态兜底），按模型声明图片输入与思考档位；单条消息最多 5 张图、单次请求最多 15 张。
- 上游没有对外开放客户端工具调用；插件逐模型声明网关工具调用模拟契约，关闭模拟时拒绝客户端工具与工具结果历史。开启工具模拟后多轮历史与图片附件会合并入单条用户消息，仍受单条 5 张图及提示词 19 万字符预算约束。
- 额度查询读取 `hunyuan_ai` 次卡/配额余量与套餐名称；未声明签到与领取类能力。

令牌、Cookie 与账号导出均属于敏感凭证，请勿公开或分享。

## 开发与构建

需要 Rust 1.88 或更高版本，打包脚本另需 Node.js。

构建并打包当前平台：

```bash
cargo build --release
node scripts/pack.mjs --skip-build
```

产物为 `dist/agent2api-web-providers-<version>-<target>.zip`。
包内包含 `pack.json`、可执行文件、图标与提供商能力说明。

构建其他平台时，先准备对应工具链：

```bash
cargo build --release --target aarch64-unknown-linux-gnu
node scripts/pack.mjs --skip-build --target aarch64-unknown-linux-gnu
```

每个平台都需要独立的原生可执行文件，清单声明了以下目标：

| 目标三元组 | 平台 |
| --- | --- |
| `x86_64-pc-windows-msvc` | Windows x64 |
| `x86_64-apple-darwin` | macOS Intel |
| `aarch64-apple-darwin` | macOS Apple Silicon |
| `x86_64-unknown-linux-gnu` | Linux / Docker amd64 |
| `aarch64-unknown-linux-gnu` | Linux / Docker arm64 |

## 仓库结构

- [`crates/providers/`](crates/providers/)：提供商实现与插件可执行程序。
- [`pack.json`](pack.json)：插件标识、版本、提供商清单与平台入口。
- [`ui/provider-docs.json`](ui/provider-docs.json)：六种语言的能力说明。
- [`assets/`](assets/)：提供商图标。
- [`scripts/pack.mjs`](scripts/pack.mjs)：原生插件包打包脚本。

共享的 `agent2api-provider-protocol` 与 `agent2api-provider-sdk` 来自 [Agent2Providers](https://github.com/ProvidersPlugin/Agent2Providers)。
具体 Git tag 引用见 [`crates/providers/Cargo.toml`](crates/providers/Cargo.toml)。

## 许可

[GNU Affero General Public License v3.0（AGPL-3.0）](LICENSE)。
