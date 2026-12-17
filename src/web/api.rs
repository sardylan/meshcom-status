use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::aprs::{self, Position};
use crate::chat::{self, ChatMessage, Search, Target, TargetInfo};
use crate::clock;
use crate::connection::State;
use crate::control;
use crate::errors::Result;
use crate::frame::{Header, Payload, Reception};
use crate::graph::{self, KindCounts, Link, Node, Route};
use crate::origin::Origin;
use crate::stats::{self, Ranked, Stats};
use crate::view::View;

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct NodeView {
    call: String,
    own: bool,
    position: Option<Position>,
    hw: Option<u8>,
    firmware: Option<String>,
    frames: u64,
    last_seen: String,
}

pub(crate) fn node_view(n: Node) -> NodeView {
    NodeView {
        call: n.call,
        own: n.own,
        position: n.position,
        hw: n.hw,
        firmware: n.firmware,
        frames: n.frames,
        last_seen: clock::rfc3339_secs(n.last_seen),
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct LinkView {
    from: String,
    to: String,
    count: u64,
    internet: u64,
    last_seen: String,
    rssi: Option<i16>,
    snr: Option<i8>,
    signal_seen: Option<String>,
}

pub(crate) fn link_view(l: Link) -> LinkView {
    LinkView {
        from: l.from,
        to: l.to,
        count: l.count,
        internet: l.internet,
        last_seen: clock::rfc3339_secs(l.last_seen),
        rssi: l.signal.map(|s| s.rssi),
        snr: l.signal.map(|s| s.snr),
        signal_seen: l.signal_seen.map(clock::rfc3339_secs),
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct PathHopView {
    from: String,
    to: String,
    rssi: Option<i16>,
    snr: Option<i8>,
    signal_seen: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct KindsView {
    message: u64,
    position: u64,
    hey: u64,
    control: u64,
    other: u64,
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct PathView {
    calls: Vec<String>,
    count: u64,
    first_seen: String,
    last_seen: String,
    hops: Vec<PathHopView>,
    kinds: KindsView,
    internet: u64,
}

pub(crate) fn path_view(r: Route) -> PathView {
    let hops = r
        .calls
        .windows(2)
        .zip(r.hops.iter())
        .map(|(pair, hop)| PathHopView {
            from: pair[0].clone(),
            to: pair[1].clone(),
            rssi: hop.map(|h| h.signal.rssi),
            snr: hop.map(|h| h.signal.snr),
            signal_seen: hop.map(|h| clock::rfc3339_secs(h.seen)),
        })
        .collect();
    PathView {
        calls: r.calls,
        count: r.count,
        first_seen: clock::rfc3339_secs(r.first_seen),
        last_seen: clock::rfc3339_secs(r.last_seen),
        hops,
        kinds: kinds_view(r.kinds),
        internet: r.internet,
    }
}

fn kinds_view(k: KindCounts) -> KindsView {
    KindsView {
        message: k.message,
        position: k.position,
        hey: k.hey,
        control: k.control,
        other: k.other,
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct StatsTotalsView {
    frames: u64,
    receptions: u64,
    messages: u64,
    stations: u64,
    relays: u64,
    direct: u64,
    internet: u64,
    first_seen: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct TimeBucketView {
    start: String,
    #[serde(flatten)]
    kinds: KindsView,
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct RankedView {
    name: String,
    count: u64,
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct HopsView {
    hops: usize,
    or_more: bool,
    frames: u64,
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct SnrView {
    snr: i16,
    receptions: u64,
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct StatsBody {
    range: &'static str,
    ranges: Vec<&'static str>,
    bucket: &'static str,
    since: Option<String>,
    until: String,
    totals: StatsTotalsView,
    kinds: KindsView,
    timeline: Vec<TimeBucketView>,
    hour_of_day: [u64; 24],
    top_origins: Vec<RankedView>,
    top_relays: Vec<RankedView>,
    top_gateways: Vec<RankedView>,
    hops: Vec<HopsView>,
    snr: Vec<SnrView>,
    chat: Vec<RankedView>,
}

fn ranked_views(r: Vec<Ranked>) -> Vec<RankedView> {
    r.into_iter()
        .map(|r| RankedView {
            name: r.name,
            count: r.count,
        })
        .collect()
}

pub(crate) fn stats_body(s: Stats) -> StatsBody {
    StatsBody {
        range: s.range.token(),
        ranges: stats::RANGES.iter().map(|r| r.token()).collect(),
        bucket: s.range.bucket().token(),
        since: s.since.map(clock::rfc3339_secs),
        until: clock::rfc3339_secs(s.until),
        totals: StatsTotalsView {
            frames: s.totals.frames,
            receptions: s.totals.receptions,
            messages: s.totals.messages,
            stations: s.totals.stations,
            relays: s.totals.relays,
            direct: s.totals.direct,
            internet: s.totals.internet,
            first_seen: s.totals.first_seen.map(clock::rfc3339_secs),
        },
        kinds: kinds_view(s.kinds),
        timeline: s
            .timeline
            .into_iter()
            .map(|t| TimeBucketView {
                start: clock::rfc3339_secs(t.start),
                kinds: kinds_view(t.kinds),
            })
            .collect(),
        hour_of_day: s.hour_of_day,
        top_origins: ranked_views(s.top_origins),
        top_relays: ranked_views(s.top_relays),
        top_gateways: ranked_views(s.top_gateways),
        hops: s
            .hops
            .iter()
            .enumerate()
            .map(|(hops, &frames)| HopsView {
                hops,
                or_more: hops == stats::HOPS_CAP,
                frames,
            })
            .collect(),
        snr: s
            .snr
            .into_iter()
            .map(|(snr, receptions)| SnrView { snr, receptions })
            .collect(),
        chat: ranked_views(s.chat),
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct HopView {
    hw: u8,
    rssi: i16,
    snr: i8,
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct FrameView {
    id: Uuid,
    received_at: String,
    source: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    msg_id: Option<String>,
    copy: u32,
    first_id: Uuid,
    origin: String,
    relays: Vec<String>,
    path: Vec<String>,
    rssi: Option<i16>,
    snr: Option<i8>,
    hw: Option<u8>,
    firmware: Option<String>,
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    dest: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    position: Option<Position>,
    #[serde(skip_serializing_if = "Option::is_none")]
    neighbours: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hops: Option<Vec<HopView>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    type_char: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    control: Option<ControlView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    report: Option<aprs::Report>,
    route: OriginView,
    #[serde(skip_serializing_if = "Option::is_none")]
    header: Option<HeaderView>,
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct OriginView {
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    gateway: Option<String>,
}

pub(crate) fn origin_view(o: Origin) -> OriginView {
    OriginView {
        kind: o.as_str(),
        gateway: match o {
            Origin::Internet { gateway } => gateway,
            Origin::Direct | Origin::Relayed => None,
        },
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct HeaderView {
    flags: u8,
    last_hw: Option<u8>,
    max_hop: u8,
    gateway_handled: bool,
}

fn header_view(h: Header) -> HeaderView {
    HeaderView {
        flags: h.flags,
        last_hw: h.last_hw,
        max_hop: h.max_hop(),
        gateway_handled: h.server(),
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct ControlView {
    tag: &'static str,
    time: Option<String>,
}

fn control_view(text: &str) -> Option<ControlView> {
    control::tag(text).map(|tag| ControlView {
        tag: tag.as_str(),
        time: control::beacon_time(text).map(clock::rfc3339_secs),
    })
}

pub(crate) fn frame_view(r: Reception) -> FrameView {
    let f = r.frame;
    let route = origin_view(r.route);
    let base = FrameView {
        id: r.id,
        received_at: clock::rfc3339_micros(r.at),
        source: f.source.as_str(),
        msg_id: f.msg_id.map(|id| format!("{id:08X}")),
        copy: r.copy,
        first_id: r.first,
        origin: f.origin,
        relays: f.relays,
        path: r.path,
        rssi: f.signal.map(|s| s.rssi),
        snr: f.signal.map(|s| s.snr),
        hw: f.hw,
        firmware: f.firmware,
        kind: f.payload.kind().as_str(),
        dest: None,
        text: None,
        position: None,
        neighbours: None,
        hops: None,
        type_char: None,
        control: None,
        report: None,
        route,
        header: f.header.map(header_view),
    };
    match f.payload {
        Payload::Message { dest, text } => FrameView {
            dest: Some(dest),
            text: Some(text),
            ..base
        },
        Payload::Control { dest, text } => FrameView {
            control: control_view(&text),
            dest: Some(dest),
            text: Some(text),
            ..base
        },
        Payload::Position(p, text) => FrameView {
            position: Some(p),
            report: Some(aprs::report(&text)).filter(|r| *r != aprs::Report::default()),
            text: Some(text).filter(|t| !t.is_empty()),
            ..base
        },
        Payload::Hey { neighbours, hops } => FrameView {
            neighbours,
            hops: Some(
                hops.into_iter()
                    .map(|h| HopView {
                        hw: h.hw,
                        rssi: h.signal.rssi,
                        snr: h.signal.snr,
                    })
                    .collect(),
            ),
            ..base
        },
        Payload::Other { kind, text } => FrameView {
            type_char: Some(kind.to_string()),
            text: Some(text),
            ..base
        },
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct ViewView {
    limit: Option<u32>,
    kinds: Vec<&'static str>,
    copies: bool,
}

pub(crate) fn view_view(v: &View) -> ViewView {
    ViewView {
        limit: v.limit,
        kinds: v.kinds.iter().map(|k| k.as_str()).collect(),
        copies: v.copies,
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct ConnectionView {
    source: &'static str,
    connected: bool,
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct ConnectionsBody {
    pub(crate) connections: Vec<ConnectionView>,
}

pub(crate) fn connection_views(states: &[State]) -> Vec<ConnectionView> {
    states
        .iter()
        .map(|s| ConnectionView {
            source: s.source.as_str(),
            connected: s.connected,
        })
        .collect()
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct NodesBody {
    pub(crate) nodes: Vec<NodeView>,
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct FramesBody {
    pub(crate) view: ViewView,
    pub(crate) frames: Vec<FrameView>,
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct LinksBody {
    pub(crate) view: ViewView,
    pub(crate) links: Vec<LinkView>,
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct PathsBody {
    pub(crate) view: ViewView,
    pub(crate) paths: Vec<PathView>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum WsMessage {
    Snapshot {
        view: ViewView,
        nodes: Vec<NodeView>,
        frames: Vec<FrameView>,
        links: Vec<LinkView>,
        paths: Vec<PathView>,
    },
    Frame {
        frame: Box<FrameView>,
        dropped: Vec<Uuid>,
        links: Vec<LinkView>,
        paths: Vec<PathView>,
    },
    Node {
        node: NodeView,
    },
    Connections {
        connections: Vec<ConnectionView>,
    },
    Chat {
        target: String,
        message: Box<ChatMessageView>,
    },
    Error {
        detail: String,
    },
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum ClientMessage {
    View {
        limit: Option<u32>,
        kinds: Vec<String>,
        copies: bool,
    },
    Chat {
        target: Option<String>,
    },
}

#[derive(Debug, PartialEq)]
pub(crate) enum Request {
    View(View),
    Chat(Option<Target>),
}

impl ClientMessage {
    pub(crate) fn parse(text: &str) -> Result<ClientMessage> {
        Ok(serde_json::from_str(text)?)
    }

    pub(crate) fn request(&self) -> Result<Request> {
        match self {
            ClientMessage::View { limit, kinds, copies } => View::new(*limit, kinds, *copies).map(Request::View),
            ClientMessage::Chat { target } => target.as_deref().map(Target::parse).transpose().map(Request::Chat),
        }
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct ChatReceptionView {
    id: Uuid,
    received_at: String,
    source: &'static str,
    relays: Vec<String>,
    path: Vec<String>,
    rssi: Option<i16>,
    snr: Option<i8>,
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct ChatMessageView {
    key: Uuid,
    #[serde(skip_serializing_if = "Option::is_none")]
    msg_id: Option<String>,
    received_at: String,
    origin: String,
    dest: String,
    text: String,
    own: bool,
    hw: Option<u8>,
    firmware: Option<String>,
    route: OriginView,
    receptions: Vec<ChatReceptionView>,
}

fn chat_reception_view(r: &Reception) -> ChatReceptionView {
    ChatReceptionView {
        id: r.id,
        received_at: clock::rfc3339_micros(r.at),
        source: r.frame.source.as_str(),
        relays: r.frame.relays.clone(),
        path: r.path.clone(),
        rssi: r.frame.signal.map(|s| s.rssi),
        snr: r.frame.signal.map(|s| s.snr),
    }
}

pub(crate) fn chat_message_view(m: &ChatMessage, own_call: Option<&str>) -> ChatMessageView {
    let f = &m.first.frame;
    let (dest, text) = match &f.payload {
        Payload::Message { dest, text } => (dest.clone(), text.clone()),
        _ => (String::new(), String::new()),
    };
    ChatMessageView {
        key: m.first.id,
        msg_id: f.msg_id.map(|id| format!("{id:08X}")),
        received_at: clock::rfc3339_micros(m.first.at),
        origin: f.origin.clone(),
        dest,
        text,
        own: own_call == Some(f.origin.as_str()),
        hw: f.hw,
        firmware: f.firmware.clone(),
        route: origin_view(m.first.route.clone()),
        receptions: std::iter::once(&m.first)
            .chain(m.copies.iter())
            .map(chat_reception_view)
            .collect(),
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct TabView {
    target: String,
    label: String,
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct ChatTabsBody {
    tabs: Vec<TabView>,
    node_groups: Vec<String>,
}

pub(crate) fn chat_tabs_body(tabs: &[Target], node_groups: Vec<String>) -> ChatTabsBody {
    ChatTabsBody {
        tabs: tabs
            .iter()
            .map(|t| TabView {
                target: t.to_string(),
                label: t.label(),
            })
            .collect(),
        node_groups,
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct TargetView {
    target: String,
    label: String,
    kind: &'static str,
    messages: u64,
    last_seen: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct ChatTargetsBody {
    targets: Vec<TargetView>,
}

pub(crate) fn chat_targets_body(infos: Vec<TargetInfo>) -> ChatTargetsBody {
    ChatTargetsBody {
        targets: infos
            .into_iter()
            .map(|i| TargetView {
                target: i.target.to_string(),
                label: i.target.label(),
                kind: i.target.query_parts().0,
                messages: i.messages,
                last_seen: i.last_seen.map(clock::rfc3339_secs),
            })
            .collect(),
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct ChatPageBody {
    target: String,
    messages: Vec<ChatMessageView>,
    more: bool,
}

pub(crate) fn chat_page_body(
    target: &Target,
    messages: &[ChatMessage],
    more: bool,
    own_call: Option<&str>,
) -> ChatPageBody {
    ChatPageBody {
        target: target.to_string(),
        messages: messages.iter().map(|m| chat_message_view(m, own_call)).collect(),
        more,
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct ChatSearchResult {
    #[serde(flatten)]
    message: ChatMessageView,
    conversation: Option<TabView>,
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct ChatSearchBody {
    query: String,
    fields: Vec<&'static str>,
    messages: Vec<ChatSearchResult>,
    more: bool,
}

pub(crate) fn chat_search_body(
    search: &Search,
    messages: &[ChatMessage],
    more: bool,
    own_call: Option<&str>,
) -> ChatSearchBody {
    ChatSearchBody {
        query: search.text.clone(),
        fields: search.fields(),
        messages: messages
            .iter()
            .map(|m| {
                let view = chat_message_view(m, own_call);
                let conversation = chat::conversation(&view.origin, &view.dest, own_call).map(|t| TabView {
                    target: t.to_string(),
                    label: t.label(),
                });
                ChatSearchResult {
                    message: view,
                    conversation,
                }
            })
            .collect(),
        more,
    }
}

pub(crate) fn chat_event(target: &Target, m: &ChatMessage, own_call: Option<&str>) -> WsMessage {
    WsMessage::Chat {
        target: target.to_string(),
        message: Box::new(chat_message_view(m, own_call)),
    }
}

fn window_views(window: &[Reception]) -> (Vec<LinkView>, Vec<PathView>) {
    let (links, routes) = graph::window(window);
    (
        links.into_iter().map(link_view).collect(),
        routes.into_iter().map(path_view).collect(),
    )
}

pub(crate) fn snapshot(view: &View, nodes: Vec<Node>, window: &[Reception]) -> WsMessage {
    let (links, paths) = window_views(window);
    WsMessage::Snapshot {
        view: view_view(view),
        nodes: nodes.into_iter().map(node_view).collect(),
        frames: window.iter().cloned().map(frame_view).collect(),
        links,
        paths,
    }
}

pub(crate) fn frame_added(added: Reception, dropped: Vec<Uuid>, window: &[Reception]) -> WsMessage {
    let (links, paths) = window_views(window);
    WsMessage::Frame {
        frame: Box::new(frame_view(added)),
        dropped,
        links,
        paths,
    }
}

pub(crate) fn links_body(view: &View, window: &[Reception]) -> LinksBody {
    LinksBody {
        view: view_view(view),
        links: window_views(window).0,
    }
}

pub(crate) fn paths_body(view: &View, window: &[Reception]) -> PathsBody {
    PathsBody {
        view: view_view(view),
        paths: window_views(window).1,
    }
}

pub(crate) fn frames_body(view: &View, window: Vec<Reception>) -> FramesBody {
    FramesBody {
        view: view_view(view),
        frames: window.into_iter().map(frame_view).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{Frame, HopReport, Kind, Signal, SourceKind};
    use crate::graph::HopSignal;
    use serde_json::json;

    const T: u64 = 1_794_564_903_000_000;

    #[test]
    fn connections_message() {
        use crate::connection::Source;
        let states = [
            State {
                source: Source::Http,
                connected: true,
            },
            State {
                source: Source::Console,
                connected: false,
            },
        ];
        let v = serde_json::to_value(WsMessage::Connections {
            connections: connection_views(&states),
        })
        .unwrap();
        assert_eq!(
            v,
            json!({"type":"connections","connections":[
                {"source":"http","connected":true},
                {"source":"console","connected":false}
            ]})
        );
        assert_eq!(
            serde_json::to_value(ConnectionsBody { connections: vec![] }).unwrap(),
            json!({"connections":[]})
        );
    }

    fn node() -> Node {
        Node {
            call: "QA0OWN-11".into(),
            own: true,
            position: Some(Position {
                lat: 10.2,
                lon: -30.1,
                alt_m: None,
            }),
            hw: Some(3),
            firmware: None,
            frames: 2,
            last_seen: T,
        }
    }

    fn reception(id: u128, payload: Payload) -> Reception {
        Reception {
            id: Uuid::from_u128(id),
            first: Uuid::from_u128(id),
            route: crate::origin::Origin::Relayed,
            at: T + 123_456,
            copy: 2,
            path: vec!["BRV".into(), "ECH".into(), "OWN".into()],
            frame: Frame {
                origin: "BRV".into(),
                relays: vec!["ECH".into()],
                payload,
                signal: Some(Signal { rssi: -137, snr: -19 }),
                hw: Some(3),
                firmware: Some("4.40a".into()),
                source: SourceKind::Console,
                msg_id: Some(0x4598211D),
                header: None,
            },
        }
    }

    fn hey() -> Payload {
        Payload::Hey {
            neighbours: Some(7),
            hops: vec![HopReport {
                hw: 3,
                signal: Signal { rssi: -109, snr: -7 },
            }],
        }
    }

    #[test]
    fn node_json() {
        assert_eq!(
            serde_json::to_value(WsMessage::Node {
                node: node_view(node())
            })
            .unwrap(),
            json!({"type":"node","node":{"call":"QA0OWN-11","own":true,"position":{"lat":10.2,"lon":-30.1},
                   "hw":3,"firmware":null,"frames":2,"last_seen":"2026-11-13T10:15:03Z"}})
        );
    }

    #[test]
    fn hey_frame_json() {
        assert_eq!(
            serde_json::to_value(frame_view(reception(5, hey()))).unwrap(),
            json!({"id":"00000000-0000-0000-0000-000000000005","received_at":"2026-11-13T10:15:03.123456Z","source":"console","msg_id":"4598211D","copy":2,"first_id":"00000000-0000-0000-0000-000000000005",
                   "origin":"BRV","relays":["ECH"],"path":["BRV","ECH","OWN"],"rssi":-137,"snr":-19,"hw":3,
                   "firmware":"4.40a","kind":"hey","neighbours":7,"hops":[{"hw":3,"rssi":-109,"snr":-7}],
                   "route":{"kind":"relayed"}})
        );
    }

    #[test]
    fn internet_frame_json() {
        let mut r = reception(
            1,
            Payload::Message {
                dest: "*".into(),
                text: "hi".into(),
            },
        );
        r.frame.hw = Some(0);
        r.route = Origin::Internet {
            gateway: Some("ECH".into()),
        };
        r.frame.header = Some(Header {
            flags: 0x83,
            last_hw: Some(0x83),
        });
        let v = serde_json::to_value(frame_view(r)).unwrap();
        assert_eq!(v["route"], json!({"kind":"internet","gateway":"ECH"}));
        assert_eq!(
            v["header"],
            json!({"flags":131,"last_hw":131,"max_hop":3,"gateway_handled":true})
        );
    }

    #[test]
    fn position_frame_json() {
        let view = |text: &str| {
            serde_json::to_value(frame_view(reception(
                1,
                Payload::Position(
                    Position {
                        lat: 1.0,
                        lon: 2.0,
                        alt_m: None,
                    },
                    text.into(),
                ),
            )))
            .unwrap()
        };
        let v = view("1015.30N/03009.84W#Home#QA0A/B=005/T=28.9/H=40.2/R=1;2");
        assert_eq!(v["text"], "1015.30N/03009.84W#Home#QA0A/B=005/T=28.9/H=40.2/R=1;2");
        assert_eq!(
            v["report"],
            json!({"symbol":"/#","comment":"Home","name":"QA0A","battery":5,"temperature":28.9,"humidity":40.2,"groups":[1,2]})
        );
        let bare = view("");
        assert!(bare.get("text").is_none() && bare.get("report").is_none());
    }

    #[test]
    fn control_frame_json() {
        let view = |text: &str| {
            serde_json::to_value(frame_view(reception(
                1,
                Payload::Control {
                    dest: "*".into(),
                    text: text.into(),
                },
            )))
            .unwrap()
        };
        let beacon = view("{CET}2026-12-16 23:33:35");
        assert_eq!(beacon["kind"], "control");
        assert_eq!(beacon["dest"], "*");
        assert_eq!(beacon["text"], "{CET}2026-12-16 23:33:35");
        assert_eq!(beacon["control"], json!({"tag":"CET","time":"2026-12-16T23:33:35Z"}));
        assert_eq!(view("{SET}3")["control"], json!({"tag":"SET","time":null}));
        assert_eq!(view("{mcp}1")["control"], json!({"tag":"MCP","time":null}));
    }

    #[test]
    fn message_and_other_frame_json() {
        let m = serde_json::to_value(frame_view(reception(
            1,
            Payload::Message {
                dest: "123".into(),
                text: "hello".into(),
            },
        )))
        .unwrap();
        assert_eq!(
            (m["kind"].as_str(), m["dest"].as_str(), m["text"].as_str()),
            (Some("message"), Some("123"), Some("hello"))
        );
        assert!(m.get("hops").is_none());
        let o = serde_json::to_value(frame_view(reception(
            1,
            Payload::Other {
                kind: 'T',
                text: "x".into(),
            },
        )))
        .unwrap();
        assert_eq!(
            (o["kind"].as_str(), o["type_char"].as_str()),
            (Some("other"), Some("T"))
        );
    }

    #[test]
    fn path_json() {
        let route = Route {
            calls: vec!["BRV".into(), "ECH".into(), "OWN".into()],
            count: 3,
            first_seen: T,
            last_seen: T,
            hops: vec![
                None,
                Some(HopSignal {
                    signal: Signal { rssi: -137, snr: -19 },
                    seen: T,
                }),
            ],
            kinds: KindCounts {
                message: 0,
                position: 1,
                hey: 2,
                control: 0,
                other: 0,
            },
            internet: 1,
        };
        assert_eq!(
            serde_json::to_value(path_view(route)).unwrap(),
            json!({"calls":["BRV","ECH","OWN"],"count":3,"first_seen":"2026-11-13T10:15:03Z","last_seen":"2026-11-13T10:15:03Z",
                   "hops":[{"from":"BRV","to":"ECH","rssi":null,"snr":null,"signal_seen":null},
                           {"from":"ECH","to":"OWN","rssi":-137,"snr":-19,"signal_seen":"2026-11-13T10:15:03Z"}],
                   "kinds":{"message":0,"position":1,"hey":2,"control":0,"other":0},"internet":1})
        );
    }

    #[test]
    fn snapshot_and_frame_messages() {
        let window = vec![reception(1, hey()), reception(2, hey())];
        let v = serde_json::to_value(snapshot(&View::default(), vec![node()], &window)).unwrap();
        assert_eq!(v["type"], "snapshot");
        assert_eq!(
            v["view"],
            json!({"limit":30,"kinds":["message","position","hey","control","other"],"copies":true})
        );
        assert_eq!(v["frames"].as_array().unwrap().len(), 2);
        assert_eq!(v["links"].as_array().unwrap().len(), 2);
        assert_eq!(v["paths"][0]["count"], 2);

        let f = serde_json::to_value(frame_added(reception(3, hey()), vec![Uuid::from_u128(1)], &window[1..])).unwrap();
        assert_eq!(
            (f["type"].as_str(), f["frame"]["id"].as_str()),
            (Some("frame"), Some("00000000-0000-0000-0000-000000000003"))
        );
        assert_eq!(f["dropped"], json!(["00000000-0000-0000-0000-000000000001"]));
        assert_eq!(f["paths"][0]["count"], 1);
    }

    #[test]
    fn chat_message_json() {
        let first = reception(
            1,
            Payload::Message {
                dest: "123".into(),
                text: "hello".into(),
            },
        );
        let copy = Reception {
            id: Uuid::from_u128(2),
            copy: 2,
            path: vec!["BRV".into(), "ALF".into(), "OWN".into()],
            ..first.clone()
        };
        let m = ChatMessage {
            first,
            copies: vec![copy],
        };
        let v = serde_json::to_value(chat_event(&Target::Channel("123".into()), &m, Some("BRV"))).unwrap();
        assert_eq!(v["type"], "chat");
        assert_eq!(v["target"], "channel:123");
        let msg = &v["message"];
        assert_eq!(msg["key"], "00000000-0000-0000-0000-000000000001");
        assert_eq!(
            (msg["dest"].as_str(), msg["text"].as_str(), msg["own"].as_bool()),
            (Some("123"), Some("hello"), Some(true))
        );
        assert_eq!(msg["receptions"].as_array().unwrap().len(), 2);
        assert_eq!(msg["receptions"][1]["path"], json!(["BRV", "ALF", "OWN"]));
        assert_eq!(msg["receptions"][0]["rssi"], -137);
    }

    #[test]
    fn chat_search_json() {
        let first = reception(
            1,
            Payload::Message {
                dest: "OWN".into(),
                text: "hello".into(),
            },
        );
        let m = ChatMessage { first, copies: vec![] };
        let search = Search::parse(Some("hel"), Some("text")).unwrap();
        let v = serde_json::to_value(chat_search_body(&search, &[m], false, Some("OWN"))).unwrap();
        assert_eq!((v["query"].as_str(), v["more"].as_bool()), (Some("hel"), Some(false)));
        assert_eq!(v["fields"], json!(["text"]));
        let msg = &v["messages"][0];
        assert_eq!(msg["text"], "hello");
        assert_eq!(msg["receptions"].as_array().unwrap().len(), 1);
        let origin = msg["origin"].as_str().unwrap();
        assert_eq!(
            msg["conversation"],
            json!({"target": format!("callsign:{origin}"), "label": origin})
        );
    }

    #[test]
    fn chat_bodies() {
        let tabs = serde_json::to_value(chat_tabs_body(
            &[Target::Broadcast, Target::Channel("123".into())],
            vec!["123".into()],
        ))
        .unwrap();
        assert_eq!(
            tabs,
            json!({"tabs":[{"target":"broadcast","label":"all"},{"target":"channel:123","label":"123"}],"node_groups":["123"]})
        );
        let targets = serde_json::to_value(chat_targets_body(vec![TargetInfo {
            target: Target::Callsign("A1A".into()),
            messages: 2,
            last_seen: Some(T),
        }]))
        .unwrap();
        assert_eq!(
            targets,
            json!({"targets":[{"target":"callsign:A1A","label":"A1A","kind":"callsign","messages":2,"last_seen":"2026-11-13T10:15:03Z"}]})
        );
        let page = serde_json::to_value(chat_page_body(&Target::Broadcast, &[], true, None)).unwrap();
        assert_eq!(page, json!({"target":"broadcast","messages":[],"more":true}));
    }

    #[test]
    fn client_view_messages() {
        let m = ClientMessage::parse(r#"{"type":"view","limit":null,"kinds":["hey"],"copies":false}"#).unwrap();
        assert_eq!(
            m.request().unwrap(),
            Request::View(View {
                limit: None,
                kinds: vec![Kind::Hey],
                copies: false
            })
        );
        assert!(
            ClientMessage::parse(r#"{"type":"view","limit":10,"kinds":["x"],"copies":true}"#)
                .unwrap()
                .request()
                .is_err()
        );
        assert!(
            ClientMessage::parse(r#"{"type":"view","limit":0,"kinds":[],"copies":true}"#)
                .unwrap()
                .request()
                .is_err()
        );
        assert!(ClientMessage::parse(r#"{"type":"zoom"}"#).is_err());
        let chat = ClientMessage::parse(r#"{"type":"chat","target":"channel:123"}"#).unwrap();
        assert_eq!(
            chat.request().unwrap(),
            Request::Chat(Some(Target::Channel("123".into())))
        );
        let none = ClientMessage::parse(r#"{"type":"chat","target":null}"#).unwrap();
        assert_eq!(none.request().unwrap(), Request::Chat(None));
        assert!(
            ClientMessage::parse(r#"{"type":"chat","target":"x"}"#)
                .unwrap()
                .request()
                .is_err()
        );
        assert!(ClientMessage::parse(r#"{"type":"view","limit":1,"kinds":[],"copies":true,"x":1}"#).is_err());
    }
}
