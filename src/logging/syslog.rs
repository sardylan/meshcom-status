use std::io::Write;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::time::{Duration, Instant, SystemTime};

use tracing::{Level, Metadata};
use tracing_subscriber::fmt::MakeWriter;

use crate::clock;
use crate::config::{SyslogOutput, SyslogProtocol};
use crate::errors::Result;

const PROGRAM: &str = env!("CARGO_PKG_NAME");
const QUEUE: usize = 1024;
const RETRY: Duration = Duration::from_secs(5);
const TIMEOUT: Duration = Duration::from_secs(2);

pub(super) struct Syslog {
    tx: SyncSender<String>,
    pending: Arc<AtomicUsize>,
    facility: u8,
    host: String,
    pid: u32,
}

pub(super) struct Flush(Arc<AtomicUsize>);

impl Flush {
    pub(super) fn wait(&self, max: Duration) {
        let start = Instant::now();
        while self.0.load(Ordering::Acquire) > 0 && start.elapsed() < max {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

pub(super) struct Line<'a> {
    syslog: &'a Syslog,
    severity: u8,
    buf: Vec<u8>,
}

impl Write for Line<'_> {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.buf.extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Drop for Line<'_> {
    fn drop(&mut self) {
        let text = String::from_utf8_lossy(&self.buf);
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let s = self.syslog;
        let now = clock::rfc3339_micros(clock::unix_micros(SystemTime::now()));
        let line = message(s.facility, self.severity, &now, &s.host, s.pid, text);
        s.pending.fetch_add(1, Ordering::AcqRel);
        if s.tx.try_send(line).is_err() {
            s.pending.fetch_sub(1, Ordering::AcqRel);
        }
    }
}

impl<'a> MakeWriter<'a> for Syslog {
    type Writer = Line<'a>;

    fn make_writer(&'a self) -> Line<'a> {
        Line {
            syslog: self,
            severity: severity(&Level::INFO),
            buf: Vec::new(),
        }
    }

    fn make_writer_for(&'a self, meta: &Metadata<'_>) -> Line<'a> {
        Line {
            syslog: self,
            severity: severity(meta.level()),
            buf: Vec::new(),
        }
    }
}

fn severity(level: &Level) -> u8 {
    match *level {
        Level::ERROR => 3,
        Level::WARN => 4,
        Level::INFO => 6,
        _ => 7,
    }
}

fn message(facility: u8, severity: u8, timestamp: &str, host: &str, pid: u32, text: &str) -> String {
    let priority = u16::from(facility) * 8 + u16::from(severity);
    format!("<{priority}>1 {timestamp} {host} {PROGRAM} {pid} - - {text}")
}

fn octet_counted(message: &str) -> String {
    format!("{} {message}", message.len())
}

fn header_value(raw: &str) -> Option<String> {
    let value = raw.trim();
    let ok = !value.is_empty() && value.len() <= 255 && value.bytes().all(|b| b.is_ascii_graphic());
    ok.then(|| value.to_owned())
}

fn host_name() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname")
        .ok()
        .or_else(|| std::env::var("HOSTNAME").ok())
        .or_else(|| std::env::var("COMPUTERNAME").ok())
        .and_then(|h| header_value(&h))
        .unwrap_or_else(|| "-".to_owned())
}

pub(super) fn start(config: &SyslogOutput) -> Result<(Syslog, Flush)> {
    let (tx, rx) = sync_channel(QUEUE);
    let pending = Arc::new(AtomicUsize::new(0));
    let sender = Sender {
        destination: config.destination.clone(),
        port: config.port,
        protocol: config.protocol,
        udp: None,
        tcp: None,
        last_attempt: None,
    };
    let counter = pending.clone();
    std::thread::Builder::new()
        .name("syslog".into())
        .spawn(move || sender.run(rx, &counter))?;
    let syslog = Syslog {
        tx,
        pending: pending.clone(),
        facility: config.facility.code(),
        host: host_name(),
        pid: std::process::id(),
    };
    Ok((syslog, Flush(pending)))
}

struct Sender {
    destination: String,
    port: u16,
    protocol: SyslogProtocol,
    udp: Option<UdpSocket>,
    tcp: Option<TcpStream>,
    last_attempt: Option<Instant>,
}

impl Sender {
    fn run(mut self, rx: Receiver<String>, pending: &AtomicUsize) {
        for message in rx {
            self.send(&message);
            pending.fetch_sub(1, Ordering::AcqRel);
        }
    }

    fn connected(&self) -> bool {
        self.udp.is_some() || self.tcp.is_some()
    }

    fn resolve(&self) -> Option<SocketAddr> {
        (self.destination.as_str(), self.port)
            .to_socket_addrs()
            .ok()
            .and_then(|mut a| a.next())
    }

    fn connect(&mut self) {
        let due = self.last_attempt.is_none_or(|t| t.elapsed() >= RETRY);
        if self.connected() || !due {
            return;
        }
        self.last_attempt = Some(Instant::now());
        let Some(address) = self.resolve() else {
            return;
        };
        match self.protocol {
            SyslogProtocol::Udp => {
                let local: SocketAddr = if address.is_ipv4() {
                    ([0, 0, 0, 0], 0).into()
                } else {
                    ([0u16; 8], 0).into()
                };
                self.udp = UdpSocket::bind(local).and_then(|s| s.connect(address).map(|()| s)).ok();
            }
            SyslogProtocol::Tcp => {
                self.tcp = TcpStream::connect_timeout(&address, TIMEOUT)
                    .and_then(|s| s.set_write_timeout(Some(TIMEOUT)).map(|()| s))
                    .ok();
            }
        }
    }

    fn send(&mut self, message: &str) {
        self.connect();
        let udp_failed = self
            .udp
            .as_ref()
            .is_some_and(|socket| socket.send(message.as_bytes()).is_err());
        let tcp_failed = self
            .tcp
            .as_mut()
            .is_some_and(|stream| stream.write_all(octet_counted(message).as_bytes()).is_err());
        if udp_failed {
            self.udp = None;
        }
        if tcp_failed {
            self.tcp = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc5424_message() {
        let m = message(3, 6, "2026-11-13T10:15:03.123456Z", "box", 42, "hello");
        assert_eq!(m, "<30>1 2026-11-13T10:15:03.123456Z box meshcom-status 42 - - hello");
        assert!(message(23, 7, "t", "h", 1, "x").starts_with("<191>1 "));
    }

    #[test]
    fn severities() {
        assert_eq!(severity(&Level::ERROR), 3);
        assert_eq!(severity(&Level::WARN), 4);
        assert_eq!(severity(&Level::INFO), 6);
        assert_eq!(severity(&Level::DEBUG), 7);
        assert_eq!(severity(&Level::TRACE), 7);
    }

    #[test]
    fn octet_counting() {
        assert_eq!(octet_counted("<30>1 x"), "7 <30>1 x");
    }

    #[test]
    fn host_names() {
        assert_eq!(header_value(" box\n").as_deref(), Some("box"));
        assert_eq!(header_value("a b"), None);
        assert_eq!(header_value(""), None);
        assert!(!host_name().is_empty());
    }

    #[test]
    fn udp_delivery() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        server.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let config = SyslogOutput {
            output: crate::config::Output {
                enabled: true,
                level: crate::config::LogLevel::Info,
            },
            destination: "127.0.0.1".into(),
            port: server.local_addr().unwrap().port(),
            protocol: SyslogProtocol::Udp,
            facility: crate::config::Facility::DAEMON,
        };
        let (syslog, flush) = start(&config).unwrap();
        {
            let mut line = syslog.make_writer();
            line.write_all(b"hello\n").unwrap();
        }
        flush.wait(Duration::from_secs(5));
        let mut buf = [0u8; 512];
        let n = server.recv(&mut buf).unwrap();
        let got = String::from_utf8_lossy(&buf[..n]);
        assert!(got.starts_with("<30>1 ") && got.ends_with(" - - hello"), "{got}");
    }
}
