use std::fmt;
use std::net::IpAddr;
use std::str::FromStr;

use axum::http::{HeaderName, HeaderValue};

use crate::errors::{Error, Result};

fn invalid(what: &'static str, input: &str, reason: &str) -> Error {
    Error::Invalid {
        what,
        input: input.to_owned(),
        reason: reason.to_owned(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LogLevel {
    Off,
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

impl FromStr for LogLevel {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        match s.to_ascii_lowercase().as_str() {
            "off" => Ok(LogLevel::Off),
            "error" => Ok(LogLevel::Error),
            "warn" => Ok(LogLevel::Warn),
            "info" => Ok(LogLevel::Info),
            "debug" => Ok(LogLevel::Debug),
            "trace" => Ok(LogLevel::Trace),
            _ => Err(invalid(
                "log level",
                s,
                "expected off, error, warn, info, debug or trace",
            )),
        }
    }
}

impl fmt::Display for LogLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            LogLevel::Off => "off",
            LogLevel::Error => "error",
            LogLevel::Warn => "warn",
            LogLevel::Info => "info",
            LogLevel::Debug => "debug",
            LogLevel::Trace => "trace",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SyslogProtocol {
    Udp,
    Tcp,
}

impl FromStr for SyslogProtocol {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        match s.to_ascii_lowercase().as_str() {
            "udp" => Ok(SyslogProtocol::Udp),
            "tcp" => Ok(SyslogProtocol::Tcp),
            _ => Err(invalid("syslog protocol", s, "expected udp or tcp")),
        }
    }
}

impl fmt::Display for SyslogProtocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            SyslogProtocol::Udp => "udp",
            SyslogProtocol::Tcp => "tcp",
        })
    }
}

const FACILITIES: [(&str, u8); 12] = [
    ("kern", 0),
    ("user", 1),
    ("mail", 2),
    ("daemon", 3),
    ("auth", 4),
    ("syslog", 5),
    ("lpr", 6),
    ("news", 7),
    ("uucp", 8),
    ("cron", 9),
    ("authpriv", 10),
    ("ftp", 11),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Facility(u8);

impl Facility {
    pub(crate) const DAEMON: Facility = Facility(3);

    pub(crate) fn code(self) -> u8 {
        self.0
    }
}

impl FromStr for Facility {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        let name = s.to_ascii_lowercase();
        let local = name
            .strip_prefix("local")
            .and_then(|n| n.parse::<u8>().ok())
            .filter(|n| *n <= 7 && name.len() == 6)
            .map(|n| 16 + n);
        FACILITIES
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, c)| *c)
            .or(local)
            .map(Facility)
            .ok_or_else(|| {
                invalid(
                    "syslog facility",
                    s,
                    "expected kern, user, mail, daemon, auth, syslog, lpr, news, uucp, cron, authpriv, ftp or local0 to local7",
                )
            })
    }
}

impl fmt::Display for Facility {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match FACILITIES.iter().find(|(_, c)| *c == self.0) {
            Some((name, _)) => f.write_str(name),
            None => write!(f, "local{}", self.0 - 16),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct IpNet {
    addr: IpAddr,
    prefix: u8,
}

impl IpNet {
    pub(crate) fn contains(&self, ip: IpAddr) -> bool {
        match (self.addr.to_canonical(), ip.to_canonical()) {
            (IpAddr::V4(net), IpAddr::V4(ip)) => {
                let mask = u32::MAX.checked_shl(32 - u32::from(self.prefix)).unwrap_or(0);
                u32::from(net) & mask == u32::from(ip) & mask
            }
            (IpAddr::V6(net), IpAddr::V6(ip)) => {
                let mask = u128::MAX.checked_shl(128 - u32::from(self.prefix)).unwrap_or(0);
                u128::from(net) & mask == u128::from(ip) & mask
            }
            _ => false,
        }
    }
}

impl FromStr for IpNet {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        let bad = || invalid("address or CIDR block", s, "expected an IP address or address/prefix");
        let (addr, prefix) = s.trim().split_once('/').map_or((s.trim(), None), |(a, p)| (a, Some(p)));
        let addr: IpAddr = addr.parse().map_err(|_| bad())?;
        let max = if addr.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            None => max,
            Some(p) => p.parse::<u8>().ok().filter(|p| *p <= max).ok_or_else(bad)?,
        };
        let prefix = match addr {
            IpAddr::V6(v6) if v6.to_ipv4_mapped().is_some() && prefix >= 96 => prefix - 96,
            _ => prefix,
        };
        Ok(IpNet {
            addr: addr.to_canonical(),
            prefix,
        })
    }
}

impl fmt::Display for IpNet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.addr, self.prefix)
    }
}

const FRAMING_HEADERS: [&str; 10] = [
    "connection",
    "content-encoding",
    "content-length",
    "content-type",
    "keep-alive",
    "location",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WebHeader {
    pub(crate) name: String,
    pub(crate) value: String,
}

impl WebHeader {
    pub(crate) fn check(&self) -> std::result::Result<(HeaderName, HeaderValue), &'static str> {
        let name = HeaderName::from_bytes(self.name.as_bytes()).map_err(|_| "not a valid header name")?;
        let value = HeaderValue::from_str(&self.value).map_err(|_| "not a valid header value")?;
        if FRAMING_HEADERS.contains(&name.as_str()) {
            return Err("this header frames the answer and cannot be set");
        }
        Ok((name, value))
    }
}

impl FromStr for WebHeader {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        let (name, value) = s
            .split_once(':')
            .ok_or_else(|| invalid("response header", s, "expected \"Name: value\""))?;
        Ok(WebHeader {
            name: name.trim().to_owned(),
            value: value.trim().to_owned(),
        })
    }
}

impl fmt::Display for WebHeader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.name, self.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_level_names() {
        assert_eq!("WARN".parse::<LogLevel>().unwrap(), LogLevel::Warn);
        assert_eq!("Info".parse::<LogLevel>().unwrap(), LogLevel::Info);
        assert!("warning".parse::<LogLevel>().is_err());
        assert!("3".parse::<LogLevel>().is_err());
        assert_eq!(LogLevel::Warn.to_string(), "warn");
    }

    #[test]
    fn protocols_and_facilities() {
        assert_eq!("TCP".parse::<SyslogProtocol>().unwrap(), SyslogProtocol::Tcp);
        assert!("tls".parse::<SyslogProtocol>().is_err());
        assert_eq!("daemon".parse::<Facility>().unwrap(), Facility::DAEMON);
        assert_eq!("Local7".parse::<Facility>().unwrap().code(), 23);
        assert_eq!("local0".parse::<Facility>().unwrap().to_string(), "local0");
        assert_eq!("authpriv".parse::<Facility>().unwrap().to_string(), "authpriv");
        ["local8", "local", "local01", "x"]
            .iter()
            .for_each(|s| assert!(s.parse::<Facility>().is_err(), "{s}"));
    }

    #[test]
    fn networks() {
        let net = |s: &str| s.parse::<IpNet>().unwrap();
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        assert!(net("127.0.0.1/32").contains(ip("127.0.0.1")));
        assert!(!net("127.0.0.1/32").contains(ip("127.0.0.2")));
        assert!(net("10.0.0.0/8").contains(ip("10.200.1.1")));
        assert!(net("10.0.0.0/8").contains(ip("::ffff:10.1.2.3")));
        assert!(net("::ffff:10.0.0.0/104").contains(ip("10.1.2.3")));
        assert!(net("0.0.0.0/0").contains(ip("192.0.2.1")));
        assert!(!net("0.0.0.0/0").contains(ip("2001:db8::1")));
        assert!(net("::1/128").contains(ip("::1")));
        assert!(net("2001:db8::/32").contains(ip("2001:db8:1::5")));
        assert_eq!(net("192.0.2.7").to_string(), "192.0.2.7/32");
        ["10.0.0.0/33", "x/8", "", "::/129"]
            .iter()
            .for_each(|s| assert!(s.parse::<IpNet>().is_err(), "{s}"));
    }

    #[test]
    fn web_headers() {
        let h: WebHeader = "X-Frame-Options: DENY".parse().unwrap();
        assert_eq!((h.name.as_str(), h.value.as_str()), ("X-Frame-Options", "DENY"));
        assert!(h.check().is_ok());
        assert!("nope".parse::<WebHeader>().is_err());
        assert!("Content-Length: 3".parse::<WebHeader>().unwrap().check().is_err());
        assert!("Bad Name: x".parse::<WebHeader>().unwrap().check().is_err());
        assert!(
            WebHeader {
                name: "X".into(),
                value: "a\nb".into()
            }
            .check()
            .is_err()
        );
    }
}
