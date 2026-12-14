use agent2api_wasm_sdk::{self as sdk, json, Error, Result, Value};
use base64::Engine;

use crate::{errors::text, sign};

pub fn jwt(token: &str) -> Option<Value> {
    let payload = token.split('.').nth(1)?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload.trim_end_matches('='))
        .or_else(|_| base64::engine::general_purpose::STANDARD.decode(payload))
        .ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub fn field(secret: &Value, names: &[&str]) -> String {
    let top = text(secret, names);
    if top.is_empty() {
        text(&secret["auth"], names)
    } else {
        top
    }
}

pub fn strip_bearer(value: &str) -> String {
    let mut value = value.trim();
    while value
        .get(..7)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("bearer "))
    {
        value = value[7..].trim();
    }
    value.to_string()
}

pub fn access_only(secret: &Value) -> String {
    strip_bearer(&field(
        secret,
        &["accessToken", "access_token", "token", "chatglm_token"],
    ))
}

pub fn access(secret: &Value) -> String {
    let access = access_only(secret);
    if access.is_empty() {
        refresh(secret)
    } else {
        access
    }
}

pub fn refresh(secret: &Value) -> String {
    strip_bearer(&field(
        secret,
        &["refreshToken", "refresh_token", "chatglm_refresh_token"],
    ))
}

pub fn jwt_is_guest(token: &str) -> Option<bool> {
    jwt(token).and_then(|value| value["is_guest"].as_bool())
}

pub fn is_guest(secret: &Value) -> bool {
    secret["isGuest"]
        .as_bool()
        .or_else(|| jwt_is_guest(&access(secret)))
        .or_else(|| (secret["source"].as_str() == Some("guest")).then_some(true))
        .unwrap_or(false)
}

pub fn expires(token: &str) -> Option<i64> {
    let value = jwt(token)?;
    value["exp"]
        .as_i64()
        .or_else(|| value["exp"].as_str().and_then(|value| value.parse().ok()))
        .filter(|value| *value > 0)
        .map(|value| value.saturating_mul(1000))
}

pub fn expiring_within(secret: &Value, min_lead_ms: i64) -> bool {
    let lead = 3_600_000_i64.max(min_lead_ms.max(0));
    (is_guest(secret) || !refresh(secret).is_empty())
        && expires(&access(secret))
            .is_some_and(|expiry| expiry.saturating_sub(lead) <= sdk::now())
}

pub fn expiring(secret: &Value) -> bool {
    expiring_within(secret, 0)
}

pub fn device(secret: &Value) -> Result<String> {
    let explicit = field(secret, &["deviceId", "device_id"]);
    if !explicit.is_empty() {
        return if sign::valid_device(&explicit) {
            Ok(explicit)
        } else {
            Err(Error::http(400, "智谱账号设备号无效，请重新导入"))
        };
    }
    let tokens = [access(secret), refresh(secret)];
    // 优先采用非访客 JWT 中的设备号，避免被残留访客令牌的设备号覆盖。
    for prefer_non_guest in [true, false] {
        for token in &tokens {
            if let Some(value) = jwt(token) {
                if prefer_non_guest && value["is_guest"].as_bool() == Some(true) {
                    continue;
                }
                let id = text(&value, &["device_id"]);
                if sign::valid_device(&id) {
                    return Ok(id);
                }
            }
        }
    }
    sign::uuid()
}

pub fn valid_token(token: &str) -> bool {
    token.len() <= 32768 && !token.chars().any(char::is_control)
}

fn strip_cookie_value(raw: &str) -> String {
    let trimmed = raw.trim();
    let unquoted = trimmed
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .unwrap_or(trimmed);
    strip_bearer(unquoted)
}

/// 为 Cookie 中的同名候选令牌打分：正式账号优先于访客，专用键名优先于通用键名，同档优先更新的 JWT。
fn token_rank(token: &str, primary_key: bool, expected_type: &str) -> (u8, u8, i64) {
    let claims = jwt(token);
    let tier = match claims.as_ref() {
        Some(value) if value["is_guest"].as_bool() == Some(true) => {
            if primary_key { 2 } else { 0 }
        }
        Some(_) => {
            if primary_key { 5 } else { 4 }
        }
        None => {
            if primary_key { 3 } else { 1 }
        }
    };
    let type_match = claims
        .as_ref()
        .and_then(|value| value["type"].as_str())
        .map(|kind| u8::from(kind.eq_ignore_ascii_case(expected_type)))
        .unwrap_or(0);
    let expiry = expires(token).unwrap_or(0);
    (tier, type_match, expiry)
}

fn parse_cookie_pairs(input: &str) -> Value {
    let trimmed = input.trim();
    let body = if trimmed.len() >= 7 && trimmed[..7].eq_ignore_ascii_case("cookie:") {
        &trimmed[7..]
    } else {
        trimmed
    };
    let mut best_access: Option<((u8, u8, i64), String)> = None;
    let mut best_refresh: Option<((u8, u8, i64), String)> = None;
    for part in body.split([';', '\n', '\r']) {
        if let Some((key, value)) = part.trim().split_once('=') {
            let key = key.trim();
            let candidate = strip_cookie_value(value);
            if candidate.is_empty() {
                continue;
            }
            match key {
                "chatglm_token" | "access_token" => {
                    let rank = token_rank(&candidate, key == "chatglm_token", "access");
                    if best_access.as_ref().is_none_or(|(best, _)| rank >= *best) {
                        best_access = Some((rank, candidate));
                    }
                }
                "chatglm_refresh_token" | "refresh_token" => {
                    let rank = token_rank(&candidate, key == "chatglm_refresh_token", "refresh");
                    if best_refresh.as_ref().is_none_or(|(best, _)| rank >= *best) {
                        best_refresh = Some((rank, candidate));
                    }
                }
                _ => {}
            }
        }
    }
    let mut parsed = json!({});
    if let Some((_, token)) = best_access {
        parsed["accessToken"] = json!(token);
    }
    if let Some((_, token)) = best_refresh {
        parsed["refreshToken"] = json!(token);
    }
    parsed
}

pub fn read_text(input: &str) -> Result<Value> {
    if input.len() > 128 * 1024 {
        return Err(Error::http(400, "智谱凭证文本过大"));
    }
    let input = input.trim();
    if input.is_empty() {
        return Err(Error::http(400, "智谱凭证文本为空"));
    }
    if let Ok(mut value) = serde_json::from_str::<Value>(input) {
        if value.is_object() {
            if access_only(&value).is_empty() && refresh(&value).is_empty() {
                let cookie_text = field(&value, &["cookie", "cookies"]);
                if !cookie_text.is_empty() {
                    let from_cookie = parse_cookie_pairs(&cookie_text);
                    let cookie_access = access_only(&from_cookie);
                    let cookie_refresh = refresh(&from_cookie);
                    if !cookie_access.is_empty() {
                        value["accessToken"] = json!(cookie_access);
                    }
                    if !cookie_refresh.is_empty() {
                        value["refreshToken"] = json!(cookie_refresh);
                    }
                }
            }
            return Ok(value);
        }
        if let Some(value) = value.as_str() {
            return Ok(json!({ "accessToken": value }));
        }
        return Err(Error::http(400, "智谱凭证 JSON 必须是字段对象或令牌字符串"));
    }
    if input.starts_with('{') || input.starts_with('[') || input.starts_with('"') {
        return Err(Error::http(400, "智谱凭证 JSON 格式无效"));
    }
    let parsed = parse_cookie_pairs(input);
    if parsed["accessToken"].is_string() || parsed["refreshToken"].is_string() {
        return Ok(parsed);
    }
    Ok(json!({ "accessToken": strip_bearer(input) }))
}

pub fn uid(secret: &Value) -> String {
    let uid = field(secret, &["uid", "userId", "user_id"]);
    if !uid.is_empty() {
        return uid;
    }
    jwt(&access(secret))
        .and_then(|value| value.get("uid").or_else(|| value.get("sub")).cloned())
        .map(|value| {
            value
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| value.to_string())
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_jwt(payload: Value) -> String {
        let encoded = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(payload.to_string().as_bytes());
        format!("eyJhbGciOiJIUzI1NiJ9.{encoded}.sig")
    }

    #[test]
    fn cookie_prefers_logged_in_token_over_trailing_guest_token() {
        let logged_in = fake_jwt(json!({ "uid": "u1", "is_guest": false, "type": "access", "exp": 2000 }));
        let guest = fake_jwt(json!({ "uid": "g1", "is_guest": true, "type": "access", "exp": 3000 }));
        let refresh = fake_jwt(json!({ "uid": "u1", "is_guest": false, "type": "refresh", "exp": 9000 }));
        let guest_refresh = fake_jwt(json!({ "uid": "g1", "is_guest": true, "type": "refresh", "exp": 9500 }));
        let cookie = format!(
            "Cookie: chatglm_token={logged_in}; chatglm_token={guest}; chatglm_refresh_token={refresh}; chatglm_refresh_token={guest_refresh}; access_token=unrelated"
        );
        let parsed = match read_text(&cookie) {
            Ok(value) => value,
            Err(error) => {
                assert_eq!(error.message, "");
                return;
            }
        };
        assert_eq!(access_only(&parsed), logged_in);
        assert_eq!(super::refresh(&parsed), refresh);
    }

    #[test]
    fn cookie_keeps_primary_guest_jwt_over_unrelated_generic_access_token() {
        let guest = fake_jwt(json!({ "uid": "g1", "is_guest": true, "type": "access", "exp": 3000 }));
        let cookie = format!("chatglm_token={guest}; access_token=non_jwt_value");
        let parsed = match read_text(&cookie) {
            Ok(value) => value,
            Err(error) => {
                assert_eq!(error.message, "");
                return;
            }
        };
        assert_eq!(access_only(&parsed), guest);
    }

    #[test]
    fn is_guest_fallback_does_not_misclassify_access_only_logged_in_account() {
        let token_without_guest_claim = fake_jwt(json!({ "uid": "u1", "type": "access" }));
        let secret = json!({ "accessToken": token_without_guest_claim, "source": "manual" });
        assert!(!is_guest(&secret));

        let guest_token = fake_jwt(json!({ "uid": "g1", "is_guest": true, "type": "access" }));
        assert!(is_guest(&json!({ "accessToken": guest_token })));
        assert!(is_guest(&json!({ "accessToken": "opaque", "source": "guest" })));
        assert!(!is_guest(&json!({ "accessToken": "opaque", "source": "manual" })));
    }

    #[test]
    fn device_prefers_non_guest_jwt_device_id() {
        let guest_dev = "11111111-1111-4111-8111-111111111111";
        let user_dev = "22222222-2222-4222-8222-222222222222";
        let guest_access = fake_jwt(json!({ "is_guest": true, "device_id": guest_dev }));
        let user_refresh = fake_jwt(json!({ "is_guest": false, "device_id": user_dev }));
        let resolved = match device(&json!({ "accessToken": guest_access, "refreshToken": user_refresh })) {
            Ok(id) => id,
            Err(error) => {
                assert_eq!(error.message, "");
                return;
            }
        };
        assert_eq!(resolved, user_dev);
    }
}
