mod parse;

use std::time::Duration;

use tokio::sync::mpsc;

use crate::aprs::Position;
use crate::chat;
use crate::connection::Connection;
use crate::errors::{Error, Result};
use crate::frame::{self, Observation, OwnNode};

const TIMEOUT: Duration = Duration::from_secs(10);
const RETRY: Duration = Duration::from_secs(30);
const REFRESH: Duration = Duration::from_secs(600);

fn client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .connect_timeout(TIMEOUT)
        .timeout(TIMEOUT)
        .build()
        .map_err(|source| Error::HttpRequest {
            url: String::new(),
            source,
        })
}

async fn getparam(client: &reqwest::Client, base: &str, name: &str) -> Result<String> {
    let url = format!("{base}/getparam/?{name}");
    let wrap = |source| Error::HttpRequest {
        url: url.clone(),
        source,
    };
    let response = client.get(&url).header("X-MC", "1").send().await.map_err(wrap)?;
    let status = response.status();
    if !status.is_success() {
        return Err(Error::HttpStatus {
            url,
            status: status.as_u16(),
        });
    }
    let body = response.bytes().await.map_err(wrap)?;
    parse::getparam(&body, name)
}

fn own_node(call: &str, lat: &str, lon: &str, alt: &str, setgrc: &str) -> Result<OwnNode> {
    let lat: f64 = lat.trim().parse()?;
    let lon: f64 = lon.trim().parse()?;
    let alt_m = alt.trim().parse::<f64>().ok();
    let position = (lat != 0.0 || lon != 0.0).then_some(Position { lat, lon, alt_m });
    Ok(OwnNode {
        call: frame::call(call)?,
        position,
        groups: chat::node_groups(setgrc),
    })
}

async fn read_own_node(client: &reqwest::Client, base: &str) -> Result<OwnNode> {
    let call = getparam(client, base, "setcall").await?;
    let lat = getparam(client, base, "setlat").await?;
    let lon = getparam(client, base, "setlon").await?;
    let alt = getparam(client, base, "setalt").await?;
    let groups = getparam(client, base, "setgrc").await?;
    own_node(&call, &lat, &lon, &alt, &groups)
}

fn base_url(host: &str, port: u16) -> String {
    match host.contains(':') {
        true => format!("http://[{host}]:{port}"),
        false => format!("http://{host}:{port}"),
    }
}

pub(crate) async fn run(host: String, port: u16, out: mpsc::Sender<Observation>, link: Connection) {
    let client = match client() {
        Ok(c) => c,
        Err(e) => {
            tracing::error!("cannot read the own node: {e}");
            return;
        }
    };
    let base = base_url(&host, port);
    while !out.is_closed() {
        let read = read_own_node(&client, &base).await;
        link.set(read.is_ok());
        let delay = match read {
            Ok(own) => {
                tracing::info!("own node is {} at {:?}", own.call, own.position);
                if out.send(Observation::Own(own)).await.is_err() {
                    return;
                }
                REFRESH
            }
            Err(e) => {
                tracing::warn!("cannot read the own node: {e}; retrying in {} s", RETRY.as_secs());
                RETRY
            }
        };
        tokio::time::sleep(delay).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_node_from_parameters() {
        let own = own_node("qa0own-11", "10.234620", "-30.193300", "13", "123;12302;0;0;0;0;").unwrap();
        assert_eq!(own.call, "QA0OWN-11");
        assert_eq!(own.groups, vec!["123", "12302"]);
        assert_eq!(
            own.position,
            Some(Position {
                lat: 10.23462,
                lon: -30.1933,
                alt_m: Some(13.0)
            })
        );
    }

    #[tokio::test]
    async fn request_reaches_the_node_as_http_1_1() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let node = tokio::spawn(async move {
            let (mut s, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 1024];
            let n = s.read(&mut buf).await.unwrap();
            s.write_all(include_bytes!("../../tests/fixtures/getparam_setcall.http"))
                .await
                .unwrap();
            String::from_utf8_lossy(&buf[..n]).into_owned()
        });
        let value = getparam(&client().unwrap(), &base_url("127.0.0.1", port), "setcall")
            .await
            .unwrap();
        assert_eq!(value, "QA0OWN-11");
        let request = node.await.unwrap();
        assert!(request.starts_with("GET /getparam/?setcall HTTP/1.1\r\n"), "{request}");
        assert!(request.to_ascii_lowercase().contains("\r\nx-mc: 1\r\n"), "{request}");
    }

    #[tokio::test]
    async fn error_status_is_an_error() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut s, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 1024];
            let _ = s.read(&mut buf).await.unwrap();
            s.write_all(b"HTTP/1.1 503 Busy\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await
                .unwrap();
        });
        let err = getparam(&client().unwrap(), &base_url("127.0.0.1", port), "setcall")
            .await
            .unwrap_err();
        assert!(matches!(err, Error::HttpStatus { status: 503, .. }), "{err}");
    }

    #[test]
    fn base_urls() {
        assert_eq!(base_url("node.lan", 80), "http://node.lan:80");
        assert_eq!(base_url("::1", 8080), "http://[::1]:8080");
    }

    #[test]
    fn unset_position_and_bad_values() {
        assert_eq!(own_node("QA0OWN-11", "0.0", "0.0", "", "").unwrap().position, None);
        assert!(own_node("QA0OWN-11", "x", "0", "0", "").is_err());
        assert!(own_node("", "1", "1", "0", "").is_err());
    }
}
