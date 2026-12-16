use std::net::IpAddr;

use axum::http::{HeaderMap, HeaderName};

use crate::clock;
use crate::config::IpNet;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Entry<'a> {
    pub(crate) client: Option<IpAddr>,
    pub(crate) at_micros: u64,
    pub(crate) method: &'a str,
    pub(crate) target: &'a str,
    pub(crate) version: &'a str,
    pub(crate) status: u16,
    pub(crate) bytes: Option<u64>,
    pub(crate) referer: Option<&'a [u8]>,
    pub(crate) agent: Option<&'a [u8]>,
    pub(crate) seconds: f64,
}

fn escaped(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| match b {
            b'"' => "\\\"".to_owned(),
            b'\\' => "\\\\".to_owned(),
            b' '..=b'~' => char::from(b).to_string(),
            _ => format!("\\x{b:02X}"),
        })
        .collect()
}

fn quoted(value: Option<&[u8]>) -> String {
    format!("\"{}\"", value.map_or_else(|| "-".to_owned(), escaped))
}

pub(crate) fn line(e: &Entry<'_>) -> String {
    let client = e.client.map_or_else(|| "-".to_owned(), |c| c.to_string());
    let request = format!("{} {} {}", e.method, e.target, e.version);
    let bytes = e
        .bytes
        .filter(|b| *b > 0)
        .map_or_else(|| "-".to_owned(), |b| b.to_string());
    format!(
        "{client} - - {} {} {} {bytes} {} {} {:.3}",
        clock::common_log_time(e.at_micros),
        quoted(Some(request.as_bytes())),
        e.status,
        quoted(e.referer),
        quoted(e.agent),
        e.seconds
    )
}

fn address(raw: &str) -> Option<IpAddr> {
    let value = raw.trim().trim_matches('"');
    if let Some(rest) = value.strip_prefix('[') {
        return rest.split_once(']').and_then(|(ip, _)| ip.parse().ok());
    }
    value.parse::<IpAddr>().ok().or_else(|| {
        value
            .rsplit_once(':')
            .filter(|(ip, port)| !ip.contains(':') && port.parse::<u16>().is_ok())
            .and_then(|(ip, _)| ip.parse().ok())
    })
}

fn forwarded_for(element: &str) -> Option<&str> {
    element.split(';').find_map(|pair| {
        pair.split_once('=')
            .filter(|(k, _)| k.trim().eq_ignore_ascii_case("for"))
            .map(|(_, v)| v)
    })
}

fn listed(name: &HeaderName, headers: &HeaderMap) -> Option<Vec<String>> {
    let values: Vec<String> = headers
        .get_all(name)
        .iter()
        .map(|v| String::from_utf8_lossy(v.as_bytes()).into_owned())
        .collect();
    if values.is_empty() {
        return None;
    }
    let elements = values.iter().flat_map(|v| v.split(',')).map(str::to_owned);
    Some(if name.as_str() == "forwarded" {
        elements.map(|e| forwarded_for(&e).unwrap_or("").to_owned()).collect()
    } else {
        elements.collect()
    })
}

pub(crate) fn client(peer: IpAddr, headers: &HeaderMap, names: &[HeaderName], trusted: &[IpNet]) -> IpAddr {
    let peer = peer.to_canonical();
    let is_trusted = |ip: IpAddr| trusted.iter().any(|n| n.contains(ip));
    if !is_trusted(peer) {
        return peer;
    }
    let Some(values) = names.iter().find_map(|n| listed(n, headers)) else {
        return peer;
    };
    let addresses: Option<Vec<IpAddr>> = values.iter().map(|v| address(v).map(|a| a.to_canonical())).collect();
    match addresses {
        Some(all) => all
            .iter()
            .rev()
            .find(|a| !is_trusted(**a))
            .or(all.first())
            .copied()
            .unwrap_or(peer),
        None => peer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry() -> Entry<'static> {
        Entry {
            client: Some("203.0.113.7".parse().unwrap()),
            at_micros: 1_794_564_903_000_000,
            method: "GET",
            target: "/api/v1/status?x=1",
            version: "HTTP/1.1",
            status: 200,
            bytes: Some(1234),
            referer: Some(b"https://app.example/"),
            agent: Some(b"Mozilla/5.0 (X11; Linux x86_64)"),
            seconds: 0.0123,
        }
    }

    #[test]
    fn combined_log_format_with_duration() {
        assert_eq!(
            line(&entry()),
            "203.0.113.7 - - [13/Nov/2026:10:15:03 +0000] \"GET /api/v1/status?x=1 HTTP/1.1\" 200 1234 \
             \"https://app.example/\" \"Mozilla/5.0 (X11; Linux x86_64)\" 0.012"
        );
    }

    #[test]
    fn missing_values_are_dashes() {
        let e = Entry {
            client: None,
            bytes: Some(0),
            referer: None,
            agent: None,
            ..entry()
        };
        assert!(line(&e).starts_with("- - - ["), "{}", line(&e));
        assert!(line(&e).ends_with(" 200 - \"-\" \"-\" 0.012"), "{}", line(&e));
    }

    #[test]
    fn quotes_cannot_be_forged() {
        let e = Entry {
            agent: Some(b"a\"b\\c\n\xFF"),
            ..entry()
        };
        assert!(line(&e).contains("\"a\\\"b\\\\c\\x0A\\xFF\""), "{}", line(&e));
    }

    fn headers(pairs: &[(&str, &str)]) -> HeaderMap {
        pairs
            .iter()
            .map(|(k, v)| (HeaderName::from_bytes(k.as_bytes()).unwrap(), v.parse().unwrap()))
            .collect()
    }

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    fn names(list: &[&str]) -> Vec<HeaderName> {
        list.iter()
            .map(|n| HeaderName::from_bytes(n.as_bytes()).unwrap())
            .collect()
    }

    fn local() -> Vec<IpNet> {
        vec!["127.0.0.1/32".parse().unwrap(), "10.0.0.0/8".parse().unwrap()]
    }

    #[test]
    fn untrusted_peers_are_the_client() {
        let h = headers(&[("x-forwarded-for", "198.51.100.1")]);
        let n = names(&["X-Forwarded-For"]);
        assert_eq!(client(ip("192.0.2.9"), &h, &n, &local()), ip("192.0.2.9"));
        assert_eq!(client(ip("127.0.0.1"), &h, &[], &local()), ip("127.0.0.1"));
    }

    #[test]
    fn forwarded_for_is_read_from_the_right() {
        let n = names(&["X-Forwarded-For"]);
        let h = headers(&[("x-forwarded-for", "1.1.1.1, 198.51.100.1, 10.0.0.2")]);
        assert_eq!(client(ip("127.0.0.1"), &h, &n, &local()), ip("198.51.100.1"));
        let all_trusted = headers(&[("x-forwarded-for", "10.0.0.5, 10.0.0.2")]);
        assert_eq!(client(ip("127.0.0.1"), &all_trusted, &n, &local()), ip("10.0.0.5"));
        let mut two_lines = headers(&[("x-forwarded-for", "198.51.100.1")]);
        two_lines.append("x-forwarded-for", "198.51.100.2".parse().unwrap());
        assert_eq!(client(ip("127.0.0.1"), &two_lines, &n, &local()), ip("198.51.100.2"));
    }

    #[test]
    fn first_listed_header_present_wins() {
        let n = names(&["X-Real-IP", "X-Forwarded-For"]);
        let h = headers(&[("x-forwarded-for", "198.51.100.1"), ("x-real-ip", "198.51.100.9:4711")]);
        assert_eq!(client(ip("::ffff:127.0.0.1"), &h, &n, &local()), ip("198.51.100.9"));
    }

    #[test]
    fn rfc7239_forwarded() {
        let n = names(&["Forwarded"]);
        let h = headers(&[(
            "forwarded",
            "for=192.0.2.60;proto=http, For=\"[2001:db8:cafe::17]:4711\";by=10.0.0.1",
        )]);
        assert_eq!(client(ip("10.1.1.1"), &h, &n, &local()), ip("2001:db8:cafe::17"));
    }

    #[test]
    fn values_that_are_not_addresses_are_not_trusted() {
        let n = names(&["X-Forwarded-For", "Forwarded"]);
        let h = headers(&[("x-forwarded-for", "unknown, 198.51.100.1")]);
        assert_eq!(client(ip("127.0.0.1"), &h, &n, &local()), ip("127.0.0.1"));
        let f = headers(&[("forwarded", "for=_hidden")]);
        assert_eq!(client(ip("127.0.0.1"), &f, &n, &local()), ip("127.0.0.1"));
    }

    #[test]
    fn address_forms() {
        assert_eq!(address(" 192.0.2.1 "), Some(ip("192.0.2.1")));
        assert_eq!(address("192.0.2.1:80"), Some(ip("192.0.2.1")));
        assert_eq!(address("\"[::1]:80\""), Some(ip("::1")));
        assert_eq!(address("2001:db8::1"), Some(ip("2001:db8::1")));
        assert_eq!(address("example.org"), None);
    }
}
