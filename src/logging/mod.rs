mod syslog;

use std::fs::{File, OpenOptions};
use std::io::IsTerminal;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use tracing::level_filters::LevelFilter;
use tracing::{Level, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::filter::filter_fn;
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::time::FormatTime;
use tracing_subscriber::fmt::writer::BoxMakeWriter;
use tracing_subscriber::fmt::{self, FmtContext, FormatEvent, FormatFields};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::registry::LookupSpan;

use crate::clock;
use crate::config::{LogConfig, LogLevel, Output};
use crate::errors::{Error, Result};

pub(crate) const ACCESS: &str = "access";
pub(crate) const LIFECYCLE: &str = "lifecycle";

const FLUSH_TIMEOUT: Duration = Duration::from_secs(1);

struct UtcMicros;

impl FormatTime for UtcMicros {
    fn format_time(&self, w: &mut Writer<'_>) -> std::fmt::Result {
        write!(w, "{}", clock::rfc3339_micros(clock::unix_micros(SystemTime::now())))
    }
}

struct MessageOnly;

impl<S, N> FormatEvent<S, N> for MessageOnly
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        ctx: &FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &tracing::Event<'_>,
    ) -> std::fmt::Result {
        ctx.field_format().format_fields(writer.by_ref(), event)?;
        writeln!(writer)
    }
}

pub(crate) struct Guard {
    syslog: Option<syslog::Flush>,
}

impl Drop for Guard {
    fn drop(&mut self) {
        if let Some(flush) = &self.syslog {
            flush.wait(FLUSH_TIMEOUT);
        }
    }
}

fn filter(level: LogLevel) -> LevelFilter {
    match level {
        LogLevel::Off => LevelFilter::OFF,
        LogLevel::Error => LevelFilter::ERROR,
        LogLevel::Warn => LevelFilter::WARN,
        LogLevel::Info => LevelFilter::INFO,
        LogLevel::Debug => LevelFilter::DEBUG,
        LogLevel::Trace => LevelFilter::TRACE,
    }
}

fn application_line(output: &Output, target: &str, level: &Level) -> bool {
    output.active() && target != ACCESS && (target == LIFECYCLE || *level <= filter(output.level))
}

fn access_line(level: LogLevel, target: &str, event: &Level) -> bool {
    target == ACCESS && *event <= filter(level)
}

fn open(path: &Path) -> Result<File> {
    let wrap = |source| Error::LogFile {
        path: path.to_owned(),
        source,
    };
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(std::fs::create_dir_all)
        .transpose()
        .map_err(wrap)?;
    OpenOptions::new().create(true).append(true).open(path).map_err(wrap)
}

pub(crate) fn start(log: &LogConfig) -> Result<Guard> {
    let only = |output: &Output| {
        let output = output.clone();
        filter_fn(move |m| application_line(&output, m.target(), m.level()))
    };
    let stdout = log.stdout.active().then(|| {
        fmt::layer()
            .with_timer(UtcMicros)
            .with_writer(std::io::stdout)
            .with_ansi(std::io::stdout().is_terminal())
            .with_filter(only(&log.stdout))
    });
    let file = log
        .file
        .output
        .active()
        .then(|| open(&log.file.filename))
        .transpose()?
        .map(|f| {
            fmt::layer()
                .with_timer(UtcMicros)
                .with_ansi(false)
                .with_writer(Arc::new(f))
                .with_filter(only(&log.file.output))
        });
    let (syslog, flush) = match log.syslog.output.active() {
        true => {
            let (writer, flush) = syslog::start(&log.syslog)?;
            let layer = fmt::layer()
                .without_time()
                .with_ansi(false)
                .with_writer(writer)
                .with_filter(only(&log.syslog.output));
            (Some(layer), Some(flush))
        }
        false => (None, None),
    };
    let access_level = log.access.output.level;
    let access_writer = match log.access.output.enabled {
        true => BoxMakeWriter::new(Arc::new(open(&log.access.filename)?)),
        false => BoxMakeWriter::new(std::io::stdout),
    };
    let access = (access_level != LogLevel::Off).then(|| {
        fmt::layer()
            .event_format(MessageOnly)
            .with_writer(access_writer)
            .with_filter(filter_fn(move |m| access_line(access_level, m.target(), m.level())))
    });
    let subscriber = tracing_subscriber::registry()
        .with(stdout)
        .with(file)
        .with(syslog)
        .with(access);
    tracing::subscriber::set_global_default(subscriber)?;
    Ok(Guard { syslog: flush })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn out(enabled: bool, level: LogLevel) -> Output {
        Output { enabled, level }
    }

    #[test]
    fn levels_map_one_to_one() {
        assert_eq!(filter(LogLevel::Off), LevelFilter::OFF);
        assert_eq!(filter(LogLevel::Error), LevelFilter::ERROR);
        assert_eq!(filter(LogLevel::Warn), LevelFilter::WARN);
        assert_eq!(filter(LogLevel::Info), LevelFilter::INFO);
        assert_eq!(filter(LogLevel::Debug), LevelFilter::DEBUG);
        assert_eq!(filter(LogLevel::Trace), LevelFilter::TRACE);
    }

    #[test]
    fn application_outputs() {
        let warn = out(true, LogLevel::Warn);
        assert!(application_line(&warn, "meshcom_status::app", &Level::ERROR));
        assert!(!application_line(&warn, "meshcom_status::app", &Level::INFO));
        assert!(application_line(&warn, LIFECYCLE, &Level::INFO));
        assert!(!application_line(&warn, ACCESS, &Level::ERROR));
        assert!(!application_line(&out(true, LogLevel::Off), LIFECYCLE, &Level::INFO));
        assert!(!application_line(&out(false, LogLevel::Trace), LIFECYCLE, &Level::INFO));
    }

    #[test]
    fn access_output() {
        assert!(access_line(LogLevel::Info, ACCESS, &Level::INFO));
        assert!(!access_line(LogLevel::Info, ACCESS, &Level::DEBUG));
        assert!(access_line(LogLevel::Debug, ACCESS, &Level::DEBUG));
        assert!(!access_line(LogLevel::Trace, LIFECYCLE, &Level::INFO));
    }

    #[test]
    fn open_creates_the_folder_and_appends() {
        let dir = std::env::temp_dir().join(format!("meshcom-status-log-{}", std::process::id()));
        let path = dir.join("sub").join("a.log");
        std::io::Write::write_all(&mut open(&path).unwrap(), b"one\n").unwrap();
        std::io::Write::write_all(&mut open(&path).unwrap(), b"two\n").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "one\ntwo\n");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn timestamp_shape() {
        let mut s = String::new();
        UtcMicros.format_time(&mut Writer::new(&mut s)).unwrap();
        assert_eq!(s.len(), "2026-11-13T10:15:03.123456Z".len(), "{s}");
        assert!(s.ends_with('Z'));
    }
}
