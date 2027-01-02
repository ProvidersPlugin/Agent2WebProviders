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

> **Size & resource limits**: A single message between the host and a web provider plugin is capped at **128 MiB**, and the per-call resource pool at **128 MiB**. After `3.7.4`, `protocol.request` aligns with the plugin's active single-message limit (returning HTTP 413 when exceeded; streaming `protocol.push` keeps its 4 MiB per-chunk cap). `memory_mib` ranges from 8 to 256 (the host floors ordinary calls at 128 and chat calls at 256, then scales with the inbound message up to 1 GiB). Plugins built with an older SDK that does not report the limit keep running at 16 MiB. Hand large inbound images to `resources.inbound-images.v1`; the remaining JSON still counts toward the single message cap.

---

## 3. Web Provider Rules

- **Session & credentials**: Declare login fields via `login.forms.v1` (or interactive QR and 10 built-in CAPTCHA engines — Aliyun V2/V3, Geetest v3/v4, Alicom4, Tencent TCaptcha, NetEase YiDun, DingXiang, Cloudflare Turnstile, Google reCAPTCHA v2, and hCaptcha — via `login.interaction.v1`, `login.sms.v1`, `login.captcha.*`, `verification.claim.v1`, and `verification.account.v1`). Reject paid API keys if incompatible. Do not bypass anti-bot/CAPTCHA checks. Set `supports_refresh: false` when no genuine refresh endpoint exists.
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

### `3.8.1` — Multiline & Placeholder Fields in Provider Settings Schema and Script Provider Declarative Config Forms

- **What changed**: Extended the shared `provider_settings::Schema` (used by both WASM `settings_schema` and script `optionsSchema`) with optional `Field` properties `placeholder` (plain string or localized object, `string` / `number` only), `multiline` (boolean, `string` only), and `rows` (integer `2..=20`, requires `multiline: true`), raising `multiline: true` string limits from `8,192 chars / 16 KiB` to **`65,536 chars / 128 KiB`** (single-line strings remain capped at `8,192 chars / 16 KiB`). Also added declarative configuration forms for script providers (OpenCode / NPM script plugins) via static `package.json` `magpie.settingsSchema` / `magpie.settings_schema` (highest priority), module hooks `settingsSchema` / `settings_schema` / `auth.settingsSchema` / `auth.settings_schema`, or v2 definitions `settingsSchema` / `settings_schema` (`version: 1`, ≤ 128 KiB, up to 64 fields, `string`/`number`/`boolean`/`select` only, forbidding `upstream_version`, `storage_provider`, `runtime_overrides`, and credential-like keys; invalid schemas fall back to JSON editing with `optionsSchemaError`), plus incremental `optionsPatch` updates and `optionValues` / `optionEffective` / `optionInvalid` inspection.
- **Effective from**: Agent2API `3.8.1` (built-in Skill `1.0.19`).
- **Compatibility & migration**: **100% backward-compatible** with existing Web provider plugins. Web provider plugins using `placeholder` / `multiline` / `rows` or multiline values over `8,192 chars / 16 KiB` are rejected by older hosts (`< 3.8.1`), so set `"min_app_version": "3.8.1"` in `pack.json`; script plugins declaring `settingsSchema` fall back silently to JSON editing on older hosts without error.

### `3.8.0` — Allowlisted Creator `funding`, Login Prompt `description` & Clearable Inputs, and Static SMS Login Prompts

- **What changed**: `pack.json` accepts optional allowlisted `funding` links (up to 3 across GitHub Sponsors, Afdian, Ko-fi, Buy Me a Coffee, Open Collective, Patreon, Liberapay, Polar; with `.github/FUNDING.yml` fallback), rendered inside the plugin details dialog only with admin-side hide overrides. Login prompts add optional `description` (alias `hint`) helper text and one-click Clear / Restore Default for optional non-secret text fields, and SMS login now allows up to 8 static non-secret `prompts` passed via `params.inputs`. Community conduct: never silently force-bind referral codes—expose them transparently as clearable optional login fields.
- **Effective from**: Agent2API `3.8.0` (built-in Skill `1.0.18`).
- **Compatibility & migration**: **100% backward-compatible** with existing web provider plugins; older hosts ignore `pack.json.funding` and `description`. Set `"min_app_version": "3.8.0"` when adding `prompts` to an SMS login method.

### After `3.7.8` — Multi-Engine Check-In / Claim CAPTCHA (`verification.claim.v1`)

- **What changed**: Expanded `verification.claim.v1` lease validation and desktop/web/mobile check-in verification dialogs from Aliyun V2/V3 only to all **10 built-in cross-platform CAPTCHA engines**: `aliyun`, `tcaptcha`, `geetest4`, `alicom4`, `geetest`, `yidun`, `dingxiang`, `turnstile`, `recaptcha`, and `hcaptcha` (no new `requires` flags). Made `skipModelRequest` optional in `request.config`, aligned engine fields with `login.captcha.*.v1`, kept `aliyun` `param` opaque while encoding the other 9 engines as compact JSON strings, reused `/api/plugin-captcha/frame/{engine}` and `srcDoc` dialogs with shared busy-locking against task CAPTCHAs, and extended a short wake window after accepted non-Aliyun submissions for dynamic re-challenges on fresh leases.
- **Effective from**: First Agent2API host release after `3.7.8` (built-in Skill `1.0.17`).
- **Compatibility & migration**: 100% backward-compatible for all existing Web provider plugins. Web plugins using non-Aliyun engines in `verification.claim.v1` require upgrading the Agent2API host past `3.7.8` (declare `min_app_version` in `pack.json`).

### After `3.7.7` — 7 New Built-In Cross-Platform CAPTCHA Engines & Host-Served Isolated Frames

- **What changed**: Added 7 new login & SMS CAPTCHA capabilities (`login.captcha.tcaptcha.v1`, `login.captcha.geetest4.v1`, `login.captcha.yidun.v1`, `login.captcha.dingxiang.v1`, `login.captcha.turnstile.v1`, `login.captcha.recaptcha.v1`, and `login.captcha.hcaptcha.v1` — 10 engines total alongside Aliyun V2/V3, Geetest v3, and Alicom4), relaxed all non-Aliyun `login.captcha.*.v1` capabilities to accept either `login.interaction.v1` or `login.sms.v1`, and added host-served isolated pages (`/api/plugin-captcha/frame/{engine}`, zero `'self'` `connect-src`, `MessageChannel` handshake) for origin-sensitive widgets; sites strictly pinned to their own hostname can still use desktop `login.webview-capture.v1`.
- **Effective from**: First Agent2API host release after `3.7.7`, paired with updated `agent2api-wasm-sdk` and built-in Skill `1.0.16`.
- **Compatibility & migration**: 100% backward-compatible for all existing Web provider plugins. Web plugins declaring the new capabilities require upgrading the Agent2API host past `3.7.7` (declare `min_app_version` accordingly).

### `3.7.7` / Later Releases — Optional `min_app_version` / `minAppVersion` in `pack.json` & Release-Level Compatibility Metadata

- **What changed**: Added optional `min_app_version` / `minAppVersion` (valid semver string) in `pack.json`, alongside release-level `abi`, `requires`, and `minAppVersion` in admin feeds, website `/api/plugins/catalog`, and `community-plugins.json` (taking the semver max of explicit and feature-derived minimums) for pre-download compatibility gating and auto-update skipping; release batch scripts validate semver syntax. **Never add unsupported top-level fields to `wasm.json`** (older hosts reject unknown top-level keys during strict manifest validation).
- **Effective from**: Client pre-download gating and auto-update skipping take effect in Agent2API `3.7.7` and later releases (admin catalog feeds support it immediately).
- **Compatibility & migration**: 100% backward-compatible with existing Web provider plugins (all new fields are optional; existing plugins need no changes and older clients ignore new catalog fields).

### After `3.7.5` — Optional Account-Based Web Fetch (`web-search.capabilities` / `web-fetch.fetch`)

- **What changed**: Extended `admin.action` `"web-search.capabilities"` (`version: 1`) with optional `"fetch": true` and `"max_fetch_urls"` (`1..=10`, default `10`), decoupled from `"search": true` so Web provider plugins can support search-only, fetch-only, or both without new `requires` flags, and added `admin.action` `"web-fetch.fetch"` (`{ "urls", "timeout_seconds" }` → `{ "pages", "errors"? }`). The host chunks batches serially per bound account by `max_fetch_urls`, enforces `KeyScope` provider allowlists across Skill / REST (`/api/web-search/fetch`) / MCP, and supports fetch connection tests (`operation: "fetch"`).
- **Effective from**: First Agent2API host release after `3.7.5` (built-in Skill `1.0.14`).
- **Compatibility & migration**: 100% backward-compatible for all existing Web provider plugins (`protocol: 1`, `abi: 1`, and `requires` unchanged). Plugins declaring `"fetch": true` require upgrading the Agent2API host (`<= 3.7.5` ignores `fetch`).

### After `3.7.5` — Generic Host Foundations (`crypto.pow.v1`, `login.webview-capture.v1`, `desktop.credentials.declarative.v1`, Expanded `custom_loopback_profiles`)

- **What changed**: Added provider-agnostic bounded PoW solver `crypto.pow.v1` (`crypto.pow.solve`: `cap_sha256`, `sha256_prefix`, `keccak256_match`/`deepseek_hash_v1`; legacy `crypto.deepseek-pow.v1` and `crypto.monkeycode-cap.v1` remain compatible and delegate to it). Expanded `managed_login.custom_loopback_profiles` (exact-match blocking of the 6 legacy built-in profile IDs only; up to 16 ports / 48 authorization origins). Added declarative desktop WebView login capture `login.webview-capture.v1` (`wasm.json` `webview_capture`, zero custom script, exact public HTTPS `target_origins` within `origins`, PSL same-site `cookie_domains`, all declared required cookies/localStorage keys non-empty, `stable_ms` ≤ 10 s). Added declarative read-only desktop credential reader `desktop.credentials.declarative.v1` (`wasm.json` `desktop_credentials`: `json_file`, read-only `sqlite`, `keyring`, optional `remote_snapshot: true`).
- **Effective from**: First Agent2API host release after `3.7.5` (built-in Skill `1.0.13`).
- **Compatibility & migration**: 100% backward-compatible for all existing Web provider plugins (`protocol: 1`, `abi: 1`, and legacy capabilities unchanged). Web plugins declaring the new capabilities or expanded loopback limits require upgrading the Agent2API host (`<= 3.7.5` rejects them at manifest load time).

### After `3.7.5` — Unified Account Error Semantics (`error_semantics`), Dynamic Login Window Hints & Runtime Plugin Icons

- **What changed**: Host credential maintenance, usage queries, account warmup, and conversation forwarding now resolve standard account-error semantics instead of hardcoded per-provider error codes. Web provider plugins can declare an optional top-level `error_semantics` array in `provider.info` (`[{ "semantic": "<name>", "codes": ["..."] }]`, up to 32 entries / 64 codes each) using the 7 canonical semantics: `relogin_required`, `refresh_unconfirmed`, `verification_required`, `service_restricted`, `account_ineligible`, `quota_exhausted`, and `no_usage_retry` (`agent2api-wasm-sdk::error_rules` adds `SEMANTIC_*` constants plus `semantic` / `attach_semantics`). Desktop `login.start` also supports optional `callbackUrls` / `callbacks` and `login_ui` flags (`allowHttpsPopups`, `directLoopbackCallback`, `socialRestore`), and `/plugins/runtime/providers/<id>.(png|svg|webp|jpg)` now reads installed plugin package icons dynamically before falling back to bundled icons.
- **Effective from**: First Agent2API host release after `3.7.5`, paired with updated `agent2api-wasm-sdk`.
- **Compatibility & migration**: 100% backward-compatible for all existing Web provider plugins (`protocol: 1`, `abi: 1` unchanged; all new fields optional). Declaring `error_semantics` in `provider.info` is safe on hosts `<= 3.7.5` (unknown handshake keys are ignored); avoid serializing `account_semantic` on runtime error objects when targeting hosts `<= 3.7.5`.

### After `3.7.4` — `protocol.request` Limit Aligned with Channel Message Cap & Clear 413 / Resource Limit Diagnostics

- **What changed**: Raised the host `protocol.request` input/output JSON limit under `protocol.convert.v1` from 4 MiB to align with the plugin's active single-message cap (**128 MiB** for current SDK builds, **16 MiB** for legacy SDK builds, reserving the 11-byte reply envelope; `init` contract adds `limits.protocolRequestBytes`), while keeping streaming `protocol.push` at 4 MiB per chunk. Oversized `protocol.request` payloads now return `plugin_request_too_large` (HTTP **413** / non-retryable `BadRequest`) with clear size guidance instead of 503, and host `plugin_resource_limit` messages plus fallback diagnostics are preserved rather than swallowed.
- **Effective from**: First Agent2API host release after `3.7.4` (built-in Skill `1.0.12`).
- **Compatibility & migration**: 100% backward-compatible for all existing Web provider plugins with no code or rebuild changes required; upgrading the host unlocks the higher cap automatically.

### After `3.6.11` — Static Outbound Keyword Replacement Rules in `wasm.json` (`sanitize_rules`)

- **What changed**: Added optional static `sanitize_rules` array in `wasm.json` (no extra `requires` needed; up to 32 rules per plugin, `pattern` / `replacement` up to 1024 chars each, supporting `literal` / `regex`, regex-deletion `repeat`, and `roles` scoping). Rules apply strictly to the declaring plugin's own provider only (under the global Keyword Replacement switch); users can inspect, toggle, edit, delete, or restore defaults per plugin in **Settings → Security → Keyword Replacement**, with overrides persisted across upgrades and cleaned up on uninstall.
- **Effective from**: First Agent2API host release after `3.6.11` (built-in Skill `1.0.10`).
- **Compatibility & migration**: 100% backward-compatible for existing Web provider plugins. Plugins declaring `sanitize_rules` require upgrading the Agent2API host (`<= 3.6.11` rejects unknown manifest fields).

### After `3.6.8` — Flexible Generic Web Auth Callbacks (`managed_login.custom_loopback_profiles` & `login.callback.v1`)

- **What changed**: Expanded `wasm.json` `managed_login.custom_loopback_profiles` (up to 8 profiles) with `callback_method: "get" | "post_form"` (CORS-pinned POST form + preflight limited to declared `authorization_origins`), optional stateless mode (`require_state: false`, requiring ephemeral `ports: [0]`), custom `state_param`/`code_param`/`redirect_param`/`redirect_in_query`, chained multi-stage callbacks (up to 6 step transitions per flow), and dual-channel `allow_poll_completion: true`. Also added path-bound `GET /api/session/login/wasm-callback/{flow}` plus `callback_url_with_flow` and `callback_origin` injection for `login.callback.v1`, and added `publish_browser_with_options`, `CallbackInput`, and `take_callback_input` in `agent2api-wasm-sdk`.
- **Effective from**: First Agent2API host release after `3.6.8`, paired with updated `agent2api-wasm-sdk`.
- **Compatibility & migration**: 100% backward-compatible for existing Web provider plugins. Plugins declaring the new manifest options or using `/api/session/login/wasm-callback/{flow}` require upgrading the host (`<= 3.6.8` rejects them or lacks the route).

### After `3.6.6` — Inbound Image Channel, Universal QR & CAPTCHA Capabilities Open to All Web Providers

- **What changed**: Removed the `deepseek-web`-only restriction on `resources.inbound-images.v1` so any Web provider declaring `resources.v1` + `resources.inbound-images.v1` can receive inbound chat images via host resource handles. Also opened universal QR login (`text` / `imageDataUrl` / `origins`-allowlisted HTTPS `url`), login & SMS Aliyun V2/V3 and custom-`captchaId` Alicom4 CAPTCHA (`login.captcha.aliyun.v1`, `login.captcha.alicom4.v1`, `login.sms.alicom4.v1`), account/model-request CAPTCHA token pool (`verification.account.v1`), and sandboxed custom loopback OAuth callbacks (`managed_login.custom_loopback_profiles`), alongside formally documenting `verification.claim.v1`.
- **Effective from**: First Agent2API host release after `3.6.6`, paired with updated `agent2api-wasm-sdk`.
- **Compatibility & migration**: 100% backward-compatible for existing Web provider plugins. Third-party Web plugins declaring newly opened capabilities require upgrading the Agent2API host (`<= 3.6.6` rejects them at manifest load time).

### After `3.6.6` — Constrained Single-Label Subdomain Wildcards in `wasm.json` `origins`

- **What changed**: `wasm.json` `origins` now accepts constrained single-label subdomain wildcards (`https://*.<registrable-domain>`) alongside exact HTTPS origins (default port 443 only; matches one DNS label only; rejects reserved/local TLDs, common 2-level public suffixes, and shared multi-tenant cloud/hosting domains; keeps redirects disabled; blocks loopback/private IPs on direct connections).
- **Effective from**: First Agent2API host release after `3.6.6`.
- **Compatibility & migration**: 100% backward-compatible for existing Web provider plugins using exact `origins`. Plugins declaring `https://*.<domain>` require upgrading the host before installation (`<= 3.6.6` rejects wildcards at load time).

### After `3.6.2-beta.2` — Unified Catalog & `schemaVersion: 2` Across All 3 Plugin Types

- **What changed**: Community auto-discovery (`community-plugins.json`, `schemaVersion: 2`) and custom plugin sources now carry all three categories (`agent`/`web`, `scheduled_task`, `local_collector`), while legacy `community-wasm.json` and `schemaVersion: 1` custom sources remain compatible for providers.
- **Effective from**: First Agent2API release after `3.6.2-beta.2`.
- **Compatibility & migration**: 100% backward-compatible for existing Web provider plugins; no changes required.

### 2026-11 — Single message limit raised from 16 MiB to 128 MiB

- **What changed**: The host ↔ plugin single message cap went from 16 to **128 MiB**. `agent2api-wasm-sdk` gained an `a2a_message_limit` export (generated by `sdk::export_provider!`), and its auto-resource body cap plus the host's per-call resource pool were aligned to 128 MiB. Host instance memory and inbound compute budget now scale with the inbound message. In this repository, the DeepSeek web plugin's inline-image message guard now references the SDK cap; the inbound image channel itself (32 MiB per image / 64 MiB total) is unchanged.
- **Effective from**: the first Agent2API host release after 3.6.1, together with plugins in this repository rebuilt against the updated SDK (pin the exact version numbers when the release is cut).
- **Compatibility**: Old plugin + new host is unchanged (still 16 MiB; larger requests get HTTP 413 / `plugin_request_too_large` with a prompt to update the plugin). New plugin + old host is unchanged (the old host ignores the extra export). No manifest format, ABI (still `1`), or `requires` capability changes.
- **Migration**: Rebuild against the updated SDK; derive your own transport guards from `agent2api_wasm_sdk::MAX_MESSAGE` and keep large bodies on `resources.v1` chunking. Full details in the [Agent2API Provider Plugin Guide · Protocol Change Log](https://github.com/aimod-cc/Agent2API/blob/main/docs/provider-plugins.md).
