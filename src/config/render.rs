use std::path::Path;

use super::{BaseMap, Config, Output, WebHeader};

fn quoted(s: &str) -> String {
    toml::Value::String(s.to_owned()).to_string()
}

fn key(help: &dyn Fn(&str) -> String, id: &str, name: &str, value: Option<String>) -> String {
    let comment = format!("# {}\n", help(id));
    match value {
        Some(v) => format!("{comment}{name} = {v}\n"),
        None => format!("{comment}# {name} = \"\"\n"),
    }
}

fn path(p: &Path) -> String {
    quoted(&p.display().to_string())
}

fn list(items: impl Iterator<Item = String>) -> String {
    format!("[{}]", items.map(|i| quoted(&i)).collect::<Vec<_>>().join(", "))
}

fn output(help: &dyn Fn(&str) -> String, prefix: &str, o: &Output) -> String {
    [
        key(
            help,
            &format!("{prefix}_enabled"),
            "enabled",
            Some(o.enabled.to_string()),
        ),
        key(
            help,
            &format!("{prefix}_level"),
            "level",
            Some(quoted(&o.level.to_string())),
        ),
    ]
    .concat()
}

fn headers(help: &dyn Fn(&str) -> String, headers: &[WebHeader]) -> String {
    let entries: String = headers
        .iter()
        .map(|h| format!("{} = {}\n", quoted(&h.name), quoted(&h.value)))
        .collect();
    format!("# {}\n{entries}", help("web_header"))
}

fn base_maps(help: &dyn Fn(&str) -> String, maps: &[BaseMap]) -> String {
    let tables: String = maps
        .iter()
        .map(|b| {
            format!(
                "[[web.base_maps]]\nname = {}\nurl = {}\nattribution = {}\nmax_zoom = {}\n",
                quoted(&b.name),
                quoted(&b.url),
                quoted(&b.attribution),
                b.max_zoom
            )
        })
        .collect();
    format!("# {}\n{tables}", help("web_base_maps"))
}

pub(super) fn render(c: &Config, help: &dyn Fn(&str) -> String) -> String {
    let k = |id: &str, name: &str, value: Option<String>| key(help, id, name, value);
    [
        "# meshcom-status configuration file.\n".to_owned(),
        "# Written by --config-save / --config-dump: comments and layout are not kept on rewrite.\n".to_owned(),
        "\n[log.stdout]\n".to_owned(),
        output(help, "log_stdout", &c.log.stdout),
        "\n[log.file]\n".to_owned(),
        output(help, "log_file", &c.log.file.output),
        k("log_file_filename", "filename", Some(path(&c.log.file.filename))),
        "\n[log.syslog]\n".to_owned(),
        output(help, "log_syslog", &c.log.syslog.output),
        k(
            "log_syslog_destination",
            "destination",
            Some(quoted(&c.log.syslog.destination)),
        ),
        k("log_syslog_port", "port", Some(c.log.syslog.port.to_string())),
        k(
            "log_syslog_protocol",
            "protocol",
            Some(quoted(&c.log.syslog.protocol.to_string())),
        ),
        k(
            "log_syslog_facility",
            "facility",
            Some(quoted(&c.log.syslog.facility.to_string())),
        ),
        "\n[log.access]\n".to_owned(),
        output(help, "log_access", &c.log.access.output),
        k("log_access_filename", "filename", Some(path(&c.log.access.filename))),
        k(
            "log_access_real_ip_headers",
            "real_ip_headers",
            Some(list(c.log.access.real_ip_headers.iter().cloned())),
        ),
        k(
            "log_access_trusted_proxies",
            "trusted_proxies",
            Some(list(c.log.access.trusted_proxies.iter().map(ToString::to_string))),
        ),
        "\n[web]\n".to_owned(),
        k(
            "web_listen_address",
            "listen_address",
            Some(quoted(&c.web.listen_address.to_string())),
        ),
        k("web_api_prefix", "api_prefix", Some(quoted(&c.web.api_prefix))),
        "\n[web.https]\n".to_owned(),
        k("web_https_enabled", "enabled", Some(c.web.https.enabled.to_string())),
        k("web_https_port", "port", Some(c.web.https.port.to_string())),
        k("web_https_redirect", "redirect", Some(c.web.https.redirect.to_string())),
        k(
            "web_https_certificate",
            "certificate",
            Some(path(&c.web.https.certificate)),
        ),
        k(
            "web_https_private_key",
            "private_key",
            Some(path(&c.web.https.private_key)),
        ),
        "\n[web.headers]\n".to_owned(),
        headers(help, &c.web.headers),
        "\n".to_owned(),
        base_maps(help, &c.web.base_maps),
        "\n[node]\n".to_owned(),
        k("node_host", "host", c.node.host.as_deref().map(quoted)),
        k("node_http_port", "http_port", Some(c.node.http_port.to_string())),
        k(
            "node_console_enabled",
            "console_enabled",
            Some(c.node.console_enabled.to_string()),
        ),
        k(
            "node_console_port",
            "console_port",
            Some(c.node.console_port.to_string()),
        ),
        k(
            "node_kiss_enabled",
            "kiss_enabled",
            Some(c.node.kiss_enabled.to_string()),
        ),
        k("node_kiss_port", "kiss_port", Some(c.node.kiss_port.to_string())),
        "\n[database]\n".to_owned(),
        k("database_url", "url", Some(quoted(&c.database.url))),
    ]
    .concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Partial, build};
    use std::path::PathBuf;

    #[test]
    fn unset_setting_is_commented_out_and_keys_have_help() {
        let c = build(PathBuf::from("a"), Partial::default()).unwrap();
        let text = render(&c, &|id| format!("help of {id}"));
        assert!(text.contains("# help of node_host\n# host = \"\"\n"), "{text}");
        assert!(text.contains("# help of node_kiss_port\nkiss_port = 8001\n"), "{text}");
        assert!(!text.contains("config_path"));
    }
}
