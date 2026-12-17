use crate::frame::{Call, Frame};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Origin {
    Direct,
    Relayed,
    Internet { gateway: Option<Call> },
}

impl Origin {
    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            Origin::Direct => "direct",
            Origin::Relayed => "relayed",
            Origin::Internet { .. } => "internet",
        }
    }
}

pub(crate) fn stored(kind: &str, gateway: Option<Call>) -> Option<Origin> {
    match (kind, gateway) {
        ("direct", None) => Some(Origin::Direct),
        ("relayed", None) => Some(Origin::Relayed),
        ("internet", gateway) => Some(Origin::Internet { gateway }),
        _ => None,
    }
}

pub(crate) fn origin(frame: &Frame) -> Origin {
    if frame.hw == Some(0) {
        Origin::Internet {
            gateway: frame.relays.first().cloned(),
        }
    } else if frame.relays.is_empty() {
        Origin::Direct
    } else {
        Origin::Relayed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{Payload, SourceKind};

    fn frame(hw: Option<u8>, relays: &[&str]) -> Frame {
        Frame {
            origin: "QA0A".into(),
            relays: relays.iter().map(|&r| r.into()).collect(),
            payload: Payload::Other {
                kind: 'T',
                text: String::new(),
            },
            signal: None,
            hw,
            firmware: None,
            source: SourceKind::Console,
            msg_id: None,
            header: None,
        }
    }

    #[test]
    fn heard_directly_or_through_relays() {
        assert_eq!(origin(&frame(Some(3), &[])), Origin::Direct);
        assert_eq!(origin(&frame(Some(3), &["QA0R"])), Origin::Relayed);
        assert_eq!(origin(&frame(None, &[])), Origin::Direct);
        assert_eq!(origin(&frame(None, &["QA0R"])), Origin::Relayed);
    }

    #[test]
    fn senders_without_radio_hardware_come_from_the_internet() {
        assert_eq!(
            origin(&frame(Some(0), &["QA0GW", "QA0R"])),
            Origin::Internet {
                gateway: Some("QA0GW".into())
            }
        );
        assert_eq!(origin(&frame(Some(0), &[])), Origin::Internet { gateway: None });
        assert_eq!(Origin::Internet { gateway: None }.as_str(), "internet");
        assert_eq!(Origin::Direct.as_str(), "direct");
        assert_eq!(Origin::Relayed.as_str(), "relayed");
    }

    #[test]
    fn stored_routes_read_back() {
        for o in [
            Origin::Direct,
            Origin::Relayed,
            Origin::Internet { gateway: None },
            Origin::Internet {
                gateway: Some("QA0GW".into()),
            },
        ] {
            let gateway = match &o {
                Origin::Internet { gateway } => gateway.clone(),
                Origin::Direct | Origin::Relayed => None,
            };
            assert_eq!(stored(o.as_str(), gateway), Some(o));
        }
        assert_eq!(stored("direct", Some("QA0GW".into())), None);
        assert_eq!(stored("radio", None), None);
    }
}
