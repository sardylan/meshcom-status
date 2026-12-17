import { useEffect, useMemo, useState } from 'react';

import { CONFIG } from '../lib/config';
import { groupCopies, type FrameGroup } from '../lib/copies';
import { ago, byRadio, clock, headerText, INTERNET_COLOR, INTERNET_TITLE, KIND_LABEL, reportDetails, routeText, signalText, SNR_COLORS } from '../lib/format';
import { useLive } from '../lib/live';
import { saveSettings, settings, type PanelTab } from '../lib/settings';
import { KINDS, type FrameView, type Kind } from '../lib/types';
import { CallList, Call } from './Call';
import { FrameTitle, frameSummary } from './PathBanner';

function Filters() {
  const { view, setView } = useLive();
  const toggle = (k: Kind, on: boolean) => setView({ ...view, kinds: on ? KINDS.filter((x) => x === k || view.kinds.includes(x)) : view.kinds.filter((x) => x !== k) });
  return (
    <div className="filters">
      <div className="filter-row limit">
        <label>
          Show the last
          <select
            aria-label="Number of frames shown"
            value={view.limit === null ? 'all' : String(view.limit)}
            onChange={(e) => setView({ ...view, limit: e.target.value === 'all' ? null : Number(e.target.value) })}
          >
            {[...CONFIG.limits.map(String), 'all'].map((v) => (
              <option key={v} value={v}>
                {v}
              </option>
            ))}
          </select>
          frames
        </label>
        <label className="chip" title="Count every reception of a frame, not only the first">
          <input type="checkbox" checked={view.copies} onChange={(e) => setView({ ...view, copies: e.target.checked })} />
          copies
        </label>
      </div>
      <div className="filter-row" role="group" aria-label="Frame types">
        <span className="filter-label">Types</span>
        {KINDS.map((k) => (
          <label key={k} className={`chip k-${k}`}>
            <input type="checkbox" checked={view.kinds.includes(k)} onChange={(e) => toggle(k, e.target.checked)} />
            {k === 'other' ? 'other' : KIND_LABEL[k]}
          </label>
        ))}
      </div>
    </div>
  );
}

function via(f: FrameView) {
  return f.relays.length ? (
    <>
      via <CallList calls={f.relays} sep=", " />
    </>
  ) : (
    'direct'
  );
}

function CopyDetail({ f }: { f: FrameView }) {
  const hops = (f.hops ?? []).map((h, i) => ({ from: f.path[i] ?? '?', to: f.path[i + 1] ?? '?', text: `${h.rssi} dBm, SNR ${h.snr} dB` }));
  return (
    <div className="detail">
      path: <CallList calls={f.path} sep=" → " />
      <br />
      {f.msg_id ? `msg id ${f.msg_id} · ` : ''}from {f.source}
      <br />
      origin hw {f.hw ?? '—'} · fw {f.firmware ?? '—'}
      {routeText(f.route) && (
        <>
          <br />
          {routeText(f.route)}
        </>
      )}
      {headerText(f.header) && (
        <>
          <br />
          {headerText(f.header)}
        </>
      )}
      {reportDetails(f.report).length > 0 && (
        <>
          <br />
          {reportDetails(f.report).join(' · ')}
        </>
      )}
      {f.kind === 'position' && f.text && (
        <>
          <br />
          raw: <code>{f.text}</code>
        </>
      )}
      {hops.length > 0 && (
        <>
          <br />
          hop signals:
          <ul className="hops">
            {hops.map((h, i) => (
              <li key={i}>
                <Call call={h.from} /> → <Call call={h.to} />: {h.text}
              </li>
            ))}
          </ul>
        </>
      )}
    </div>
  );
}

interface GroupRowProps {
  group: FrameGroup;
  selectedId: string | null;
  fresh: boolean;
  onSelect: (f: FrameView | null) => void;
}

function GroupRow({ group, selectedId, fresh, onSelect }: GroupRowProps) {
  const first = group.copies[0] as FrameView;
  const chosen = group.copies.find((f) => f.id === selectedId);
  const shown = chosen ?? first;
  const many = group.copies.length > 1;
  return (
    <li className={`${chosen ? 'selected' : ''}${fresh ? ' fresh' : ''}`} onClick={() => onSelect(chosen ? null : first)}>
      <div className="head">
        <span className={`badge k-${first.kind}`}>{KIND_LABEL[first.kind]}</span>
        <span className="who">
          <FrameTitle f={first} />
        </span>
        {first.route.kind === 'internet' && (
          <span className="net" title={INTERNET_TITLE}>
            NET
          </span>
        )}
        {many && <span className="copy">received {group.copies.length}×</span>}
        <span className="time">{clock(first.received_at)}</span>
      </div>
      <div className="body">{frameSummary(first)}</div>
      <div className="via">
        {via(shown)} · {signalText(shown.rssi, shown.snr)}
      </div>
      {chosen && many && (
        <ol className="copies" aria-label="Copies, in order of reception">
          {group.copies.map((f, i) => (
            <li key={f.id}>
              <button
                type="button"
                className={f.id === chosen.id ? 'active' : ''}
                aria-pressed={f.id === chosen.id}
                onClick={(e) => {
                  e.stopPropagation();
                  onSelect(f);
                }}
              >
                <span className="n">#{i + 1}</span>
                <span className="t">{clock(f.received_at)}</span>
                <span className="v">
                  {via(f)} · {signalText(f.rssi, f.snr)}
                </span>
              </button>
            </li>
          ))}
        </ol>
      )}
      {chosen && <CopyDetail f={chosen} />}
    </li>
  );
}

function Legend() {
  const bars: [string, string][] = [
    [SNR_COLORS.great, '≥ 5 dB'],
    [SNR_COLORS.good, '0 … 5 dB'],
    [SNR_COLORS.fair, '−7 … 0 dB'],
    [SNR_COLORS.poor, '−14 … −7 dB'],
    [SNR_COLORS.bad, '< −14 dB'],
  ];
  return (
    <section className="tab legend">
      <h2>Links: B heard A (A → B), by last SNR</h2>
      <ul>
        {bars.map(([c, t]) => (
          <li key={t}>
            <i style={{ background: c }} />
            {t}
          </li>
        ))}
        <li>
          <i className="dashed" />
          signal not measured
        </li>
        <li>
          <i style={{ background: INTERNET_COLOR }} />
          from the internet: the gateway (B) got the frame of A, an app, a web client or a server, over the internet
        </li>
        <li>
          <i style={{ background: '#2563eb' }} />
          selected path / newest frame
        </li>
        <li>
          <i style={{ background: '#06b6d4' }} />
          paths through the segment under the mouse
        </li>
      </ul>
      <p className="hint">
        The map and the list show the last N frames that pass the filters (default {CONFIG.defaultLimit}); links and paths come from those frames only, nodes are
        always shown. Hover a segment to see every path through it; click it to open the most recent one. Click a frame to open its path. Base maps and overlays are
        chosen with the Layers button on the map.
      </p>
      <h2>Frames</h2>
      <ul>
        <li>
          <span className="badge k-message">MSG</span>text message (DM, group, broadcast)
        </li>
        <li>
          <span className="badge k-position">POS</span>position beacon
        </li>
        <li>
          <span className="badge k-hey">HEY</span>HEY beacon, with the signal of each hop
        </li>
        <li>
          <span className="badge k-control">CTL</span>control frame, not chat: {'{CET}'} time beacon (the time is UTC, despite the name), {'{SET}'} hop settings,{' '}
          {'{MCP}'} remote command
        </li>
        <li>
          <span className="net">NET</span>from the internet: sent from an app, a web client or a server, with no radio, and put on the radio by a gateway
          (the first relay)
        </li>
        <li>
          <span className="badge k-other">…</span>anything else
        </li>
        <li>
          <span className="copy">received 3×</span>the same frame heard 3 times, through different paths: open it to list the copies in order of reception and
          pick one to draw its path
        </li>
      </ul>
    </section>
  );
}

interface Props {
  selectedFrameId: string | null;
  onSelectFrame: (f: FrameView | null) => void;
  onFocusNode: (call: string) => void;
}

export function Panel({ selectedFrameId, onSelectFrame, onFocusNode }: Props) {
  const live = useLive();
  const [tab, setTab] = useState<PanelTab>(settings().tab);
  const [, tick] = useState(0);
  useEffect(() => {
    const t = setInterval(() => tick((n) => n + 1), 30000);
    return () => clearInterval(t);
  }, []);

  const groups = useMemo(() => groupCopies(live.frames), [live.frames]);
  const nodes = Object.values(live.nodes).sort((a, b) => Date.parse(b.last_seen) - Date.parse(a.last_seen));
  const placed = (call: string) => live.nodes[call]?.position != null;
  const drawn = live.links.filter((l) => placed(l.from) && placed(l.to)).length;
  const hidden = nodes.filter((n) => !n.position).length + (live.links.length - drawn);

  const choose = (t: PanelTab) => {
    setTab(t);
    saveSettings({ tab: t });
  };

  return (
    <aside id="panel">
      <section className="stats">
        <div>
          <b>{nodes.length}</b>
          <span>nodes</span>
        </div>
        <div>
          <b>{live.links.length}</b>
          <span>links</span>
        </div>
        <div>
          <b>{live.frames.length}</b>
          <span>frames</span>
        </div>
        <div>
          <b>{hidden}</b>
          <span>not on map</span>
        </div>
      </section>
      <nav className="tabs" role="tablist">
        {(['traffic', 'nodes', 'legend'] as const).map((t) => (
          <button key={t} role="tab" aria-selected={tab === t} onClick={() => choose(t)}>
            {t[0]!.toUpperCase() + t.slice(1)}
          </button>
        ))}
      </nav>
      {tab === 'traffic' && (
        <section className="tab">
          <Filters />
          <ul className="frames">
            {groups.map((g) => (
              <GroupRow
                key={g.key}
                group={g}
                selectedId={selectedFrameId}
                fresh={live.fresh !== null && g.copies.includes(live.fresh)}
                onSelect={onSelectFrame}
              />
            ))}
          </ul>
        </section>
      )}
      {tab === 'nodes' && (
        <section className="tab">
          <ul className="nodes">
            {nodes.map((n) => {
              const hears = live.links.filter((l) => l.to === n.call && byRadio(l)).length;
              const heardBy = live.links.filter((l) => l.from === n.call && byRadio(l)).length;
              return (
                <li key={n.call} className={`${n.own ? 'own' : ''} ${n.position ? '' : 'nopos'}`} onClick={() => onFocusNode(n.call)}>
                  <span className="call">
                    <Call call={n.call} />
                  </span>
                  <span className="ago">{ago(n.last_seen)}</span>
                  <span className="meta">
                    hears {hears} · heard by {heardBy}
                  </span>
                </li>
              );
            })}
          </ul>
        </section>
      )}
      {tab === 'legend' && <Legend />}
    </aside>
  );
}
