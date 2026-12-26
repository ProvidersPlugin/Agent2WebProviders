//! 通过主程序通用受控算力能力执行 DeepSeekHashV1 工作量证明计算，避免纯 Wasm 计算耗尽燃料。

use agent2api_wasm_sdk::{self as sdk, json, Error, Result, Value};
use base64::Engine;

const MAX_DIFFICULTY: u64 = 2_000_000;

pub fn solve_for(challenge: &Value, path: &str) -> Result<String> {
    if !matches!(
        path,
        "/api/v0/chat/completion" | "/api/v0/file/upload_file"
    ) {
        return Err(Error::http(400, "DeepSeek 验证目标路径无效"));
    }
    if !challenge.is_object() {
        return Err(Error::http(502, "DeepSeek 没有返回有效的验证挑战"));
    }
    if challenge["algorithm"].as_str() != Some("DeepSeekHashV1") {
        return Err(Error::http(502, "DeepSeek 网页验证算法已变化，请更新插件"));
    }
    let target = challenge["challenge"]
        .as_str()
        .filter(|value| value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or_else(|| Error::http(502, "DeepSeek 验证摘要无效"))?;
    let difficulty = challenge["difficulty"]
        .as_u64()
        .filter(|value| *value > 0 && *value <= MAX_DIFFICULTY)
        .ok_or_else(|| Error::http(502, "DeepSeek 验证难度过高或无效"))?;
    let salt = challenge["salt"]
        .as_str()
        .filter(|value| {
            !value.is_empty() && value.len() <= 256 && !value.chars().any(char::is_control)
        })
        .ok_or_else(|| Error::http(502, "DeepSeek 验证盐无效"))?;
    let signature = challenge["signature"]
        .as_str()
        .filter(|value| {
            !value.is_empty() && value.len() <= 8192 && !value.chars().any(char::is_control)
        })
        .ok_or_else(|| Error::http(502, "DeepSeek 验证签名缺失或无效"))?;
    if challenge
        .get("target_path")
        .is_some_and(|value| value.as_str() != Some(path))
    {
        return Err(Error::http(502, "DeepSeek 验证挑战不属于本次目标路径"));
    }
    let expiry = challenge["expire_at"]
        .as_i64()
        .filter(|value| *value > 0)
        .ok_or_else(|| Error::http(502, "DeepSeek 验证缺少有效期"))?;

    // expire_at 直接拼入挑战前缀且单位可能为秒，不能作为通用算力的毫秒 expires 传入。
    let prefix = format!("{salt}_{expiry}_");
    let answer = sdk::pow::solve_keccak256_match(&prefix, target, difficulty, None).map_err(
        |err| match err.code.as_deref() {
            Some("pow_timeout") => {
                Error::http(504, "DeepSeek 网页验证计算超时，未提交对应请求")
                    .with_code("deepseek_pow_timeout")
            }
            Some("pow_unsolved") => {
                Error::http(502, "DeepSeek 网页验证没有找到有效答案，未提交对应请求")
                    .with_code("deepseek_pow_unsolved")
            }
            _ => Error::http(503, "DeepSeek 网页验证计算失败，请稍后重试")
                .with_code("deepseek_pow_unavailable"),
        },
    )?;

    let proof = json!({
        "algorithm": "DeepSeekHashV1",
        "challenge": target,
        "salt": salt,
        "answer": answer,
        "signature": signature,
        "target_path": path,
    });
    let encoded = base64::engine::general_purpose::STANDARD.encode(proof.to_string());
    if encoded.is_empty() || encoded.len() > 16_384 {
        return Err(Error::http(502, "DeepSeek 验证证明长度异常"));
    }
    Ok(encoded)
}
