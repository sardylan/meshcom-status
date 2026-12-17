use crate::clock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tag {
    Time,
    Hops,
    Remote,
}

impl Tag {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Tag::Time => "CET",
            Tag::Hops => "SET",
            Tag::Remote => "MCP",
        }
    }
}

pub(crate) fn tag(text: &str) -> Option<Tag> {
    match text.get(..5)? {
        "{CET}" => Some(Tag::Time),
        "{SET}" => Some(Tag::Hops),
        "{MCP}" | "{mcp}" => Some(Tag::Remote),
        _ => None,
    }
}

pub(crate) fn beacon_time(text: &str) -> Option<u64> {
    let stamp = text.strip_prefix("{CET}")?.get(..19)?;
    let (date, time) = stamp.split_once(' ')?;
    clock::parse_rfc3339(&format!("{date}T{time}Z")).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags() {
        assert_eq!(tag("{CET}2026-12-16 23:33:35"), Some(Tag::Time));
        assert_eq!(tag("{SET}3;5"), Some(Tag::Hops));
        assert_eq!(tag("{MCP}x"), Some(Tag::Remote));
        assert_eq!(tag("{mcp}x"), Some(Tag::Remote));
        assert_eq!(tag("{Cet}x"), None);
        assert_eq!(tag(" {CET}x"), None);
        assert_eq!(tag("hello"), None);
        assert_eq!(tag("{CE"), None);
        assert_eq!(tag("{CÈ}"), None);
        assert_eq!(Tag::Remote.as_str(), "MCP");
    }

    #[test]
    fn beacon_times_are_utc() {
        assert_eq!(
            beacon_time("{CET}2026-12-16 23:33:35")
                .map(clock::rfc3339_secs)
                .as_deref(),
            Some("2026-12-16T23:33:35Z")
        );
        assert!(beacon_time("{CET}2026-12-16 23:33:35{001").is_some());
        assert_eq!(beacon_time("{CET}2026-13-16 23:33:35"), None);
        assert_eq!(beacon_time("{CET}2026-12-16T23:33:35"), None);
        assert_eq!(beacon_time("{CET}2026-12-16"), None);
        assert_eq!(beacon_time("{SET}2026-12-16 23:33:35"), None);
    }
}
