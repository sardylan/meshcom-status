import { describe, expect, it } from 'vitest';

import { DEFAULT_CONFIG, pageConfig } from './config';
import { ago, byRadio, connectionsText, controlSummary, headerText, nodeState, highlight, hopKind, qrzUrl, reportDetails, reportSummary, routeText, SNR_COLORS, snrColor } from './format';
import { along, bearing, geodesic, wheelPixels, wheelStep, type LonLat } from './geo';
import { basePaint } from '../components/MapPane';
import { CHAT_SEARCH_FIELDS, DEFAULT_AUTO_ZOOM, DEFAULT_OVERLAYS, parseSettings } from './settings';

describe('geo', () => {
  it('draws a great circle with continuous longitudes', () => {
    const pts = geodesic([-30.19, 10.23], [-30.02, 10.29]);
    expect(pts[0]?.[0]).toBeCloseTo(-30.19, 6);
    expect(pts[0]?.[1]).toBeCloseTo(10.23, 6);
    const last = pts[pts.length - 1] as LonLat;
    expect(last[0]).toBeCloseTo(-30.02, 6);
    expect(last[1]).toBeCloseTo(10.29, 6);
    expect(pts.length).toBeGreaterThanOrEqual(9);
    const across = geodesic([179, 0], [-179, 0]);
    across.slice(1).forEach((p, i) => expect(Math.abs(p[0] - (across[i] as LonLat)[0])).toBeLessThan(5));
  });

  it('returns the two ends for a zero-length line', () => {
    expect(geodesic([1, 2], [1, 2])).toEqual([[1, 2], [1, 2]]);
  });

  it('computes bearings', () => {
    expect(bearing([0, 0], [0, 1])).toBeCloseTo(0, 6);
    expect(bearing([0, 0], [1, 0])).toBeCloseTo(90, 6);
    expect(bearing([0, 0], [0, -1])).toBeCloseTo(180, 6);
    expect(bearing([0, 0], [-1, 0])).toBeCloseTo(270, 6);
  });

  it('finds the point and direction along a line', () => {
    const { point, bearing: b } = along([[0, 0], [0, 2]], 0.5);
    expect(point).toEqual([0, 1]);
    expect(b).toBeCloseTo(0, 6);
  });
});

describe('format', () => {
  it('links callsigns to QRZ.com without the SSID', () => {
    expect(qrzUrl('QX0ABC-11')).toBe('https://www.qrz.com/db/QX0ABC');
    expect(qrzUrl('qx0abc')).toBe('https://www.qrz.com/db/QX0ABC');
    expect(qrzUrl('QA1Z-7')).toBe('https://www.qrz.com/db/QA1Z');
  });

  it('does not link groups, broadcasts or junk', () => {
    expect(qrzUrl('all')).toBeNull();
    expect(qrzUrl('*')).toBeNull();
    expect(qrzUrl('12351')).toBeNull();
    expect(qrzUrl('')).toBeNull();
    expect(qrzUrl('?')).toBeNull();
    expect(qrzUrl('QX0ABC/P')).toBeNull();
  });

  it('describes ages', () => {
    const now = Date.parse('2026-11-18T12:00:00Z');
    expect(ago('2026-11-18T11:59:30Z', now)).toBe('30 s ago');
    expect(ago('2026-11-18T11:30:00Z', now)).toBe('30 min ago');
    expect(ago('2026-11-18T09:00:00Z', now)).toBe('3 h ago');
    expect(ago('2026-11-15T12:00:00Z', now)).toBe('3 d ago');
    expect(ago(null, now)).toBe('—');
  });

  it('colours by SNR', () => {
    expect(snrColor(null)).toBe(SNR_COLORS.none);
    expect(snrColor(10)).toBe(SNR_COLORS.great);
    expect(snrColor(-20)).toBe(SNR_COLORS.bad);
  });
});

describe('frame routes', () => {
  it('tells radio hops from internet hops', () => {
    expect(hopKind(0, 3)).toBe('radio');
    expect(hopKind(3, 3)).toBe('internet');
    expect(hopKind(1, 3)).toBe('mixed');
    expect(byRadio({ internet: 2, count: 2 })).toBe(false);
    expect(byRadio({ internet: 1, count: 2 })).toBe(true);
    expect(byRadio({ internet: 0, count: 2 })).toBe(true);
  });

  it('says where a frame came from', () => {
    expect(routeText({ kind: 'internet', gateway: 'QA0GW' })).toBe('from the internet, put on the radio by QA0GW');
    expect(routeText({ kind: 'internet' })).toBe('from the internet');
    expect(routeText({ kind: 'relayed' })).toBeNull();
    expect(routeText(undefined)).toBeNull();
  });
  it('describes the header', () => {
    expect(headerText({ flags: 0x83, last_hw: 3, max_hop: 3, gateway_handled: true })).toBe('3 hops left · handled by a gateway (uploaded or from the internet)');
    expect(headerText({ flags: 1, last_hw: null, max_hop: 1, gateway_handled: false })).toBe('1 hop left · radio only so far');
    expect(headerText(undefined)).toBeNull();
  });
});

describe('position reports', () => {
  it('summarises the sensors', () => {
    expect(reportSummary({ comment: 'Home', name: 'QA0A', battery: 5, temperature: 28.9, humidity: 40.2, qnh: 1005.4 })).toEqual([
      'Home (QA0A)',
      'battery 5%',
      '28.9 °C',
      'humidity 40.2%',
      'QNH 1005.4 hPa',
    ]);
    expect(reportSummary({ name: 'QA0A', battery: 0 })).toEqual(['QA0A', 'battery 0%']);
    expect(reportSummary(undefined)).toEqual([]);
  });
  it('lists the details', () => {
    expect(reportDetails({ symbol: '/#', groups: [1, 2], voltage: 4.1, digital: '10100000', version: 16 })).toEqual([
      'APRS symbol /#',
      '4.1 V',
      'groups 1, 2',
      'digital inputs 10100000',
      'version 16',
    ]);
    expect(reportDetails({ groups: [] })).toEqual([]);
  });
});

describe('control frames', () => {
  const local = () => 'L';
  it('shows a time beacon in UTC and local time', () => {
    expect(controlSummary({ tag: 'CET', time: '2026-12-16T23:33:35Z' }, '{CET}2026-12-16 23:33:35', local)).toBe('time beacon · 2026-12-16 23:33:35 UTC (L local)');
    expect(controlSummary({ tag: 'CET', time: null }, '{CET}bad', local)).toBe('time beacon · {CET}bad');
  });
  it('names the other tags', () => {
    expect(controlSummary({ tag: 'SET', time: null }, '{SET}3', local)).toBe('hop settings · {SET}3');
    expect(controlSummary({ tag: 'MCP', time: null }, '{MCP}x', local)).toBe('remote command · {MCP}x');
    expect(controlSummary(undefined, 'x', local)).toBe('x');
  });
});

describe('settings', () => {
  it('falls back to defaults on garbage', () => {
    const s = parseSettings('nonsense');
    expect(s.view).toBe('map');
    expect(s.limit).toBeNull();
    expect(s.overlays).toEqual(DEFAULT_OVERLAYS);
    expect(s.chatTabs).toEqual([]);
    expect(s.autoZoom).toEqual(DEFAULT_AUTO_ZOOM);
    expect(DEFAULT_AUTO_ZOOM).toEqual({ enabled: true, mode: 'last' });
  });

  it('reads the auto-zoom choice', () => {
    expect(parseSettings({ autoZoom: { enabled: false, mode: 'stations' } }).autoZoom).toEqual({ enabled: false, mode: 'stations' });
    expect(parseSettings({ autoZoom: { enabled: 'x', mode: 'nope' } }).autoZoom).toEqual(DEFAULT_AUTO_ZOOM);
  });

  it('keeps valid values and drops invalid ones', () => {
    const s = parseSettings({
      view: 'chat',
      limit: 'all',
      kinds: ['hey', 'nope'],
      copies: false,
      tab: 'legend',
      map: { lat: 39, lon: 9, zoom: 12 },
      overlays: { links: false, labels: 'x' },
      chatTabs: [{ target: 'channel:12351', label: '12351' }, { target: 3 }],
      chatActive: 'broadcast',
    });
    expect(s.view).toBe('chat');
    expect(s.limit).toBe('all');
    expect(s.kinds).toEqual(['hey']);
    expect(s.copies).toBe(false);
    expect(s.tab).toBe('legend');
    expect(s.map).toEqual({ lat: 39, lon: 9, zoom: 12 });
    expect(s.overlays).toEqual({ ...DEFAULT_OVERLAYS, links: false });
    expect(s.chatTabs).toEqual([{ target: 'channel:12351', label: '12351' }]);
    expect(parseSettings({ limit: -3 }).limit).toBeNull();
    expect(parseSettings({ map: { lat: 'x' } }).map).toBeNull();
  });
});

describe('chat search', () => {
  it('highlights every match, ignoring case', () => {
    expect(highlight('Hello hello', 'HEL')).toEqual([
      { text: 'Hel', match: true },
      { text: 'lo ', match: false },
      { text: 'hel', match: true },
      { text: 'lo', match: false },
    ]);
    expect(highlight('abc', 'x')).toEqual([{ text: 'abc', match: false }]);
    expect(highlight('abc', '  ')).toEqual([{ text: 'abc', match: false }]);
    expect(highlight('abc', 'abc')).toEqual([{ text: 'abc', match: true }]);
  });

  it('remembers the fields searched', () => {
    expect(parseSettings({}).chatSearchIn).toEqual(CHAT_SEARCH_FIELDS);
    expect(parseSettings({ chatSearchIn: ['relay', 'callsign', 'nope'] }).chatSearchIn).toEqual(['callsign', 'relay']);
    expect(parseSettings({ chatSearchIn: ['nope'] }).chatSearchIn).toEqual(CHAT_SEARCH_FIELDS);
    expect(parseSettings({ chatSearchIn: [] }).chatSearchIn).toEqual(CHAT_SEARCH_FIELDS);
  });
});

describe('config', () => {
  it('fills missing values with defaults', () => {
    expect(pageConfig(null)).toEqual(DEFAULT_CONFIG);
    const c = pageConfig({ apiPrefix: '/x', baseMaps: [] });
    expect(c.apiPrefix).toBe('/x');
    expect(c.baseMaps).toEqual(DEFAULT_CONFIG.baseMaps);
  });
});

describe('chat suggestions', () => {
  it('label a suggestion with the channel or callsign first', async () => {
    const { suggestionLabel } = await import('../components/ChatView');
    const now = Date.parse('2026-11-18T12:00:00Z');
    const channel = { target: 'channel:12351', label: '12351', kind: 'channel' as const, messages: 3, last_seen: '2026-11-18T11:58:00Z' };
    expect(suggestionLabel(channel, now)).toBe('12351 · 3 messages · 2 min ago');
    const dm = { target: 'callsign:QA0OWN-11', label: 'QA0OWN-11', kind: 'callsign' as const, messages: 1, last_seen: null };
    expect(suggestionLabel(dm, now)).toBe('QA0OWN-11 · 1 message');
  });
});

describe('dimmed base map', () => {
  it('is on by default and kept when stored', () => {
    expect(parseSettings({}).dimBase).toBe(true);
    expect(parseSettings({ dimBase: false }).dimBase).toBe(false);
    expect(parseSettings({ dimBase: 'no' }).dimBase).toBe(true);
  });

  it('darkens the raster only when on', () => {
    expect(basePaint(false)).toEqual({});
    const p = basePaint(true) ?? {};
    expect(p['raster-brightness-max']).toBeLessThan(1);
  });
});

describe('wheel zoom', () => {
  it('turns any wheel unit into pixels', () => {
    expect(wheelPixels(-100, 0)).toBe(-100);
    expect(wheelPixels(3, 1)).toBe(120);
    expect(wheelPixels(1, 2)).toBe(800);
  });

  it('zooms exactly one level per gesture, whatever its size', () => {
    expect(wheelStep(-100)).toBe(1);
    expect(wheelStep(-20)).toBe(1);
    expect(wheelStep(-240)).toBe(1);
    expect(wheelStep(5000)).toBe(-1);
    expect(wheelStep(120)).toBe(-1);
    expect(wheelStep(2)).toBe(0);
  });

});

describe('node connections', () => {
  const http = { source: 'http' as const, connected: true };
  const net = { source: 'console' as const, connected: false };

  it('sums up the connections to the node', () => {
    expect(nodeState(null)).toBe('unknown');
    expect(nodeState([])).toBe('none');
    expect(nodeState([http])).toBe('online');
    expect(nodeState([http, net])).toBe('partial');
    expect(nodeState([net])).toBe('offline');
  });

  it('lists every connection', () => {
    expect(connectionsText([http, net])).toBe('Connection to the node\nHTTP interface: connected\nnet console: not connected');
    expect(connectionsText([])).toBe('No node configured');
  });
});
