# Writing a Web Provider Plugin (WASM)

**English** · [简体中文](./writing-web-provider-plugin.md)

This guide covers building standalone WebAssembly (`wasm32-unknown-unknown`) **Web Provider** plugins for **Agent2API**.

Web providers share the same WASM sandbox and `agent2api-wasm-sdk` as Agent providers, with specific conventions for category classification, web session credentials, gateway-emulated tool calling, and image input safety. For the full WASM protocol reference, see [Agent2API Provider Plugin Guide](https://github.com/aimod-cc/Agent2API/blob/main/docs/provider-plugins.md).

---

## 1. Key Differences from Agent Providers

| Aspect | Agent Provider (`Agent2Providers`) | Web Provider (`Agent2WebProviders`) |
| --- | --- | --- |
| `pack.json` category | Default (`agent`) | Must set `"provider_category": "web"` |
| Credentials | Official CLI / IDE OAuth or device tokens | Web Cookie / Session / JWT (not paid API keys) |
| Tool calling | Often native upstream | Usually no native API; declare per-model **gateway text-tool emulation** |
| Image input | Upstream-dependent | Use host resource handles; never send web cookies to external image hosts |

---

## 2. Layout & Manifests

Inside this repository, standalone WASM web providers live under `wasm/<provider>/` (see [`wasm/deepseek-web`](../wasm/deepseek-web) and [`wasm/orcaterm`](../wasm/orcaterm)):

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

### `pack.json`

```json
{
  "id": "agent2api-wasm-myweb",
  "name": "MyWeb AI",
  "description": "Web chat with streaming and image uploads, supporting session import and model catalog.",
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

### `wasm.json`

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

> **Size & resource limits**: A single message between the host and a web provider plugin is capped at **128 MiB**, and the per-call resource pool at **128 MiB**. `memory_mib` ranges from 8 to 256 (the host floors ordinary calls at 128 and chat calls at 256, then scales with the inbound message up to 1 GiB). Plugins built with an older SDK that does not report the limit keep running at 16 MiB. Hand large inbound images to `resources.inbound-images.v1`; the remaining JSON still counts toward the single message cap.

---

## 3. Web Provider Rules

- **Session & credentials**: Declare login fields via `login.forms.v1`. Reject paid API keys if incompatible. Do not bypass anti-bot/CAPTCHA checks. Set `supports_refresh: false` when no genuine refresh endpoint exists.
- **Gateway tool emulation**: Declare per-model text-tool emulation metadata and prompt budgets. When emulation is disabled or unsupported by an older gateway, explicitly reject tool calls/histories instead of silently dropping them.
- **Safe image handling**: Use `resources.inbound-images.v1` and `resources.fetch-public.v1` so large images bypass WASM linear memory and external fetches never carry account cookies or touch private IPs.

---

## 4. Build & Test

Inside this repository (requires sibling `Agent2Providers` checkout for shared SDK & build script):

```bash
rustup target add wasm32-unknown-unknown
node wasm/build.mjs deepseek-web
```

Outputs `wasm/dist/<id>-<version>-wasm32-unknown-unknown.zip` and `.sha256`.

For a standalone third-party repository, depend on `agent2api-wasm-sdk` via Git (`https://github.com/ProvidersPlugin/Agent2Providers.git`), keep `pack.json` and `wasm.json` at the repo root, compile with `cargo build --release --target wasm32-unknown-unknown`, package the ZIP root cleanly, and test via **Plugins → More actions → Install from file**.

---

## 5. Distribution

Publish a GitHub Release with `*-wasm32-unknown-unknown.zip` and add the GitHub topic **`agent2api-plugin`** for automatic community catalog discovery, share your repo URL for direct GitHub installation, or publish a `schemaVersion: 2` (backward-compatible with `1`) custom plugin source JSON. See the [Agent2API Plugin Development Overview](https://github.com/aimod-cc/Agent2API/blob/main/docs/plugin-development.md).

---

## 6. Protocol Change Log

### After `3.6.2-beta.2` — Unified Catalog & `schemaVersion: 2` Across All 3 Plugin Types

- **What changed**: Community auto-discovery (`community-plugins.json`, `schemaVersion: 2`) and custom plugin sources now carry all three categories (`agent`/`web`, `scheduled_task`, `local_collector`), while legacy `community-wasm.json` and `schemaVersion: 1` custom sources remain compatible for providers.
- **Effective from**: First Agent2API release after `3.6.2-beta.2`.
- **Compatibility & migration**: 100% backward-compatible for existing Web provider plugins; no changes required.

### 2026-11 — Single message limit raised from 16 MiB to 128 MiB

- **What changed**: The host ↔ plugin single message cap went from 16 to **128 MiB**. `agent2api-wasm-sdk` gained an `a2a_message_limit` export (generated by `sdk::export_provider!`), and its auto-resource body cap plus the host's per-call resource pool were aligned to 128 MiB. Host instance memory and inbound compute budget now scale with the inbound message. In this repository, the DeepSeek web plugin's inline-image message guard now references the SDK cap; the inbound image channel itself (32 MiB per image / 64 MiB total) is unchanged.
- **Effective from**: the first Agent2API host release after 3.6.1, together with plugins in this repository rebuilt against the updated SDK (pin the exact version numbers when the release is cut).
- **Compatibility**: Old plugin + new host is unchanged (still 16 MiB; larger requests get HTTP 413 / `plugin_request_too_large` with a prompt to update the plugin). New plugin + old host is unchanged (the old host ignores the extra export). No manifest format, ABI (still `1`), or `requires` capability changes.
- **Migration**: Rebuild against the updated SDK; derive your own transport guards from `agent2api_wasm_sdk::MAX_MESSAGE` and keep large bodies on `resources.v1` chunking. Full details in the [Agent2API Provider Plugin Guide · Protocol Change Log](https://github.com/aimod-cc/Agent2API/blob/main/docs/provider-plugins.md).
