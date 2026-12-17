export type Kind = 'message' | 'position' | 'hey' | 'control' | 'other';
export const KINDS: Kind[] = ['message', 'position', 'hey', 'control', 'other'];

export interface Position {
  lat: number;
  lon: number;
  alt_m?: number;
}

export type ConnectionSource = 'http' | 'console' | 'kiss';

export interface ConnectionView {
  source: ConnectionSource;
  connected: boolean;
}

export interface NodeView {
  call: string;
  own: boolean;
  position: Position | null;
  hw: number | null;
  firmware: string | null;
  frames: number;
  last_seen: string;
}

export interface LinkView {
  from: string;
  to: string;
  count: number;
  internet: number;
  last_seen: string;
  rssi: number | null;
  snr: number | null;
  signal_seen: string | null;
}

export interface PathHopView {
  from: string;
  to: string;
  rssi: number | null;
  snr: number | null;
  signal_seen: string | null;
}

export interface KindsView {
  message: number;
  position: number;
  hey: number;
  control: number;
  other: number;
}

export interface PathView {
  calls: string[];
  count: number;
  first_seen: string | null;
  last_seen: string | null;
  hops: PathHopView[];
  kinds: KindsView;
  internet: number;
}

export interface FrameView {
  id: string;
  received_at: string;
  source: string;
  msg_id?: string;
  copy: number;
  first_id: string;
  origin: string;
  relays: string[];
  path: string[];
  rssi: number | null;
  snr: number | null;
  hw: number | null;
  firmware: string | null;
  kind: Kind;
  dest?: string;
  text?: string;
  position?: Position;
  neighbours?: number;
  hops?: { hw: number; rssi: number; snr: number }[];
  type_char?: string;
  control?: ControlView;
  report?: PositionReport;
  route: Route;
  header?: FrameHeader;
}

export interface Route {
  kind: 'direct' | 'relayed' | 'internet';
  gateway?: string;
}

export interface FrameHeader {
  flags: number;
  last_hw: number | null;
  max_hop: number;
  gateway_handled: boolean;
}

export interface PositionReport {
  symbol?: string;
  comment?: string;
  name?: string;
  battery?: number;
  temperature?: number;
  temperature2?: number;
  humidity?: number;
  pressure?: number;
  qfe?: number;
  qnh?: number;
  gas?: number;
  co2?: number;
  voltage?: number;
  current?: number;
  neighbours?: number;
  groups?: number[];
  digital?: string;
  version?: number;
}

export type ControlTag = 'CET' | 'SET' | 'MCP';

export interface ControlView {
  tag: ControlTag;
  time: string | null;
}

export interface ViewChoice {
  limit: number | null;
  kinds: Kind[];
  copies: boolean;
}

export interface ChatReceptionView {
  id: string;
  received_at: string;
  source: string;
  relays: string[];
  path: string[];
  rssi: number | null;
  snr: number | null;
}

export interface ChatMessageView {
  key: string;
  msg_id?: string;
  received_at: string;
  origin: string;
  dest: string;
  text: string;
  own: boolean;
  hw: number | null;
  firmware: string | null;
  route: Route;
  receptions: ChatReceptionView[];
}

export interface ChatTab {
  target: string;
  label: string;
}

export interface ChatTargetView {
  target: string;
  label: string;
  kind: 'channel' | 'callsign' | 'broadcast';
  messages: number;
  last_seen: string | null;
}

export interface ChatPage {
  target: string;
  messages: ChatMessageView[];
  more: boolean;
}

export interface ChatSearchResult extends ChatMessageView {
  conversation: ChatTab | null;
}

export interface ChatSearchPage {
  query: string;
  fields: string[];
  messages: ChatSearchResult[];
  more: boolean;
}

export type ServerMessage =
  | { type: 'snapshot'; view: ViewChoice; nodes: NodeView[]; frames: FrameView[]; links: LinkView[]; paths: PathView[] }
  | { type: 'frame'; frame: FrameView; dropped: string[]; links: LinkView[]; paths: PathView[] }
  | { type: 'node'; node: NodeView }
  | { type: 'connections'; connections: ConnectionView[] }
  | { type: 'chat'; target: string; message: ChatMessageView }
  | { type: 'error'; detail: string };
