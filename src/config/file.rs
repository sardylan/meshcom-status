use std::collections::BTreeMap;
use std::fmt::Display;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use serde::{Deserialize, Deserializer};

use super::{BaseMap, Facility, IpNet, LogLevel, Origin, Partial, SyslogProtocol, WebHeader};
use crate::errors::{Error, Result};

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileConfig {
    #[serde(default)]
    log: FileLog,
    #[serde(default)]
    web: FileWeb,
    #[serde(default)]
    node: FileNode,
    #[serde(default)]
    database: FileDatabase,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileLog {
    #[serde(default)]
    stdout: FileStdout,
    #[serde(default)]
    file: FileOutput,
    #[serde(default)]
    syslog: FileSyslog,
    #[serde(default)]
    access: FileAccess,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileStdout {
    enabled: Option<bool>,
    #[serde(default, deserialize_with = "parsed")]
    level: Option<LogLevel>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileOutput {
    enabled: Option<bool>,
    #[serde(default, deserialize_with = "parsed")]
    level: Option<LogLevel>,
    filename: Option<PathBuf>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileSyslog {
    enabled: Option<bool>,
    #[serde(default, deserialize_with = "parsed")]
    level: Option<LogLevel>,
    destination: Option<String>,
    port: Option<u16>,
    #[serde(default, deserialize_with = "parsed")]
    protocol: Option<SyslogProtocol>,
    #[serde(default, deserialize_with = "parsed")]
    facility: Option<Facility>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileAccess {
    enabled: Option<bool>,
    #[serde(default, deserialize_with = "parsed")]
    level: Option<LogLevel>,
    filename: Option<PathBuf>,
    real_ip_headers: Option<Vec<String>>,
    #[serde(default, deserialize_with = "parsed_list")]
    trusted_proxies: Option<Vec<IpNet>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileWeb {
    listen_address: Option<SocketAddr>,
    api_prefix: Option<String>,
    base_maps: Option<Vec<BaseMap>>,
    #[serde(default)]
    https: FileHttps,
    headers: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileHttps {
    enabled: Option<bool>,
    port: Option<u16>,
    redirect: Option<bool>,
    certificate: Option<PathBuf>,
    private_key: Option<PathBuf>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileNode {
    host: Option<String>,
    http_port: Option<u16>,
    console_enabled: Option<bool>,
    console_port: Option<u16>,
    kiss_enabled: Option<bool>,
    kiss_port: Option<u16>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileDatabase {
    url: Option<String>,
}

fn parsed<'de, D, T>(d: D) -> std::result::Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: FromStr<Err: Display>,
{
    Option::<String>::deserialize(d)?
        .map(|s| s.parse::<T>().map_err(serde::de::Error::custom))
        .transpose()
}

fn parsed_list<'de, D, T>(d: D) -> std::result::Result<Option<Vec<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: FromStr<Err: Display>,
{
    Option::<Vec<String>>::deserialize(d)?
        .map(|v| {
            v.iter()
                .map(|s| s.parse::<T>().map_err(serde::de::Error::custom))
                .collect()
        })
        .transpose()
}

fn tag<T>(value: Option<T>) -> Option<(T, Origin)> {
    value.map(|v| (v, Origin::File))
}

pub(super) fn parse(path: &Path, text: &str) -> Result<Partial> {
    let f: FileConfig = toml::from_str(text).map_err(|source| Error::ConfigParse {
        path: path.to_owned(),
        source: Box::new(source),
    })?;
    let headers = f
        .web
        .headers
        .map(|h| h.into_iter().map(|(name, value)| WebHeader { name, value }).collect());
    Ok(Partial {
        log_stdout_enabled: tag(f.log.stdout.enabled),
        log_stdout_level: tag(f.log.stdout.level),
        log_file_enabled: tag(f.log.file.enabled),
        log_file_level: tag(f.log.file.level),
        log_file_filename: tag(f.log.file.filename),
        log_syslog_enabled: tag(f.log.syslog.enabled),
        log_syslog_level: tag(f.log.syslog.level),
        log_syslog_destination: tag(f.log.syslog.destination),
        log_syslog_port: tag(f.log.syslog.port),
        log_syslog_protocol: tag(f.log.syslog.protocol),
        log_syslog_facility: tag(f.log.syslog.facility),
        log_access_enabled: tag(f.log.access.enabled),
        log_access_level: tag(f.log.access.level),
        log_access_filename: tag(f.log.access.filename),
        log_access_real_ip_headers: tag(f.log.access.real_ip_headers),
        log_access_trusted_proxies: tag(f.log.access.trusted_proxies),
        web_listen_address: tag(f.web.listen_address),
        web_api_prefix: tag(f.web.api_prefix),
        web_base_maps: tag(f.web.base_maps),
        web_https_enabled: tag(f.web.https.enabled),
        web_https_port: tag(f.web.https.port),
        web_https_redirect: tag(f.web.https.redirect),
        web_https_certificate: tag(f.web.https.certificate),
        web_https_private_key: tag(f.web.https.private_key),
        web_headers: tag(headers),
        node_host: tag(f.node.host),
        node_http_port: tag(f.node.http_port),
        node_console_enabled: tag(f.node.console_enabled),
        node_console_port: tag(f.node.console_port),
        node_kiss_enabled: tag(f.node.kiss_enabled),
        node_kiss_port: tag(f.node.kiss_port),
        database_url: tag(f.database.url),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(text: &str) -> Result<Partial> {
        parse(Path::new("t.toml"), text)
    }

    #[test]
    fn empty_file_sets_nothing() {
        assert_eq!(p("").unwrap(), Partial::default());
    }

    #[test]
    fn values_are_tagged_as_file() {
        let layer = p("[log.file]\nlevel = \"Debug\"\n[node]\nhost = \"h\"\nkiss_enabled = true\n").unwrap();
        assert_eq!(layer.log_file_level, Some((LogLevel::Debug, Origin::File)));
        assert_eq!(layer.node_host, Some(("h".into(), Origin::File)));
        assert_eq!(layer.node_kiss_enabled, Some((true, Origin::File)));
    }

    #[test]
    fn base_maps_as_array_of_tables() {
        let layer =
            p("[[web.base_maps]]\nname = \"A\"\nurl = \"https://a/{z}/{x}/{y}\"\nattribution = \"x\"\n").unwrap();
        let (maps, origin) = layer.web_base_maps.unwrap();
        assert_eq!((maps.len(), maps[0].max_zoom, origin), (1, 19, Origin::File));
        assert!(p("[[web.base_maps]]\nname = \"A\"\nurl = \"u\"\nattribution = \"x\"\nzoom = 3\n").is_err());
    }

    #[test]
    fn log_and_web_tables() {
        let layer = p(concat!(
            "[log.syslog]\nenabled = true\nprotocol = \"tcp\"\nfacility = \"local1\"\n",
            "[log.access]\nreal_ip_headers = [\"X-Real-IP\"]\ntrusted_proxies = [\"10.0.0.0/8\"]\n",
            "[web.https]\nenabled = true\nport = 9443\n",
            "[web.headers]\n\"X-Frame-Options\" = \"DENY\"\n",
        ))
        .unwrap();
        assert_eq!(layer.log_syslog_protocol, Some((SyslogProtocol::Tcp, Origin::File)));
        assert_eq!(layer.log_syslog_facility.unwrap().0.code(), 17);
        assert_eq!(
            layer.log_access_real_ip_headers.unwrap().0,
            vec!["X-Real-IP".to_owned()]
        );
        assert_eq!(layer.log_access_trusted_proxies.unwrap().0.len(), 1);
        assert_eq!(layer.web_https_port, Some((9443, Origin::File)));
        assert_eq!(layer.web_headers.unwrap().0[0].to_string(), "X-Frame-Options: DENY");
    }

    #[test]
    fn unknown_keys_are_refused() {
        assert!(p("[node]\nhots = \"h\"\n").is_err());
        assert!(p("[nodes]\n").is_err());
    }

    #[test]
    fn bad_values_are_refused() {
        assert!(p("[log.stdout]\nlevel = \"warning\"\n").is_err());
        assert!(p("[log]\nlevel = \"info\"\n").is_err());
        assert!(p("[log.stdout]\nfilename = \"x\"\n").is_err());
        assert!(p("[log.syslog]\nfacility = \"local9\"\n").is_err());
        assert!(p("[log.access]\ntrusted_proxies = [\"10.0.0.0/40\"]\n").is_err());
        assert!(p("[node]\nhttp_port = 70000\n").is_err());
        assert!(p("[web]\nlisten_address = \"nope\"\n").is_err());
    }
}
