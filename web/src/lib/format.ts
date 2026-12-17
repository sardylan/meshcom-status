import type { ConnectionSource, ConnectionView, ControlView, FrameHeader, PositionReport, Route } from './types';

export function ago(iso: string | null | undefined, now: number = Date.now()): string {
  if (!iso) return '—';
  const s = Math.max(0, Math.round((now - Date.parse(iso)) / 1000));
  if (s < 60) return `${s} s ago`;
  if (s < 3600) return `${Math.round(s / 60)} min ago`;
  if (s < 86400) return `${Math.round(s / 3600)} h ago`;
  return `${Math.round(s / 86400)} d ago`;
}

export const clock = (iso: string): string =>
  new Date(iso).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' });

export const signalText = (rssi: number | null | undefined, snr: number | null | undefined): string =>
  snr === null || snr === undefined ? 'not measured' : `${rssi} dBm, SNR ${snr} dB`;

export const SNR_COLORS = {
  great: '#1a9850',
  good: '#66bd63',
  fair: '#e6a817',
  poor: '#f46d43',
  bad: '#d73027',
  none: '#6b7280',
};

export function snrColor(snr: number | null | undefined): string {
  if (snr === null || snr === undefined) return SNR_COLORS.none;
  if (snr >= 5) return SNR_COLORS.great;
  if (snr >= 0) return SNR_COLORS.good;
  if (snr >= -7) return SNR_COLORS.fair;
  if (snr >= -14) return SNR_COLORS.poor;
  return SNR_COLORS.bad;
}

export const KIND_LABEL: Record<string, string> = { message: 'MSG', position: 'POS', hey: 'HEY', control: 'CTL', other: '…' };

const present = (parts: (string | false | undefined)[]): string[] => parts.filter((p): p is string => typeof p === 'string');

export function reportSummary(r: PositionReport | undefined): string[] {
  if (!r) return [];
  const label = r.comment && r.name ? `${r.comment} (${r.name})` : (r.comment ?? r.name);
  return present([
    label,
    r.battery != null && `battery ${r.battery}%`,
    r.temperature != null && `${r.temperature} °C`,
    r.temperature2 != null && `${r.temperature2} °C (2nd sensor)`,
    r.humidity != null && `humidity ${r.humidity}%`,
    r.pressure != null && `${r.pressure} hPa`,
    r.qnh != null && `QNH ${r.qnh} hPa`,
    r.gas != null && `gas ${r.gas} kΩ`,
    r.co2 != null && `CO₂ ${r.co2} ppm`,
    r.neighbours != null && `${r.neighbours} neighbours`,
  ]);
}

export function reportDetails(r: PositionReport | undefined): string[] {
  if (!r) return [];
  return present([
    r.symbol && `APRS symbol ${r.symbol}`,
    r.qfe != null && `QFE ${r.qfe} hPa`,
    r.voltage != null && `${r.voltage} V`,
    r.current != null && `${r.current} mA`,
    r.groups && r.groups.length > 0 && `groups ${r.groups.join(', ')}`,
    r.digital && `digital inputs ${r.digital}`,
    r.version != null && `version ${r.version}`,
  ]);
}

export const INTERNET_COLOR = '#0e7490';

export type HopKind = 'radio' | 'internet' | 'mixed';

export const hopKind = (internet: number, count: number): HopKind => (internet === 0 ? 'radio' : internet >= count ? 'internet' : 'mixed');

export const byRadio = (l: { internet: number; count: number }): boolean => l.internet < l.count;

export const INTERNET_TITLE = 'Sent from an app, a web client or a server (no radio), put on the radio by a gateway';

export const routeText = (r: Route | undefined): string | null =>
  r?.kind === 'internet' ? `from the internet${r.gateway ? `, put on the radio by ${r.gateway}` : ''}` : null;

export function headerText(h: FrameHeader | undefined): string | null {
  if (!h) return null;
  return `${h.max_hop} hop${h.max_hop === 1 ? '' : 's'} left · ${h.gateway_handled ? 'handled by a gateway (uploaded or from the internet)' : 'radio only so far'}`;
}

const utcStamp = (iso: string): string => iso.replace('T', ' ').replace(/Z$/, ' UTC');

export function controlSummary(control: ControlView | undefined, text: string, local: (iso: string) => string = clock): string {
  switch (control?.tag) {
    case 'CET':
      return control.time ? `time beacon · ${utcStamp(control.time)} (${local(control.time)} local)` : `time beacon · ${text}`;
    case 'SET':
      return `hop settings · ${text}`;
    case 'MCP':
      return `remote command · ${text}`;
    default:
      return text;
  }
}

export const pathKey = (calls: string[]): string => calls.join('>');
export const linkKey = (from: string, to: string): string => `${from}\u0000${to}`;

export function qrzUrl(call: string): string | null {
  const base = call.trim().toUpperCase().split('-')[0] ?? '';
  if (!/^[A-Z0-9]{3,8}$/.test(base) || !/[0-9]/.test(base) || !/[A-Z]/.test(base)) return null;
  return `https://www.qrz.com/db/${base}`;
}

export function highlight(text: string, query: string): { text: string; match: boolean }[] {
  const q = query.trim().toLowerCase();
  if (!q) return [{ text, match: false }];
  const lower = text.toLowerCase();
  const parts: { text: string; match: boolean }[] = [];
  let at = 0;
  for (let i = lower.indexOf(q); i !== -1 && q.length; i = lower.indexOf(q, at)) {
    if (i > at) parts.push({ text: text.slice(at, i), match: false });
    parts.push({ text: text.slice(i, i + q.length), match: true });
    at = i + q.length;
  }
  if (at < text.length || parts.length === 0) parts.push({ text: text.slice(at), match: false });
  return parts;
}

export type NodeState = 'unknown' | 'none' | 'online' | 'partial' | 'offline';

export function nodeState(connections: ConnectionView[] | null): NodeState {
  if (connections === null) return 'unknown';
  if (connections.length === 0) return 'none';
  const up = connections.filter((c) => c.connected).length;
  return up === connections.length ? 'online' : up === 0 ? 'offline' : 'partial';
}

export const SOURCE_LABEL: Record<ConnectionSource, string> = { http: 'HTTP interface', console: 'net console', kiss: 'KISS' };

export function connectionsText(connections: ConnectionView[] | null): string {
  if (connections === null) return 'Connection to the node: unknown';
  if (connections.length === 0) return 'No node configured';
  return ['Connection to the node', ...connections.map((c) => `${SOURCE_LABEL[c.source]}: ${c.connected ? 'connected' : 'not connected'}`)].join('\n');
}
