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

> **注意**：`origins` 必须只列出目标网站的精确 HTTPS 源；需要公网抓图时通过 `resources.fetch-public.v1` 由宿主安全代拉，绝不要向 `origins` 添加无关域名。

> **体积与资源上限**：网页提供商与主程序之间的单条消息上限为 **128 MiB**，单次调用的资源池为 **128 MiB**；`memory_mib` 范围为 8–256（主程序运行期兜底：普通调用保底 128、对话调用保底 256，并按入站消息体积放大，封顶 1 GiB）。用旧版 SDK 构建、未上报上限的插件仍按 16 MiB 运行。入站大图请交给 `resources.inbound-images.v1` 资源化入场，其余 JSON 仍计入单条消息上限。

---

## 3. 网页提供商专项规范

### 登录与凭证处理

- **明确告知凭证范围**：通过 `login.forms.v1` 声明表单字段（如 Cookie、Token 或 DevTools 导出的会话信息），敏感字段由宿主负责本地加密保存。
- **遇到人机验证不绕过**：若上游要求验证码或滑块，提示用户在官方网页或宿主受控登录交互中完成，禁止在插件内尝试绕过反爬机制。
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

### 2026-12（3.6.2-beta.2 之后）：社区目录与自定义源支持三类插件

- **变更内容**：社区目录（`community-plugins.json`，`schemaVersion: 2`）与自定义插件源同时支持提供商、定时任务和本机采集三类插件；旧客户端 `community-wasm.json` 与 `schemaVersion: 1` 自定义源继续向下兼容提供商。
- **生效版本**：主程序 `3.6.2-beta.2` 之后的发布版本。
- **兼容性与迁移**：对现有网页提供商插件完全向后兼容，无需任何改动。

### 2026-11：单条消息上限由 16 MiB 提到 128 MiB

- **变更内容**：主程序 ↔ 插件的单条消息上限 16 → **128 MiB**；`agent2api-wasm-sdk` 新增 `a2a_message_limit` 导出（由 `sdk::export_provider!` 自动生成），自动资源通道的正文上限与单次调用资源池对齐到 128 MiB；主程序的实例内存与入站计算额度改为随入站体积放大。本仓库 DeepSeek 网页版的内联图片消息护栏同步引用 SDK 上限；入站图片资源通道本身（单图 32 MiB、合计 64 MiB）未调整。
- **生效版本**：主程序 3.6.1 之后的第一个发布版本，以及本仓库用新版 SDK 重新构建的插件（发版时在此处补上确切版本号）。
- **兼容性**：旧插件 + 新主程序行为不变（仍按 16 MiB，超限返回 413 / `plugin_request_too_large` 并提示更新插件）；新插件 + 旧主程序行为不变（旧主程序忽略新增导出）。不涉及清单格式、ABI（仍为 `1`）或 `requires` 能力变化。
- **迁移**：用新版 SDK 重新构建即可；自有传输护栏引用 `agent2api_wasm_sdk::MAX_MESSAGE`，大正文继续走 `resources.v1` 分片。完整说明见 [Agent2API 提供商插件开发指南 · 协议变更记录](https://github.com/aimod-cc/Agent2API/blob/main/docs/provider-plugins.md)。
