mod cli;
mod file;
mod render;
mod values;

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use serde::{Deserialize, Serialize};

pub(crate) use cli::{CliInput, read_cli};
pub(crate) use values::{Facility, IpNet, LogLevel, SyslogProtocol, WebHeader};

use crate::errors::{Error, Result};

const DEFAULT_CONFIG_PATH: &str = "meshcom-status.toml";
const PROGRAM: &str = env!("CARGO_PKG_NAME");
const DEFAULT_LOG_LEVEL: LogLevel = LogLevel::Info;
const DEFAULT_SYSLOG_DESTINATION: &str = "localhost";
const DEFAULT_SYSLOG_PORT: u16 = 514;
const DEFAULT_HTTPS_PORT: u16 = 8443;
const DEFAULT_CERTIFICATE: &str = "fullchain.pem";
const DEFAULT_PRIVATE_KEY: &str = "privkey.pem";
const DEFAULT_API_PREFIX: &str = "/api";
const DEFAULT_HTTP_PORT: u16 = 80;
const DEFAULT_CONSOLE_ENABLED: bool = true;
const DEFAULT_CONSOLE_PORT: u16 = 2323;
const DEFAULT_KISS_ENABLED: bool = false;
const DEFAULT_KISS_PORT: u16 = 8001;
const DEFAULT_DATABASE_URL: &str = "postgres://meshcom:meshcom@localhost:5432/meshcom";

fn default_max_zoom() -> u8 {
    19
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BaseMap {
    pub(crate) name: String,
    pub(crate) url: String,
    pub(crate) attribution: String,
    #[serde(default = "default_max_zoom")]
    pub(crate) max_zoom: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BaseMaps(pub(crate) Vec<BaseMap>);

impl FromStr for BaseMaps {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        Ok(BaseMaps(serde_json::from_str(s)?))
    }
}

fn default_base_maps() -> Vec<BaseMap> {
    let map = |name: &str, url: &str, attribution: &str, max_zoom: u8| BaseMap {
        name: name.into(),
        url: url.into(),
        attribution: attribution.into(),
        max_zoom,
    };
    vec![
        map(
            "OpenStreetMap",
            "https://tile.openstreetmap.org/{z}/{x}/{y}.png",
            "© OpenStreetMap contributors",
            19,
        ),
        map(
            "OpenTopoMap",
            "https://tile.opentopomap.org/{z}/{x}/{y}.png",
            "Map data © OpenStreetMap contributors, SRTM · Style © OpenTopoMap (CC-BY-SA)",
            17,
        ),
        map(
            "Esri World Imagery",
            "https://server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/{z}/{y}/{x}",
            "Tiles © Esri — Source: Esri, Maxar, Earthstar Geographics, and the GIS User Community",
            19,
        ),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origin {
    CommandLine,
    Environment,
    File,
    Default,
}

impl Origin {
    fn name(self) -> &'static str {
        match self {
            Origin::CommandLine => "command line",
            Origin::Environment => "environment",
            Origin::File => "configuration file",
            Origin::Default => "default",
        }
    }
}

macro_rules! partial {
    ($($field:ident: $ty:ty),* $(,)?) => {
        #[derive(Debug, Default, Clone, PartialEq)]
        pub(crate) struct Partial {
            $(pub(crate) $field: Option<($ty, Origin)>,)*
        }

        impl Partial {
            fn or(self, lower: Partial) -> Partial {
                Partial {
                    $($field: self.$field.or(lower.$field),)*
                }
            }
        }
    };
}

partial! {
    log_stdout_enabled: bool,
    log_stdout_level: LogLevel,
    log_file_enabled: bool,
    log_file_level: LogLevel,
    log_file_filename: PathBuf,
    log_syslog_enabled: bool,
    log_syslog_level: LogLevel,
    log_syslog_destination: String,
    log_syslog_port: u16,
    log_syslog_protocol: SyslogProtocol,
    log_syslog_facility: Facility,
    log_access_enabled: bool,
    log_access_level: LogLevel,
    log_access_filename: PathBuf,
    log_access_real_ip_headers: Vec<String>,
    log_access_trusted_proxies: Vec<IpNet>,
    web_listen_address: SocketAddr,
    web_api_prefix: String,
    web_base_maps: Vec<BaseMap>,
    web_https_enabled: bool,
    web_https_port: u16,
    web_https_redirect: bool,
    web_https_certificate: PathBuf,
    web_https_private_key: PathBuf,
    web_headers: Vec<WebHeader>,
    node_host: String,
    node_http_port: u16,
    node_console_enabled: bool,
    node_console_port: u16,
    node_kiss_enabled: bool,
    node_kiss_port: u16,
    database_url: String,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Output {
    pub(crate) enabled: bool,
    pub(crate) level: LogLevel,
}

impl Output {
    pub(crate) fn active(&self) -> bool {
        self.enabled && self.level != LogLevel::Off
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FileOutput {
    pub(crate) output: Output,
    pub(crate) filename: PathBuf,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SyslogOutput {
    pub(crate) output: Output,
    pub(crate) destination: String,
    pub(crate) port: u16,
    pub(crate) protocol: SyslogProtocol,
    pub(crate) facility: Facility,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AccessOutput {
    pub(crate) output: Output,
    pub(crate) filename: PathBuf,
    pub(crate) real_ip_headers: Vec<String>,
    pub(crate) trusted_proxies: Vec<IpNet>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LogConfig {
    pub(crate) stdout: Output,
    pub(crate) file: FileOutput,
    pub(crate) syslog: SyslogOutput,
    pub(crate) access: AccessOutput,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HttpsConfig {
    pub(crate) enabled: bool,
    pub(crate) port: u16,
    pub(crate) redirect: bool,
    pub(crate) certificate: PathBuf,
    pub(crate) private_key: PathBuf,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WebConfig {
    pub(crate) listen_address: SocketAddr,
    pub(crate) api_prefix: String,
    pub(crate) base_maps: Vec<BaseMap>,
    pub(crate) https: HttpsConfig,
    pub(crate) headers: Vec<WebHeader>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct NodeConfig {
    pub(crate) host: Option<String>,
    pub(crate) http_port: u16,
    pub(crate) console_enabled: bool,
    pub(crate) console_port: u16,
    pub(crate) kiss_enabled: bool,
    pub(crate) kiss_port: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DatabaseConfig {
    pub(crate) url: String,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Config {
    pub(crate) config_path: PathBuf,
    pub(crate) log: LogConfig,
    pub(crate) web: WebConfig,
    pub(crate) node: NodeConfig,
    pub(crate) database: DatabaseConfig,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Action {
    Run,
    SaveThenRun,
    DumpThenExit,
    Import(PathBuf),
    MigrateThenExit,
}

fn default_listen_address() -> SocketAddr {
    SocketAddr::from(([0, 0, 0, 0], 8080))
}

fn default_log_filename() -> PathBuf {
    PathBuf::from(format!("{PROGRAM}.log"))
}

fn access_filename_next_to(log_file: &Path) -> PathBuf {
    log_file.with_file_name(format!("{PROGRAM}-access.log"))
}

fn default_real_ip_headers() -> Vec<String> {
    vec!["X-Forwarded-For".to_owned()]
}

fn default_trusted_proxies() -> Vec<IpNet> {
    ["127.0.0.1/32", "::1/128"]
        .iter()
        .filter_map(|s| s.parse().ok())
        .collect()
}

#[cfg(test)]
fn deb_layer() -> Partial {
    let d = |v| Some((v, Origin::File));
    Partial {
        log_stdout_enabled: d(false),
        log_file_level: Some((LogLevel::Warn, Origin::File)),
        log_file_filename: Some((PathBuf::from(format!("/var/log/{PROGRAM}/{PROGRAM}.log")), Origin::File)),
        log_access_filename: Some((
            PathBuf::from(format!("/var/log/{PROGRAM}/{PROGRAM}-access.log")),
            Origin::File,
        )),
        ..Partial::default()
    }
}

#[cfg(test)]
fn defaults_text() -> Vec<(&'static str, String)> {
    vec![
        ("config", DEFAULT_CONFIG_PATH.to_owned()),
        ("log_stdout_enabled", "true".to_owned()),
        ("log_stdout_level", DEFAULT_LOG_LEVEL.to_string()),
        ("log_file_enabled", "true".to_owned()),
        ("log_file_level", DEFAULT_LOG_LEVEL.to_string()),
        ("log_file_filename", default_log_filename().display().to_string()),
        ("log_syslog_enabled", "false".to_owned()),
        ("log_syslog_level", DEFAULT_LOG_LEVEL.to_string()),
        ("log_syslog_destination", DEFAULT_SYSLOG_DESTINATION.to_owned()),
        ("log_syslog_port", DEFAULT_SYSLOG_PORT.to_string()),
        ("log_syslog_protocol", SyslogProtocol::Udp.to_string()),
        ("log_syslog_facility", Facility::DAEMON.to_string()),
        ("log_access_enabled", "true".to_owned()),
        ("log_access_level", DEFAULT_LOG_LEVEL.to_string()),
        (
            "log_access_filename",
            format!("{PROGRAM}-access.log in the folder of the log file"),
        ),
        ("log_access_real_ip_headers", default_real_ip_headers().join(",")),
        (
            "log_access_trusted_proxies",
            default_trusted_proxies()
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(","),
        ),
        ("web_listen_address", default_listen_address().to_string()),
        ("web_api_prefix", DEFAULT_API_PREFIX.to_owned()),
        ("web_https_enabled", "false".to_owned()),
        ("web_https_port", DEFAULT_HTTPS_PORT.to_string()),
        ("web_https_redirect", "true".to_owned()),
        ("web_https_certificate", DEFAULT_CERTIFICATE.to_owned()),
        ("web_https_private_key", DEFAULT_PRIVATE_KEY.to_owned()),
        ("web_header", "none".to_owned()),
        (
            "web_base_maps",
            default_base_maps()
                .iter()
                .map(|b| b.name.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        ),
        ("node_host", "unset".to_owned()),
        ("node_http_port", DEFAULT_HTTP_PORT.to_string()),
        ("node_console_enabled", DEFAULT_CONSOLE_ENABLED.to_string()),
        ("node_console_port", DEFAULT_CONSOLE_PORT.to_string()),
        ("node_kiss_enabled", DEFAULT_KISS_ENABLED.to_string()),
        ("node_kiss_port", DEFAULT_KISS_PORT.to_string()),
        ("database_url", DEFAULT_DATABASE_URL.to_owned()),
    ]
}

fn invalid(setting: &'static str, origin: Origin, input: impl ToString, reason: &str) -> Error {
    Error::ConfigInvalid {
        setting,
        origin: origin.name(),
        input: input.to_string(),
        reason: reason.to_owned(),
    }
}

fn with_default<T>(value: Option<(T, Origin)>, default: T) -> (T, Origin) {
    value.unwrap_or((default, Origin::Default))
}

fn check_api_prefix((prefix, origin): (String, Origin)) -> Result<String> {
    let well_formed = prefix.len() > 1
        && prefix.starts_with('/')
        && !prefix.ends_with('/')
        && !prefix.contains("//")
        && prefix.chars().all(|c| c.is_ascii_alphanumeric() || "/-_.".contains(c));
    if well_formed {
        Ok(prefix)
    } else {
        Err(invalid(
            "web.api_prefix",
            origin,
            prefix,
            "must start with \"/\", not end with \"/\" and use only letters, digits, \"-\", \"_\", \".\"",
        ))
    }
}

fn check_base_maps((maps, origin): (Vec<BaseMap>, Origin)) -> Result<Vec<BaseMap>> {
    let bad = |input: &str, reason: &str| Err(invalid("web.base_maps", origin, input, reason));
    if maps.is_empty() {
        return bad("[]", "at least one base map is needed");
    }
    for (i, b) in maps.iter().enumerate() {
        if b.name.trim().is_empty() {
            return bad(&b.url, "every base map needs a name");
        }
        if maps[..i].iter().any(|o| o.name == b.name) {
            return bad(&b.name, "base map names must be unique");
        }
        let http = b.url.starts_with("https://") || b.url.starts_with("http://");
        if !http || !["{z}", "{x}", "{y}"].iter().all(|p| b.url.contains(p)) {
            return bad(&b.url, "the URL must be http(s) and contain {z}, {x} and {y}");
        }
        if !(1..=24).contains(&b.max_zoom) {
            return bad(&b.max_zoom.to_string(), "max_zoom must be between 1 and 24");
        }
    }
    Ok(maps)
}

fn check_host(value: Option<(String, Origin)>) -> Result<Option<String>> {
    value
        .map(|(host, origin)| {
            let ok = !host.is_empty() && host.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c));
            if ok {
                Ok(host)
            } else {
                Err(invalid(
                    "node.host",
                    origin,
                    host,
                    "must be a host name or an IPv4 address",
                ))
            }
        })
        .transpose()
}

fn check_destination((host, origin): (String, Origin)) -> Result<String> {
    let ok = !host.is_empty() && host.chars().all(|c| c.is_ascii_alphanumeric() || ".-_:".contains(c));
    if ok {
        Ok(host)
    } else {
        Err(invalid(
            "log.syslog.destination",
            origin,
            host,
            "must be a host name or an IP address",
        ))
    }
}

fn check_filename(setting: &'static str, (path, origin): (PathBuf, Origin)) -> Result<PathBuf> {
    if path.as_os_str().is_empty() || path.file_name().is_none() {
        Err(invalid(setting, origin, path.display(), "must be the path of a file"))
    } else {
        Ok(path)
    }
}

fn check_header_names((names, origin): (Vec<String>, Origin)) -> Result<Vec<String>> {
    let names: Vec<String> = names
        .into_iter()
        .filter(|n| !n.trim().is_empty() && !n.trim().eq_ignore_ascii_case("none"))
        .collect();
    match names
        .iter()
        .find(|n| axum::http::HeaderName::from_bytes(n.trim().as_bytes()).is_err())
    {
        Some(bad) => Err(invalid(
            "log.access.real_ip_headers",
            origin,
            bad,
            "not a valid header name",
        )),
        None => Ok(names.into_iter().map(|n| n.trim().to_owned()).collect()),
    }
}

fn check_headers((headers, origin): (Vec<WebHeader>, Origin)) -> Result<Vec<WebHeader>> {
    headers.iter().enumerate().try_for_each(|(i, h)| {
        h.check()
            .map_err(|reason| invalid("web.headers", origin, h, reason))
            .and_then(|_| {
                if headers[..i].iter().any(|o| o.name.eq_ignore_ascii_case(&h.name)) {
                    Err(invalid("web.headers", origin, h, "each header may be given once"))
                } else {
                    Ok(())
                }
            })
    })?;
    Ok(headers)
}

fn check_https_port(listen: SocketAddr, value: (u16, Origin)) -> Result<u16> {
    let port = check_port("web.https.port", value)?;
    if port == listen.port() {
        Err(invalid(
            "web.https.port",
            value.1,
            port,
            "must differ from the port of web.listen_address",
        ))
    } else {
        Ok(port)
    }
}

fn check_port(setting: &'static str, (port, origin): (u16, Origin)) -> Result<u16> {
    if port == 0 {
        Err(invalid(setting, origin, port, "must be between 1 and 65535"))
    } else {
        Ok(port)
    }
}

fn check_database_url((url, origin): (String, Origin)) -> Result<String> {
    if url.starts_with("postgres://") || url.starts_with("postgresql://") {
        Ok(url)
    } else {
        Err(invalid(
            "database.url",
            origin,
            crate::store::redact(&url),
            "must start with postgres:// or postgresql://",
        ))
    }
}

fn output(enabled: Option<(bool, Origin)>, default: bool, level: Option<(LogLevel, Origin)>) -> Output {
    Output {
        enabled: with_default(enabled, default).0,
        level: with_default(level, DEFAULT_LOG_LEVEL).0,
    }
}

fn build_log(p: &Partial) -> Result<LogConfig> {
    let file_name = check_filename(
        "log.file.filename",
        with_default(p.log_file_filename.clone(), default_log_filename()),
    )?;
    let access_default = access_filename_next_to(&file_name);
    Ok(LogConfig {
        stdout: output(p.log_stdout_enabled, true, p.log_stdout_level),
        file: FileOutput {
            output: output(p.log_file_enabled, true, p.log_file_level),
            filename: file_name,
        },
        syslog: SyslogOutput {
            output: output(p.log_syslog_enabled, false, p.log_syslog_level),
            destination: check_destination(with_default(
                p.log_syslog_destination.clone(),
                DEFAULT_SYSLOG_DESTINATION.to_owned(),
            ))?,
            port: check_port("log.syslog.port", with_default(p.log_syslog_port, DEFAULT_SYSLOG_PORT))?,
            protocol: with_default(p.log_syslog_protocol, SyslogProtocol::Udp).0,
            facility: with_default(p.log_syslog_facility, Facility::DAEMON).0,
        },
        access: AccessOutput {
            output: output(p.log_access_enabled, true, p.log_access_level),
            filename: check_filename(
                "log.access.filename",
                with_default(p.log_access_filename.clone(), access_default),
            )?,
            real_ip_headers: check_header_names(with_default(
                p.log_access_real_ip_headers.clone(),
                default_real_ip_headers(),
            ))?,
            trusted_proxies: with_default(p.log_access_trusted_proxies.clone(), default_trusted_proxies()).0,
        },
    })
}

fn build_web(p: &Partial) -> Result<WebConfig> {
    let listen_address = with_default(p.web_listen_address, default_listen_address()).0;
    Ok(WebConfig {
        listen_address,
        api_prefix: check_api_prefix(with_default(p.web_api_prefix.clone(), DEFAULT_API_PREFIX.to_owned()))?,
        base_maps: check_base_maps(with_default(p.web_base_maps.clone(), default_base_maps()))?,
        https: HttpsConfig {
            enabled: with_default(p.web_https_enabled, false).0,
            port: check_https_port(listen_address, with_default(p.web_https_port, DEFAULT_HTTPS_PORT))?,
            redirect: with_default(p.web_https_redirect, true).0,
            certificate: check_filename(
                "web.https.certificate",
                with_default(p.web_https_certificate.clone(), PathBuf::from(DEFAULT_CERTIFICATE)),
            )?,
            private_key: check_filename(
                "web.https.private_key",
                with_default(p.web_https_private_key.clone(), PathBuf::from(DEFAULT_PRIVATE_KEY)),
            )?,
        },
        headers: check_headers(with_default(p.web_headers.clone(), vec![]))?,
    })
}

fn build(config_path: PathBuf, p: Partial) -> Result<Config> {
    Ok(Config {
        config_path,
        log: build_log(&p)?,
        web: build_web(&p)?,
        node: NodeConfig {
            host: check_host(p.node_host)?,
            http_port: check_port("node.http_port", with_default(p.node_http_port, DEFAULT_HTTP_PORT))?,
            console_enabled: with_default(p.node_console_enabled, DEFAULT_CONSOLE_ENABLED).0,
            console_port: check_port(
                "node.console_port",
                with_default(p.node_console_port, DEFAULT_CONSOLE_PORT),
            )?,
            kiss_enabled: with_default(p.node_kiss_enabled, DEFAULT_KISS_ENABLED).0,
            kiss_port: check_port("node.kiss_port", with_default(p.node_kiss_port, DEFAULT_KISS_PORT))?,
        },
        database: DatabaseConfig {
            url: check_database_url(with_default(p.database_url, DEFAULT_DATABASE_URL.to_owned()))?,
        },
    })
}

fn config_path(cli: &CliInput) -> PathBuf {
    cli.config_path()
        .map(|(p, _)| p)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_CONFIG_PATH))
}

fn resolve_from(cli_layer: Partial, path: PathBuf, file_text: Option<&str>) -> Result<(Config, Vec<String>)> {
    let (file_layer, notes) = match file_text {
        Some(text) => (
            file::parse(&path, text)?,
            vec![format!("configuration file {} loaded", path.display())],
        ),
        None => (
            Partial::default(),
            vec![format!(
                "configuration file {} not found, using defaults",
                path.display()
            )],
        ),
    };
    build(path, cli_layer.or(file_layer)).map(|config| (config, notes))
}

fn read_file(path: &Path) -> Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(Error::ConfigRead {
            path: path.to_owned(),
            source,
        }),
    }
}

pub(crate) fn resolve(cli: &CliInput) -> Result<(Config, Vec<String>)> {
    let path = config_path(cli);
    let text = read_file(&path)?;
    resolve_from(cli.layer(), path, text.as_deref())
}

pub(crate) fn action(cli: &CliInput) -> Action {
    let c = &cli.cli;
    match (&c.import, c.db_migrate, c.config_save, c.config_dump) {
        (Some(path), _, _, _) => Action::Import(path.clone()),
        (None, true, _, _) => Action::MigrateThenExit,
        (None, false, _, true) => Action::DumpThenExit,
        (None, false, true, false) => Action::SaveThenRun,
        (None, false, false, false) => Action::Run,
    }
}

pub(crate) fn write_file(config: &Config) -> Result<()> {
    let text = render::render(config, &cli::short_help);
    let path = &config.config_path;
    let wrap = |source| Error::ConfigWrite {
        path: path.clone(),
        source,
    };
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(std::fs::create_dir_all)
        .transpose()
        .map_err(wrap)?;
    std::fs::write(path, text).map_err(wrap)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defaults() -> Config {
        build(PathBuf::from("x.toml"), Partial::default()).unwrap()
    }

    #[test]
    fn runs_with_no_sources() {
        let c = defaults();
        assert_eq!(
            c.log.stdout,
            Output {
                enabled: true,
                level: LogLevel::Info
            }
        );
        assert_eq!(c.log.file.filename, PathBuf::from("meshcom-status.log"));
        assert!(!c.log.syslog.output.enabled);
        assert_eq!(c.log.access.filename, PathBuf::from("meshcom-status-access.log"));
        assert_eq!(c.log.access.trusted_proxies.len(), 2);
        assert!(!c.web.https.enabled);
        assert_eq!(c.web.https.port, 8443);
        assert!(c.web.headers.is_empty());
        assert_eq!(c.web.listen_address, "0.0.0.0:8080".parse().unwrap());
        assert_eq!(c.web.api_prefix, "/api");
        assert_eq!(c.node.host, None);
        assert!(c.node.console_enabled);
        assert!(!c.node.kiss_enabled);
        assert_eq!(c.database.url, "postgres://meshcom:meshcom@localhost:5432/meshcom");
    }

    #[test]
    fn precedence_cli_over_file_over_default() {
        let cli = Partial {
            node_http_port: Some((81, Origin::CommandLine)),
            ..Partial::default()
        };
        let file = "[node]\nhttp_port = 82\nkiss_port = 9001\n";
        let (c, notes) = resolve_from(cli, PathBuf::from("a.toml"), Some(file)).unwrap();
        assert_eq!(c.node.http_port, 81);
        assert_eq!(c.node.kiss_port, 9001);
        assert_eq!(c.node.console_port, 2323);
        assert_eq!(notes.len(), 1);
    }

    #[test]
    fn missing_file_is_a_note_not_an_error() {
        let (_, notes) = resolve_from(Partial::default(), PathBuf::from("a.toml"), None).unwrap();
        assert!(notes[0].contains("not found"));
    }

    #[test]
    fn invalid_value_names_setting_and_origin() {
        let cli = Partial {
            web_api_prefix: Some(("api/".into(), Origin::Environment)),
            ..Partial::default()
        };
        let err = build(PathBuf::from("a"), cli).unwrap_err().to_string();
        assert!(err.contains("web.api_prefix") && err.contains("environment"), "{err}");
    }

    #[test]
    fn api_prefix_rules() {
        let check = |s: &str| check_api_prefix((s.into(), Origin::File)).is_ok();
        assert!(check("/api"));
        assert!(check("/meshcom/api"));
        assert!(!check("/"));
        assert!(!check("api"));
        assert!(!check("/api/"));
        assert!(!check("/a//b"));
        assert!(!check("/a?b"));
    }

    #[test]
    fn other_checks() {
        let bm = |name: &str, url: &str, max_zoom: u8| BaseMap {
            name: name.into(),
            url: url.into(),
            attribution: String::new(),
            max_zoom,
        };
        let check = |maps: Vec<BaseMap>| check_base_maps((maps, Origin::File));
        assert!(check(default_base_maps()).is_ok());
        assert!(check(vec![]).is_err());
        assert!(check(vec![bm("A", "https://x/{z}/{x}.png", 19)]).is_err());
        assert!(check(vec![bm("A", "ftp://x/{z}/{x}/{y}", 19)]).is_err());
        assert!(check(vec![bm("", "https://x/{z}/{x}/{y}", 19)]).is_err());
        assert!(check(vec![bm("A", "https://x/{z}/{x}/{y}", 0)]).is_err());
        assert!(
            check(vec![
                bm("A", "https://x/{z}/{x}/{y}", 19),
                bm("A", "https://y/{z}/{x}/{y}", 19)
            ])
            .is_err()
        );
        assert_eq!(
            "[{\"name\":\"A\",\"url\":\"https://x/{z}/{x}/{y}\",\"attribution\":\"\"}]"
                .parse::<BaseMaps>()
                .unwrap()
                .0[0]
                .max_zoom,
            19
        );
        assert!("nope".parse::<BaseMaps>().is_err());
        assert!(check_host(Some(("a b".into(), Origin::File))).is_err());
        assert_eq!(
            check_host(Some(("node-1.lan".into(), Origin::File))).unwrap(),
            Some("node-1.lan".into())
        );
        assert!(check_port("p", (0, Origin::File)).is_err());
        assert!(check_database_url(("mysql://a".into(), Origin::File)).is_err());
        assert!(check_database_url(("postgresql://a/b".into(), Origin::File)).is_ok());
    }

    #[test]
    fn access_log_defaults_next_to_the_log_file() {
        let layer = Partial {
            log_file_filename: Some((PathBuf::from("/var/log/x/app.log"), Origin::File)),
            ..Partial::default()
        };
        let c = build(PathBuf::from("a"), layer).unwrap();
        assert_eq!(
            c.log.access.filename,
            PathBuf::from("/var/log/x/meshcom-status-access.log")
        );
    }

    #[test]
    fn new_setting_checks() {
        let file = |v: &str| check_filename("s", (PathBuf::from(v), Origin::File));
        assert!(file("a.log").is_ok());
        assert!(file("").is_err());
        assert!(file("/").is_err());
        assert!(check_destination(("::1".into(), Origin::File)).is_ok());
        assert!(check_destination(("a b".into(), Origin::File)).is_err());
        assert_eq!(
            check_header_names((vec!["X-Real-IP".into(), " ".into()], Origin::File)).unwrap(),
            vec!["X-Real-IP".to_owned()]
        );
        assert!(check_header_names((vec!["Bad Name".into()], Origin::File)).is_err());
        let header = |s: &str| s.parse::<WebHeader>().unwrap();
        assert!(check_headers((vec![header("X-A: 1"), header("X-B: 2")], Origin::File)).is_ok());
        assert!(check_headers((vec![header("X-A: 1"), header("x-a: 2")], Origin::File)).is_err());
        assert!(check_headers((vec![header("Location: /")], Origin::File)).is_err());
        let listen = default_listen_address();
        assert!(check_https_port(listen, (8443, Origin::File)).is_ok());
        let err = check_https_port(listen, (8080, Origin::Environment))
            .unwrap_err()
            .to_string();
        assert!(err.contains("web.https.port"), "{err}");
    }

    #[test]
    fn actions() {
        assert_eq!(action(&cli::parse_from(&["x"])), Action::Run);
        assert_eq!(action(&cli::parse_from(&["x", "--config-save"])), Action::SaveThenRun);
        assert_eq!(action(&cli::parse_from(&["x", "--config-dump"])), Action::DumpThenExit);
        assert_eq!(
            action(&cli::parse_from(&["x", "--import", "e.json"])),
            Action::Import(PathBuf::from("e.json"))
        );
        assert_eq!(
            action(&cli::parse_from(&["x", "--db-migrate"])),
            Action::MigrateThenExit
        );
    }

    #[test]
    fn config_path_from_cli() {
        assert_eq!(
            config_path(&cli::parse_from(&["x", "-c", "/tmp/a.toml"])),
            PathBuf::from("/tmp/a.toml")
        );
        assert_eq!(
            config_path(&cli::parse_from(&["x"])),
            PathBuf::from(DEFAULT_CONFIG_PATH)
        );
    }

    #[test]
    fn rendered_file_reads_back_to_the_same_configuration() {
        let custom = Partial {
            node_host: Some(("10.1.2.3".into(), Origin::CommandLine)),
            node_kiss_enabled: Some((true, Origin::CommandLine)),
            log_syslog_enabled: Some((true, Origin::CommandLine)),
            log_syslog_protocol: Some((SyslogProtocol::Tcp, Origin::CommandLine)),
            log_syslog_facility: Some(("local3".parse().unwrap(), Origin::CommandLine)),
            log_access_real_ip_headers: Some((vec!["X-Real-IP".into()], Origin::CommandLine)),
            log_access_trusted_proxies: Some((vec!["10.0.0.0/8".parse().unwrap()], Origin::CommandLine)),
            web_https_enabled: Some((true, Origin::CommandLine)),
            web_headers: Some((
                vec!["Strict-Transport-Security: max-age=31536000".parse().unwrap()],
                Origin::CommandLine,
            )),
            web_base_maps: Some((
                vec![BaseMap {
                    name: "Topo \"quoted\"".into(),
                    url: "https://t.example/{z}/{x}/{y}.png".into(),
                    attribution: "© a \\ b".into(),
                    max_zoom: 17,
                }],
                Origin::CommandLine,
            )),
            ..Partial::default()
        };
        [Partial::default(), custom].into_iter().for_each(|layer| {
            let original = build(PathBuf::from("a.toml"), layer).unwrap();
            let text = render::render(&original, &cli::short_help);
            let (back, _) = resolve_from(Partial::default(), PathBuf::from("a.toml"), Some(&text)).unwrap();
            assert_eq!(back, original, "{text}");
        });
    }

    #[test]
    fn client_address_header_defaults_to_x_forwarded_for() {
        let headers = |layer: Partial, file: Option<&str>| {
            resolve_from(layer, PathBuf::from("a.toml"), file)
                .unwrap()
                .0
                .log
                .access
                .real_ip_headers
        };
        assert_eq!(headers(Partial::default(), None), ["X-Forwarded-For"]);
        let cli = |values: &[&str]| Partial {
            log_access_real_ip_headers: Some((values.iter().map(|&v| v.to_owned()).collect(), Origin::CommandLine)),
            ..Partial::default()
        };
        assert_eq!(headers(cli(&[" X-Real-IP "]), None), ["X-Real-IP"]);
        assert!(headers(cli(&["none"]), None).is_empty());
        assert!(headers(cli(&[""]), None).is_empty());
        assert!(headers(Partial::default(), Some("[log.access]\nreal_ip_headers = []\n")).is_empty());
        assert!(resolve_from(cli(&["bad header"]), PathBuf::from("a.toml"), None).is_err());
    }

    #[test]
    fn shipped_default_config_matches_the_defaults() {
        let shipped = include_str!("../../packaging/meshcom-status.toml");
        assert_eq!(render::render(&defaults(), &cli::short_help), shipped);
        let (parsed, _) = resolve_from(Partial::default(), PathBuf::from("x.toml"), Some(shipped)).unwrap();
        assert_eq!(parsed, defaults());
    }

    #[test]
    fn shipped_deb_config_matches_the_deb_defaults() {
        let shipped = include_str!("../../packaging/deb/meshcom-status.toml");
        let deb = build(PathBuf::from("x.toml"), deb_layer()).unwrap();
        if std::env::var_os("MESHCOM_STATUS_BLESS").is_some() {
            std::fs::write(
                "packaging/deb/meshcom-status.toml",
                render::render(&deb, &cli::short_help),
            )
            .unwrap();
        }
        assert_eq!(render::render(&deb, &cli::short_help), shipped);
        let (parsed, _) = resolve_from(Partial::default(), PathBuf::from("x.toml"), Some(shipped)).unwrap();
        assert_eq!(parsed, deb);
        assert!(!deb.log.stdout.enabled);
        assert_eq!(deb.log.file.output.level, LogLevel::Warn);
    }

    #[test]
    fn write_file_creates_parent_folders() {
        let dir = std::env::temp_dir().join(format!("meshcom-status-test-{}", std::process::id()));
        let path = dir.join("sub").join("c.toml");
        let config = Config {
            config_path: path.clone(),
            ..defaults()
        };
        write_file(&config).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("[node]"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
