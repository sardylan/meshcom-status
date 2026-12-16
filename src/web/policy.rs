use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{HeaderName, HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

pub(crate) const HEALTH: &str = "/health";

pub(crate) type Headers = Arc<[(HeaderName, HeaderValue)]>;

fn host_name(host: &str) -> Option<&str> {
    let name = if host.starts_with('[') {
        host.split_once(']').map(|(ip, _)| &host[..=ip.len()])?
    } else {
        host.split_once(':').map_or(host, |(name, _)| name)
    };
    let ok = !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._[]:".contains(&b));
    ok.then_some(name)
}

pub(crate) fn location(host: Option<&str>, https_port: u16, path_and_query: &str) -> Option<String> {
    let name = host_name(host?.trim())?;
    let port = if https_port == 443 {
        String::new()
    } else {
        format!(":{https_port}")
    };
    Some(format!("https://{name}{port}{path_and_query}"))
}

pub(crate) async fn redirect(State(https_port): State<u16>, request: Request, next: Next) -> Response {
    if request.uri().path() == HEALTH {
        return next.run(request).await;
    }
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .or_else(|| request.uri().host());
    let target = request.uri().path_and_query().map_or("/", |p| p.as_str());
    match location(host, https_port, target).and_then(|l| HeaderValue::from_str(&l).ok()) {
        Some(l) => (StatusCode::TEMPORARY_REDIRECT, [(header::LOCATION, l)]).into_response(),
        None => super::problem(StatusCode::BAD_REQUEST, "no usable Host header"),
    }
}

pub(crate) async fn add_headers(State(headers): State<Headers>, request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let target = response.headers_mut();
    headers.iter().for_each(|(name, value)| {
        if !target.contains_key(name) {
            target.insert(name.clone(), value.clone());
        }
    });
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redirect_locations() {
        assert_eq!(
            location(Some("example.org:8080"), 8443, "/a?b=1").as_deref(),
            Some("https://example.org:8443/a?b=1")
        );
        assert_eq!(
            location(Some("example.org"), 443, "/").as_deref(),
            Some("https://example.org/")
        );
        assert_eq!(
            location(Some("[2001:db8::1]:8080"), 8443, "/").as_deref(),
            Some("https://[2001:db8::1]:8443/")
        );
        assert_eq!(location(None, 8443, "/"), None);
        assert_eq!(location(Some(""), 8443, "/"), None);
        assert_eq!(location(Some("evil.org/x"), 8443, "/"), None);
        assert_eq!(location(Some("[::1"), 8443, "/"), None);
    }
}
