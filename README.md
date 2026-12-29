# Agent2WebProviders

**English** · [简体中文](README.zh-CN.md) · [Writing a Web Provider Plugin](./docs/writing-web-provider-plugin.en.md)

> [!NOTE]
> Issues are disabled in this repository — please submit all bug reports, plugin issues, and feature discussions in the main repository: [aimod-cc/Agent2API Issues](https://github.com/aimod-cc/Agent2API/issues). Pull requests are welcome; before opening a PR, please read the [PR Guide](./.agents/skills/pr-guide/SKILL.md) (target `beta`).

**Web Providers** (网页提供商) is the official web-provider plugin for [Agent2API](https://github.com/aimod-cc/Agent2API).
It connects Zhipu Qingyan, DeepSeek Web, Tabbit and OrcaTerm accounts to the gateway's unified model API.
The gateway runs the plugin as a separate process and manages its accounts, routing and usage reports.

Provider capabilities depend on the account and the integration. This plugin uses web-account credentials, not the providers' paid API keys.
For gateway installation and deployment, see the [Agent2API installation guide](https://github.com/aimod-cc/Agent2API/blob/main/docs/install.en.md).

## Supported Providers

The table describes the current implementation. It does not imply that every capability has been verified with a live account.

| Provider | LLM requests | Token auto-refresh | Model list | Balance query | Check-in | Claims |
| --- | :--: | :--: | :--: | :--: | :--: | :--: |
| Zhipu Qingyan | Text; gateway-emulated tools (not live-verified) | ✓ | Online + fallback | Signed-in accounts | Signed-in accounts | Signed-in accounts |
| DeepSeek Web | Text + image input; gateway-emulated tools (not live-verified) | Undeclared | Online configuration + fallback | Undeclared | Undeclared | Undeclared |
| Tabbit (China) | Text; gateway-emulated tools (not live-verified) | ✗ (7-day JWT, re-import) | Online + fallback | Percentage | ✓ | — |
| Tabbit (International) | Text; gateway-emulated tools (not live-verified) | ✗ (7-day JWT, re-import) | Online + fallback | Percentage | ✓ | — |
| OrcaTerm | Text, image input & reasoning; gateway-emulated tools (not WASM live-verified) | Implemented; unverified | Online configuration + fallback | Implemented; unverified (AI assistant quota count) | Undeclared | Undeclared |

“Undeclared” means the capability has not been confirmed or integrated; it does not establish that the upstream service lacks it.

### Zhipu Qingyan

- Supports guest accounts, pasted tokens and local Windows sign-in import.
- Fetches the online model catalog, with a built-in fallback.
- Renews signed-in credentials when a refresh token is available.
- Guests can chat and obtain replacement credentials, but have no points, check-in or reward system.
- Points queries, daily check-in, member rewards and task claims require a signed-in account.
- Existing accounts retain the provider ID `chatglm`.
- The updated gateway emulates text tools and their history/result round trips. This is not native web functionality and has not been live-verified.

### DeepSeek Web

- Accepts your own `chat.deepseek.com` `userToken.value`, with a Cookie when needed.
- Lists one model, `deepseek-web-flash` (display name: DeepSeek Web), using the current default mode from official account settings. Disabled Expert and Vision modes are not separate models.
- Implements streamed text and reasoning, plus actual image uploads referenced through `ref_file_ids` after parsing succeeds.
- Accepts PNG, JPEG, GIF and WebP as base64 data URLs or public HTTP(S) URLs. Local/private addresses and redirects are rejected; fetched images never receive account credentials.
- The web endpoint has no native tool-calling API. Models declare a text-tool contract for emulation and validation by the updated gateway; old gateways or disabled emulation still reject tool requests. Emulated tool calling has not been live-verified.
- Paid API keys are not accepted. Human verification requires signing in manually on the official website.
- Text, streaming, model settings and image shape/color/text recognition have been verified with a live account. Credential renewal, balances, check-in and claims remain undeclared.

### Tabbit

- Two providers: `tabbit` for `web.tabbit.com` (China) and `tabbit-intl` for `web.tabbit.ai` (international). Tokens and signing keys are not interchangeable between the two sites.
- The China site supports phone + SMS-code login (recommended) as well as importing an existing web login state (token + user_id in the Cookie, or the DevTools Copy as cURL of a request). The international site has no reproducible web-auth callback, and phone login is still in upstream rollout, so only an existing login state can be imported.
- The upstream uses the v3 room protocol: create session → join for SSE → post runs. Replies are translated from its events.
- Text only, with tools emulated by the updated gateway rather than a native upstream API. Tool descriptions plus complete history are limited to 16,000 characters; oversized requests fail explicitly without truncating tool results. Image input is not wired, and tool emulation is not live-verified.
- No refresh endpoint: the JWT lasts about 7 days; re-import it after expiry.
- Quota is percentage-based (used %, member level, reset time). Daily check-in uses the real `daily_sign_in` endpoint.
- `unlockPro` (default on) sends the "set as default browser" marker in `unique-uuid` to unlock Premium models. Turning it off may make Premium models return 492.

### OrcaTerm

- The standalone WASM package `agent2api-wasm-orcaterm` moved here from `Agent2Providers` under `provider_category: "web"` while preserving existing provider ID `orcaterm`; it is currently `verified: false` (not yet live-verified in WASM).
- Supports WeChat QR OAuth login (captured in the desktop embedded window via its custom callback), pasting `ot_session` / Bearer / `data.bin`, and explicitly authorized local `data.bin` import; includes a real refresh endpoint (`OAuthRefreshToken`).
- Refreshes per-account bucketed model catalogs from Rainbow configuration (with static fallback), exposing per-model image input and reasoning settings (up to 5 images per message, 15 per request).
- No native upstream client tool-calling endpoint; declares gateway tool emulation per model (`190,000` char budget) and rejects client tool definitions/histories when emulation is disabled. Note that emulated mode collapses multi-turn images into one user message, so the 5-image per-message cap still applies across collapsed images.
- Usage query reads `hunyuan_ai` quota counts and plan name; daily check-in and campaigns are undeclared.

Tokens, cookies and account exports are sensitive credentials. Do not publish or share them.

## Development & Build

Requires Rust 1.88 or newer. The packaging script also requires Node.js.

Build and package for the current platform:

```bash
cargo build --release
node scripts/pack.mjs --skip-build
```

The output is `dist/agent2api-web-providers-<version>-<target>.zip`.
The package contains `pack.json`, the executable, icons and provider capability notes.

For another platform, prepare the corresponding toolchain first:

```bash
cargo build --release --target aarch64-unknown-linux-gnu
node scripts/pack.mjs --skip-build --target aarch64-unknown-linux-gnu
```

Each platform needs its own native executable. The manifest declares:

| Target | Platform |
| --- | --- |
| `x86_64-pc-windows-msvc` | Windows x64 |
| `x86_64-apple-darwin` | macOS Intel |
| `aarch64-apple-darwin` | macOS Apple Silicon |
| `x86_64-unknown-linux-gnu` | Linux / Docker amd64 |
| `aarch64-unknown-linux-gnu` | Linux / Docker arm64 |

## Repository Layout

- [`crates/providers/`](crates/providers/) — provider implementations and plugin executable.
- [`pack.json`](pack.json) — plugin identity, version, providers and platform entry points.
- [`ui/provider-docs.json`](ui/provider-docs.json) — capability notes in six languages.
- [`assets/`](assets/) — provider icons.
- [`scripts/pack.mjs`](scripts/pack.mjs) — native package creation.

The shared `agent2api-provider-protocol` and `agent2api-provider-sdk` crates come from [Agent2Providers](https://github.com/ProvidersPlugin/Agent2Providers).
Their Git dependencies are pinned by tag in [`crates/providers/Cargo.toml`](crates/providers/Cargo.toml).

## License

[GNU Affero General Public License v3.0 (AGPL-3.0)](LICENSE).
