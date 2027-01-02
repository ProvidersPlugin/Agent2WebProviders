# 开发网页提供商插件（Web WASM）

[English](./writing-web-provider-plugin.en.md) · **简体中文**

本指南介绍如何为 **Agent2API** 开发**网页提供商（Web Provider）**独立 WASM 插件。

网页提供商与 Agent 提供商共用同一套 `wasm32-unknown-unknown` 沙箱运行时与 `agent2api-wasm-sdk`，但在**分类声明、登录凭证形态、工具调用模拟和图片输入安全边界**上有专属约定。完整的通用 WASM 协议请参阅 [Agent2API 提供商插件开发指南](https://github.com/aimod-cc/Agent2API/blob/main/docs/provider-plugins.md)。

---

## 1. 网页提供商与 Agent 提供商的区别

| 维度 | Agent 提供商（`Agent2Providers`） | 网页提供商（`Agent2WebProviders`） |
| --- | --- | --- |
| `pack.json` 分类 | 省略或默认 `agent` | 必须声明 `"provider_category": "web"` |
| 凭证来源 | 官方 CLI / IDE OAuth 或设备授权 | 网页端 Cookie / Session / 网页 Token（**不接受收费 API Key**） |
| 工具调用 | 多数上游具备原生工具调用接口 | 网页接口通常无原生工具调用，须逐模型声明**网关文本工具模拟契约** |
| 图片输入 | 视上游能力而定 | 通过宿主资源通道读取/拉取图片，严禁透传网页 Cookie 到外部图片源 |

---

## 2. 目录结构与清单

在本仓库中，所有独立 WASM 网页提供商位于 `wasm/<provider>/`（例如 [`wasm/deepseek-web`](../wasm/deepseek-web) 与 [`wasm/orcaterm`](../wasm/orcaterm)）：

```text
wasm/<provider>/
├─ Cargo.toml
├─ pack.json
├─ wasm.json
├─ assets/
│  └─ <provider>.svg
└─ src/
   └─ lib.rs
```

### `pack.json` 示例

```json
{
  "id": "agent2api-wasm-myweb",
  "name": "MyWeb AI",
  "description": "提供网页版流式对话与图片上传，支持登录态导入与在线模型目录。",
  "version": "0.1.0",
  "protocol": 1,
  "license": "AGPL-3.0-only",
  "provider_category": "web",
  "providers": [
    {
      "id": "myweb",
      "label": "MyWeb AI",
      "order": 10,
      "default_enabled": true
    }
  ],
  "entry": {
    "wasm32-unknown-unknown": "myweb.wasm"
  },
  "icons": "assets",
  "homepage": "https://github.com/ProvidersPlugin/Agent2WebProviders"
}
```

### `wasm.json` 示例

```json
{
  "abi": 1,
  "verified": false,
  "requires": [
    "http.v1",
    "http.timeout.v1",
    "accounts.cas.v1",
    "accounts.identity.v1",
    "clock.v1",
    "random.v1",
    "locks.v1",
    "state.v1",
    "catalog.v1",
    "catalog.accounts.v1",
    "chat.stream.v1",
    "login.forms.v1",
    "errors.v1",
    "resources.v1",
    "resources.fetch-public.v1",
    "resources.inbound-images.v1"
  ],
  "origins": [
    "https://chat.example.com"
  ],
  "memory_mib": 128,
  "concurrency": 4
}
```

> **注意**：`origins` 仅允许列出目标网站的精确 HTTPS 源或受控单级子域通配来源（`https://*.<注册域名>`）；需要公网抓图时通过 `resources.fetch-public.v1` 由宿主安全代拉，绝不要向 `origins` 添加无关域名。

> **体积与资源上限**：网页提供商与主程序之间的单条消息上限为 **128 MiB**，单次调用的资源池为 **128 MiB**；自 `3.7.4` 之后起，`protocol.request` 请求协议转换同步对齐当前插件的单条消息上限（超限返回 HTTP 413，流式 `protocol.push` 单片输出仍保留 4 MiB）；`memory_mib` 范围为 8–256（主程序运行期兜底：普通调用保底 128、对话调用保底 256，并按入站消息体积放大，封顶 1 GiB）。用旧版 SDK 构建、未上报上限的插件仍按 16 MiB 运行。入站大图请交给 `resources.inbound-images.v1` 资源化入场，其余 JSON 仍计入单条消息上限。

---

## 3. 网页提供商专项规范

### 登录与凭证处理

- **明确告知凭证范围**：通过 `login.forms.v1` 声明表单字段（如 Cookie、Token 或 DevTools 导出的会话信息），敏感字段由宿主负责本地加密保存。
- **遇到人机验证不绕过**：若上游要求验证码或滑块，可使用宿主开放的受控人机验证能力（10 款引擎：`login.captcha.{aliyun,geetest,alicom4,tcaptcha,geetest4,yidun,dingxiang,turnstile,recaptcha,hcaptcha}.v1`、`verification.claim.v1`、`verification.account.v1`）或通用二维码登录（`login.interaction.v1` `qr`）引导用户在桌面端、网页端或手机端亲自完成，禁止在插件内尝试绕过反爬机制。
- **不混用收费 API Key**：若上游网页接口与开放平台收费 API Key 不同，应在验证阶段拒绝误填的收费 Key 并给出清晰提示。
- **续期诚实声明**：网页 JWT/Cookie 若无真实续期接口，将 `supports_refresh` 设为 `false`，过期后提示用户重新登录或导入，不得伪造续期成功。

### 网关文本工具调用模拟

大多数网页对话接口不原生支持 OpenAI / Anthropic 的 `tools` 字段。规范做法如下：

1. 在模型目录中**逐模型声明**是否支持网关文本工具模拟以及提示词字符预算（如 `16000` 或 `190000`）。
2. 当网关开启工具模拟时，主程序统一完成工具定义注入、历史回传与结果解析；插件只需正常处理文本对话。
3. 当网关关闭工具模拟或运行在旧版主程序上时，如果请求仍携带 `tools` 或工具历史，**必须显式返回不支持错误**，不得静默丢弃工具定义或截断工具结果。

### 图片输入与资源通道

- 仅接受宿主支持的常见图片格式（PNG / JPEG / GIF / WebP），并遵守上游的单条消息与单次请求张数上限。
- 若需上传客户端传入的图片，通过 `resources.inbound-images.v1` 获取资源句柄，再交由宿主读取上传，避免把大体积 Base64 直接拷贝进 WASM 线性内存导致 OOM。
- 通过 `resources.fetch-public.v1` 拉取公网图片 URL 时，宿主会自动拒绝本机/内网地址和重定向，且**绝不携带用户的网页 Cookie 或 Token**。

---

## 4. 本地编译与打包

在本仓库内（需要相邻目录存在 `Agent2Providers` 以复用共享构建工具与 SDK）：

```bash
rustup target add wasm32-unknown-unknown
node wasm/build.mjs deepseek-web
```

产物输出在 `wasm/dist/<id>-<version>-wasm32-unknown-unknown.zip` 和 `.sha256`。

如果你在**独立的第三方仓库**开发网页提供商插件：
1. 在 `Cargo.toml` 中通过 Git 引用 `agent2api-wasm-sdk`（仓库：`https://github.com/ProvidersPlugin/Agent2Providers.git`）；
2. 将 `pack.json`（含 `"provider_category": "web"`）与 `wasm.json` 放在仓库根目录；
3. 按 `cargo build --release --target wasm32-unknown-unknown` 编译后打包为 `<id>-<version>-wasm32-unknown-unknown.zip`；
4. 通过 Agent2API 的 **插件 → 更多操作 → 从文件安装** 进行本地验证。

---

## 5. 发布与第三方收录

- **提交到官方仓库**：在 `Agent2WebProviders` 中新建 `wasm/<provider>/` 并提交 PR，真实账号验收前请保持 `"verified": false` 并在说明中注明已测/未测范围。
- **作为第三方插件发布**：发布 GitHub 正式 Release（上传 `*-wasm32-unknown-unknown.zip`）并给仓库打上 **`agent2api-plugin`** Topic 即可进入社区自动收录；也可直接分享仓库地址供用户直装，或通过 `schemaVersion: 2`（向下兼容 `schemaVersion: 1`）自定义插件源分发。详见 [Agent2API 插件开发总览](https://github.com/aimod-cc/Agent2API/blob/main/docs/plugin-development.md)。

---

## 6. 协议变更记录

### 2027-01（3.8.1）：提供商设置表单扩展（`placeholder` / 多行长文本）与脚本提供商声明式配置表单

- **变更内容**：公共 `provider_settings::Schema`（同时作用于 WASM 提供商 `settings_schema` 与脚本提供商 `optionsSchema`）的 `Field` 新增可选属性 `placeholder`（纯文本或本地化多语对象，限 `string` / `number`）、`multiline`（布尔，限 `string`）与 `rows`（整数 `2..=20`，仅 `multiline: true` 时可用）；开启 `multiline: true` 的 `string` 字段文本上限由 `8,192 字符 / 16 KiB` 放宽至 **`65,536 字符 / 128 KiB`**（单行普通文本仍保持 `8,192 字符 / 16 KiB`）。同步为脚本提供商（OpenCode / NPM 脚本插件）新增声明式配置表单协议（支持静态 `package.json` `magpie.settingsSchema` / `magpie.settings_schema` 优先、模块钩子 `settingsSchema` / `settings_schema` / `auth.settingsSchema` / `auth.settings_schema` 或 v2 定义 `settingsSchema` / `settings_schema`；`version: 1`、≤ 128 KiB、最多 64 字段、仅 `string`/`number`/`boolean`/`select`，禁止 `upstream_version`、`storage_provider`、`runtime_overrides` 与凭证类敏感键名；不合法 schema 不阻断加载，返回 `optionsSchemaError` 自动降级高级 JSON；管理接口支持 `optionsPatch` 增量修改与 `optionValues` / `optionEffective` / `optionInvalid` 回显）。
- **生效版本**：主程序 `3.8.1` 及内置「Agent2API 插件制作」Skill（`1.0.19`）。
- **兼容性与迁移**：既有网页提供商插件 **100% 向后兼容**。新网页提供商插件若在 `settings_schema` 中使用了 `placeholder` / `multiline` / `rows` 或超过 `8,192 字符 / 16 KiB` 的多行文本，旧版主程序（`< 3.8.1`）会拒绝未知字段，须在 `pack.json` 标注 `"min_app_version": "3.8.1"`；新脚本插件声明 `settingsSchema` 在旧版主程序上会被自动忽略并回退到高级 JSON，不报错。

### 2027-01（3.8.0）：创作者白名单赞助入口（`funding`）、登录表单说明与一键清空、短信登录支持静态附加字段

- **变更内容**：`pack.json` 新增可选 `funding` 字段（仅放行 GitHub Sponsors、爱发电、Ko-fi、Buy Me a Coffee、Open Collective、Patreon、Liberapay、Polar，最多 3 条；社区巡检未声明时自动读取 `.github/FUNDING.yml`），仅在客户端插件详情页展示并受管理后台隐藏开关约束。登录表单字段新增可选 `description`（别名 `hint`）下方说明文字，非敏感选填框自动支持一键「清空」与「恢复默认」；短信登录放行最多 8 项非敏感静态 `prompts`（经 `params.inputs` 透传）。严禁后台静默强绑邀请码，如需提供作者邀请码须作为登录表单可见选填项（可预填并明示来源、支持清空）透明展示。
- **生效版本**：主程序 `3.8.0` 及内置「Agent2API 插件制作」Skill（`1.0.18`）。
- **兼容性与迁移**：既有网页插件 **100% 向后兼容**；旧主程序忽略 `pack.json.funding` 与 `description`，在短信登录中使用 `prompts` 时须在 `pack.json` 标注 `"min_app_version": "3.8.0"` 并先升级主程序。

### 2026-12（3.7.8 之后）：`verification.claim.v1` 签到/领取人机验证扩展至全部 10 款跨端内置引擎

- **变更内容**：主程序将 `verification.claim.v1`（宿主租约校验与三端交互弹窗）从仅支持阿里云 V2/V3 扩展至全部 **10 款跨端内置人机验证引擎**：`aliyun`、`tcaptcha`、`geetest4`、`alicom4`、`geetest`、`yidun`、`dingxiang`、`turnstile`、`recaptcha`、`hcaptcha`（无需新增 `requires`）。`request.config` 的 `skipModelRequest` 改为可选布尔值，各引擎字段对齐 `login.captcha.*.v1`；`claim.verification.complete` 的 `param` 在阿里云保持原字符串，其余 9 款引擎为紧凑 JSON 字符串；三端界面复用 `/api/plugin-captcha/frame/{engine}` 与沙箱弹窗（与定时任务验证共享互斥锁），并在非阿里云回执被接收后自动延展短唤醒窗口以支持动态重发挑战。
- **生效版本**：主程序 `3.7.8` 之后的发布版本及内置 Skill（`1.0.17`）。
- **兼容性与迁移**：既有网页提供商插件 **100% 向后兼容**；在 `verification.claim.v1` 中使用非阿里云引擎的插件需在 `pack.json` 标注 `min_app_version` 并先将主程序升级至 `3.7.8` 之后版本。

### 2026-12（3.7.7 之后）：新增 7 款高频跨端人机验证引擎与受控宿主承载页

- **变更内容**：主程序新增 `login.captcha.tcaptcha.v1`（腾讯验证码 2.0 国内/国际版）、`login.captcha.geetest4.v1`（极验四代）、`login.captcha.yidun.v1`（网易易盾）、`login.captcha.dingxiang.v1`（顶象）、`login.captcha.turnstile.v1`（Cloudflare Turnstile）、`login.captcha.recaptcha.v1`（Google reCAPTCHA v2）与 `login.captcha.hcaptcha.v1`（hCaptcha）共 7 项通用登录/短信人机验证能力（连同既有阿里云、极验三代、阿里号码认证共 10 款），放宽全部非阿里云 `login.captcha.*.v1` 为搭配 `login.interaction.v1` 或 `login.sms.v1` 任一即可，并为 6 款校验来源域名的引擎提供受控宿主静态承载页（`/api/plugin-captcha/frame/{engine}`，禁用 `connect-src 'self'`，`MessageChannel` 独占握手）；强绑官网域名的站点可继续以桌面端 `login.webview-capture.v1` 兜底。
- **生效版本**：主程序 `3.7.7` 之后的发布版本、更新后的 `agent2api-wasm-sdk` 及内置 Skill（`1.0.16`）。
- **兼容性与迁移**：既有网页提供商插件 **100% 向后兼容**；声明上述新能力的插件需先将主程序升级至 `3.7.7` 之后版本（建议同步标注 `min_app_version`）。

### 2026-12（3.7.5 之后）：提供商插件支持可选账号型批量网页抓取（`web-search.capabilities` / `web-fetch.fetch`）

- **变更内容**：主程序扩展 `admin.action` `"web-search.capabilities"`（`version: 1`），新增可选 `"fetch": true` 与 `"max_fetch_urls"`（`1..=10`，默认 `10`），与 `"search": true` 解耦（网页提供商可仅支持搜索、仅支持抓取或同时支持两者，无需新增 `requires`），并新增 `admin.action` `"web-fetch.fetch"`（入参 `{ "urls", "timeout_seconds" }`，返回 `{ "pages", "errors"? }`）。宿主按 `max_fetch_urls` 对同一绑定账号分批串行抓取、在 Skill / REST（`/api/web-search/fetch`）/ MCP 三通道统一执行网关 Key 权限校验，并支持后台抓取连通测试。
- **生效版本**：主程序 `3.7.5` 之后的发布版本及内置 Skill（`1.0.14`）。
- **兼容性与迁移**：既有网页提供商插件 **100% 向后兼容**（`protocol: 1`、`abi: 1` 与 `requires` 不变）；声明 `fetch: true` 的新版网页插件在 `<= 3.7.5` 旧主程序上不会被识别为抓取来源，需先升级主程序。

### 2026-12（3.7.7 / 后续版本）：`pack.json` 支持可选 `min_app_version` / `minAppVersion` 与分发目录版本级兼容元数据

- **变更内容**：`pack.json` 新增可选字段 `min_app_version` / `minAppVersion`（合法 semver 字符串），管理后台、官网 `/api/plugins/catalog` 及社区目录（`community-plugins.json`）同步在版本级输出 `abi`、`requires`、`minAppVersion`（与特征推导值取 semver 最大值），供客户端在下载前做兼容拦截与跳过自动更新；构建仓库脚本同步校验该字段格式。**严禁在 `wasm.json` 中新增未支持的顶层字段**（否则旧主程序会因严格校验报「Wasm 权限清单格式无效」）。
- **生效版本**：主程序 `3.7.7` 及后续版本生效客户端预检拦截与跳过自动更新（管理后台目录即刻兼容）。
- **兼容性与迁移**：对既有网页提供商插件 **100% 向后兼容**（所有新增字段均为可选，旧插件无需修改，旧客户端忽略目录新字段）。

### 2026-12（3.7.5 之后）：新增四项通用去耦合宿主能力（`crypto.pow.v1`、`login.webview-capture.v1`、`desktop.credentials.declarative.v1` 及放宽 `custom_loopback_profiles`）

- **变更内容**：主程序新增通用受控 PoW 计算服务 `crypto.pow.v1`（`crypto.pow.solve`，支持 `cap_sha256`、`sha256_prefix`、`keccak256_match`/`deepseek_hash_v1`，旧 `crypto.deepseek-pow.v1` 与 `crypto.monkeycode-cap.v1` 底层复用）；放宽 `managed_login.custom_loopback_profiles`（仅精确拦截 6 个内置旧版 profile ID 冲突，端口上限 16、授权来源上限 48）；新增声明式桌面端内置浏览器抓登录 `login.webview-capture.v1`（`wasm.json` `webview_capture`，无自定义脚本，强制同站 Cookie 与精确 `target_origins`/`local_storage_keys` 白名单及全部必填完成条件、`stable_ms` ≤ 10 秒）；新增声明式本机只读凭据源 `desktop.credentials.declarative.v1`（`wasm.json` `desktop_credentials`，支持 `json_file`、只读 `sqlite` 与 `keyring` 及 `remote_snapshot: true`）。
- **生效版本**：主程序 `3.7.5` 之后的发布版本及内置 Skill（`1.0.13`）。
- **兼容性与迁移**：既有网页提供商插件 **100% 向后兼容**（`protocol: 1`、`abi: 1` 与旧能力全部保留）；使用新能力或放宽后回环上限的新版网页插件需先将主程序升级至 `3.7.5` 之后版本。

### 2026-12（3.7.5 之后）：`provider.info` 新增统一账户错误语义声明（`error_semantics`）、动态登录声明与运行时图标自动加载

- **变更内容**：主程序在凭证维护、余额查询、账号预热与对话转发中改为按统一标准语义判定，网页提供商插件可在 `provider.info` 中新增可选顶层数组 `error_semantics`（`[{ "semantic": "<标准语义>", "codes": ["..."] }]`，最多 32 条、每条最多 64 个码），支持 `relogin_required`、`refresh_unconfirmed`、`verification_required`、`service_restricted`、`account_ineligible`、`quota_exhausted`、`no_usage_retry` 共 7 个标准语义（`agent2api-wasm-sdk::error_rules` 提供 `SEMANTIC_*` 常量与 `semantic` / `attach_semantics` 辅助函数）。同步在桌面端 `login.start` 响应中开放可选 `callbackUrls` / `callbacks` 与 `login_ui` 行为开关（`allowHttpsPopups`、`directLoopbackCallback`、`socialRestore`），并让 `/plugins/runtime/providers/<id>.(png|svg|webp|jpg)` 优先动态读取已安装插件包自带图标。
- **生效版本**：主程序 `3.7.5` 之后的发布版本及更新后的 `agent2api-wasm-sdk`。
- **兼容性与迁移**：既有网页提供商插件 **100% 向后兼容**（`protocol: 1`、`abi: 1` 不变，新字段均为可选）；通过 `provider.info` 声明 `error_semantics` 对 `<= 3.7.5` 旧主程序完全兼容（自动忽略），跨版本分发请勿在运行期错误对象中直接序列化 `account_semantic`。

### 2026-12（3.7.4 之后）：`protocol.request` 协议转换上限对齐插件消息通道（128 MiB / 旧插件 16 MiB）并改为 413 明确报错

- **变更内容**：主程序将 `protocol.convert.v1` 中 `protocol.request` 的请求与结果大小上限由 4 MiB 放宽为对齐当前插件的单条消息上限（新版 SDK 插件 **128 MiB**、旧版 SDK 插件 **16 MiB**，预留 11 字节回包信封；握手契约新增 `limits.protocolRequestBytes`），流式响应分片输出（`protocol.push`）仍保持 4 MiB 护栏。超限时改用 `plugin_request_too_large`（HTTP **413**、不可重试 `BadRequest`）并给出清晰提示，不再返回 503 诱发客户端反复重试；同时完善 `plugin_resource_limit` 的宿主文案透传与兜底日志保留。
- **生效版本**：主程序 `3.7.4` 之后的发布版本及内置 Skill（`1.0.12`）。
- **兼容性与迁移**：既有网页提供商插件 **100% 向后兼容**，无需修改或重新打包；升级主程序后自动受益。

### 2026-12（3.6.11 之后）：`wasm.json` 新增静态关键词替换规则声明（`sanitize_rules`）

- **变更内容**：`wasm.json` 新增可选字段 `sanitize_rules`（无需新增 `requires` 能力），允许网页提供商插件静态声明专属出站关键词替换规则（单插件最多 32 条，`pattern` / `replacement` 各最多 1024 字符，支持 `literal` / `regex`、正则删除重复清理与 `roles` 角色限定）。插件规则仅对该插件自身生效，受全局「关键词替换」开关控制；用户可在「设置 → 安全 → 关键词替换 → 插件自带规则」查看、启停、编辑、删除或恢复默认，用户删改不会被插件升级覆盖，卸载时自动清理。
- **生效版本**：主程序 `3.6.11` 之后的发布版本及内置 Skill（`1.0.10`）。
- **兼容性与迁移**：既有网页提供商插件 **100% 向后兼容**；声明了 `sanitize_rules` 的网页插件需先将主程序升级至 `3.6.11` 之后版本。

### 2026-12（3.6.8 之后）：放宽通用网页授权登录回调（多阶段回调、自定义参数/无 `state`、`POST` 表单回调、双通道轮询完成与路径绑定网关回调）

- **变更内容**：主程序扩展 `wasm.json` 的 `managed_login.custom_loopback_profiles`（最多 8 组），支持 `callback_method: "get" | "post_form"`（仅限声明的 `authorization_origins` 的 CORS 锁定 POST 表单与预检）、无 `state` 模式（`require_state: false`，强制 `ports: [0]` 随机端口）、自定义 `state_param`/`code_param`/`redirect_param`/`redirect_in_query`、多阶段链式回调（单次登录最多切换 6 步）以及双通道 `allow_poll_completion: true`；`login.callback.v1` 新增路径绑定 `GET /api/session/login/wasm-callback/{flow}` 并向 `login.start` 注入 `callback_url_with_flow` 与 `callback_origin`；`agent2api-wasm-sdk` 同步新增 `publish_browser_with_options`、`CallbackInput` 与 `take_callback_input`。
- **生效版本**：主程序 `3.6.8` 之后的发布版本及同步更新后的 `agent2api-wasm-sdk`。
- **兼容性与迁移**：既有网页提供商插件 **100% 向后兼容**；使用新清单字段或路径绑定回调的网页插件需先将主程序升级至 `3.6.8` 之后版本。

### 2026-12（3.6.6 之后）：入站图片资源通道、通用二维码与人机验证能力向所有网页提供商开放

- **变更内容**：解除 `resources.inbound-images.v1` 仅限 `deepseek-web` 的限制，所有声明 `resources.v1` + `resources.inbound-images.v1` 的网页提供商均可直接通过宿主资源句柄接收客户端上传的图片；同步向第三方网页插件开放通用二维码登录（离线 `text` / 内联 `imageDataUrl` / 白名单 HTTPS `url`）、登录与短信阿里云（V2/V3）及自定义 `captchaId` Alicom4 人机验证（`login.captcha.aliyun.v1`、`login.captcha.alicom4.v1`、`login.sms.alicom4.v1`）、账号/模型请求人机验证令牌池（`verification.account.v1`）与受控自定义本机 OAuth 回调端口（`managed_login.custom_loopback_profiles`），并在文档中补齐此前已开放的签到验证（`verification.claim.v1`）等能力。
- **生效版本**：主程序 `3.6.6` 之后的发布版本及更新后的 `agent2api-wasm-sdk`。
- **兼容性与迁移**：既有网页提供商插件 **100% 向后兼容**，无需修改；第三方网页插件若声明了本次新开放的能力，在旧版主程序（`<= 3.6.6`）上会被清单校验拦截，安装前需先升级主程序。

### 2026-12（3.6.6 之后）：`wasm.json` `origins` 新增受控单级子域通配白名单

- **变更内容**：主程序 `wasm.json` 的 `origins` 除精确 HTTPS 来源外，支持受严格约束的单级子域通配来源 `https://*.<注册域名>`（仅默认 443 端口、仅匹配单级子域、拒绝保留/内网后缀、公共二级后缀与多租户云/托管平台后缀；禁止自动重定向；纯直连时阻断本机与私网 IP）。
- **生效版本**：主程序 `3.6.6` 之后的发布版本。
- **兼容性与迁移**：仅声明精确 `origins` 的既有网页插件 **100% 向后兼容**；声明 `https://*.<域名>` 的新版插件在旧版主程序（`<= 3.6.6`）上会被加载校验拦截，安装前需先升级主程序。

### 2026-12（3.6.2-beta.2 之后）：社区目录与自定义源支持三类插件

- **变更内容**：社区目录（`community-plugins.json`，`schemaVersion: 2`）与自定义插件源同时支持提供商、定时任务和本机采集三类插件；旧客户端 `community-wasm.json` 与 `schemaVersion: 1` 自定义源继续向下兼容提供商。
- **生效版本**：主程序 `3.6.2-beta.2` 之后的发布版本。
- **兼容性与迁移**：对现有网页提供商插件完全向后兼容，无需任何改动。

### 2026-11：单条消息上限由 16 MiB 提到 128 MiB

- **变更内容**：主程序 ↔ 插件的单条消息上限 16 → **128 MiB**；`agent2api-wasm-sdk` 新增 `a2a_message_limit` 导出（由 `sdk::export_provider!` 自动生成），自动资源通道的正文上限与单次调用资源池对齐到 128 MiB；主程序的实例内存与入站计算额度改为随入站体积放大。本仓库 DeepSeek 网页版的内联图片消息护栏同步引用 SDK 上限；入站图片资源通道本身（单图 32 MiB、合计 64 MiB）未调整。
- **生效版本**：主程序 3.6.1 之后的第一个发布版本，以及本仓库用新版 SDK 重新构建的插件（发版时在此处补上确切版本号）。
- **兼容性**：旧插件 + 新主程序行为不变（仍按 16 MiB，超限返回 413 / `plugin_request_too_large` 并提示更新插件）；新插件 + 旧主程序行为不变（旧主程序忽略新增导出）。不涉及清单格式、ABI（仍为 `1`）或 `requires` 能力变化。
- **迁移**：用新版 SDK 重新构建即可；自有传输护栏引用 `agent2api_wasm_sdk::MAX_MESSAGE`，大正文继续走 `resources.v1` 分片。完整说明见 [Agent2API 提供商插件开发指南 · 协议变更记录](https://github.com/aimod-cc/Agent2API/blob/main/docs/provider-plugins.md)。
