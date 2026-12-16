use crate::errors::{Error, Result};

fn bad(input: &[u8], reason: &str) -> Error {
    Error::Invalid {
        what: "node HTTP response",
        input: String::from_utf8_lossy(input).chars().take(80).collect(),
        reason: reason.to_owned(),
    }
}

pub(crate) fn getparam(body: &[u8], name: &str) -> Result<String> {
    let json: serde_json::Value = serde_json::from_slice(body)?;
    let returncode = json.get("returncode").and_then(serde_json::Value::as_i64);
    match (returncode, json.get(name).and_then(serde_json::Value::as_str)) {
        (Some(0), Some(value)) => Ok(value.to_owned()),
        _ => Err(bad(body, &format!("parameter {name} not returned"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETCALL: &[u8] = include_bytes!("../../tests/fixtures/getparam_setcall.http");

    fn body(raw: &[u8]) -> &[u8] {
        let end = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        &raw[end + 4..]
    }

    #[test]
    fn real_node_response() {
        assert_eq!(getparam(body(SETCALL), "setcall").unwrap(), "QA0OWN-11");
    }

    #[test]
    fn refused_or_malformed_answers() {
        assert!(getparam(b"{\"returncode\":2,\"x\":\"\"}", "x").is_err());
        assert!(getparam(b"not json", "x").is_err());
        assert!(getparam(b"{\"returncode\":0}", "x").is_err());
    }
}
