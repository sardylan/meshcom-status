use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::connect_info::Connected;
use axum::serve::IncomingStream;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::rustls::crypto::aws_lc_rs;
use tokio_rustls::rustls::pki_types::pem::PemObject;
use tokio_rustls::rustls::pki_types::{CertificateDer, PrivateKeyDer};
use tokio_rustls::server::TlsStream;

use crate::config::HttpsConfig;
use crate::errors::{Error, Result};

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
const QUEUE: usize = 64;

fn certificates(path: &Path) -> Result<Vec<CertificateDer<'static>>> {
    let wrap = |source| Error::Certificate {
        path: path.to_owned(),
        source,
    };
    let certs = CertificateDer::pem_file_iter(path)
        .map_err(wrap)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(wrap)?;
    if certs.is_empty() {
        return Err(Error::Invalid {
            what: "certificate file",
            input: path.display().to_string(),
            reason: "holds no certificate".into(),
        });
    }
    Ok(certs)
}

pub(crate) fn server_config(https: &HttpsConfig) -> Result<Arc<ServerConfig>> {
    let certs = certificates(&https.certificate)?;
    let key = PrivateKeyDer::from_pem_file(&https.private_key).map_err(|source| Error::Certificate {
        path: https.private_key.clone(),
        source,
    })?;
    let mut config = ServerConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(Error::Tls)?
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .map_err(Error::Tls)?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Arc::new(config))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Peer(pub(crate) SocketAddr);

impl Connected<IncomingStream<'_, TcpListener>> for Peer {
    fn connect_info(stream: IncomingStream<'_, TcpListener>) -> Peer {
        Peer(*stream.remote_addr())
    }
}

impl Connected<IncomingStream<'_, TlsListener>> for Peer {
    fn connect_info(stream: IncomingStream<'_, TlsListener>) -> Peer {
        Peer(*stream.remote_addr())
    }
}

pub(crate) struct TlsListener {
    connections: mpsc::Receiver<(TlsStream<TcpStream>, SocketAddr)>,
    local: SocketAddr,
}

impl axum::serve::Listener for TlsListener {
    type Io = TlsStream<TcpStream>;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        match self.connections.recv().await {
            Some(connection) => connection,
            None => std::future::pending().await,
        }
    }

    fn local_addr(&self) -> std::io::Result<SocketAddr> {
        Ok(self.local)
    }
}

async fn handshake(
    acceptor: TlsAcceptor,
    stream: TcpStream,
    peer: SocketAddr,
    out: mpsc::Sender<(TlsStream<TcpStream>, SocketAddr)>,
) {
    match tokio::time::timeout(HANDSHAKE_TIMEOUT, acceptor.accept(stream)).await {
        Ok(Ok(tls)) => {
            let _ = out.send((tls, peer)).await;
        }
        Ok(Err(e)) => tracing::debug!("TLS handshake with {peer} failed: {e}"),
        Err(_) => tracing::debug!("TLS handshake with {peer} timed out"),
    }
}

async fn accept_loop(tcp: TcpListener, acceptor: TlsAcceptor, out: mpsc::Sender<(TlsStream<TcpStream>, SocketAddr)>) {
    loop {
        let accepted = tokio::select! {
            a = tcp.accept() => a,
            () = out.closed() => return,
        };
        match accepted {
            Ok((stream, peer)) => {
                tokio::spawn(handshake(acceptor.clone(), stream, peer, out.clone()));
            }
            Err(e) => {
                tracing::warn!("cannot accept an HTTPS connection: {e}");
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
    }
}

pub(crate) async fn bind(address: SocketAddr, config: Arc<ServerConfig>) -> Result<TlsListener> {
    let tcp = TcpListener::bind(address).await.map_err(|source| Error::Bind {
        address: address.to_string(),
        source,
    })?;
    let local = tcp.local_addr()?;
    let (tx, rx) = mpsc::channel(QUEUE);
    tokio::spawn(accept_loop(tcp, TlsAcceptor::from(config), tx));
    Ok(TlsListener { connections: rx, local })
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::serve::Listener;
    use std::path::PathBuf;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio_rustls::TlsConnector;
    use tokio_rustls::rustls::pki_types::ServerName;
    use tokio_rustls::rustls::{ClientConfig, NamedGroup, RootCertStore};

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/tls")
            .join(name)
    }

    fn https(certificate: &str, private_key: &str) -> HttpsConfig {
        HttpsConfig {
            enabled: true,
            port: 8443,
            redirect: true,
            certificate: fixture(certificate),
            private_key: fixture(private_key),
        }
    }

    #[test]
    fn bad_files_stop_the_start() {
        assert!(server_config(&https("cert.pem", "key.pem")).is_ok());
        assert!(matches!(
            server_config(&https("missing.pem", "key.pem")),
            Err(Error::Certificate { .. })
        ));
        assert!(matches!(
            server_config(&https("key.pem", "key.pem")),
            Err(Error::Invalid { .. })
        ));
        assert!(matches!(
            server_config(&https("cert.pem", "other-key.pem")),
            Err(Error::Tls(_))
        ));
    }

    #[tokio::test]
    async fn handshake_prefers_the_post_quantum_key_exchange() {
        let mut listener = bind(
            "127.0.0.1:0".parse().unwrap(),
            server_config(&https("cert.pem", "key.pem")).unwrap(),
        )
        .await
        .unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut tls, _) = listener.accept().await;
            tls.write_all(b"ok").await.unwrap();
            tls.shutdown().await.unwrap();
        });
        let mut roots = RootCertStore::empty();
        certificates(&fixture("cert.pem"))
            .unwrap()
            .into_iter()
            .for_each(|c| roots.add(c).unwrap());
        let client = ClientConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth();
        let stream = TcpStream::connect(address).await.unwrap();
        let mut tls = TlsConnector::from(Arc::new(client))
            .connect(ServerName::try_from("localhost").unwrap(), stream)
            .await
            .unwrap();
        let (_, connection) = tls.get_ref();
        assert_eq!(
            connection.negotiated_key_exchange_group().map(|g| g.name()),
            Some(NamedGroup::X25519MLKEM768)
        );
        assert_eq!(connection.alpn_protocol(), None);
        let mut body = String::new();
        tls.read_to_string(&mut body).await.unwrap();
        assert_eq!(body, "ok");
        server.await.unwrap();
    }
}
