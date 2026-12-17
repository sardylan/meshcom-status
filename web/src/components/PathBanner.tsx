import { Fragment } from 'react';

import { ago, clock, controlSummary, hopKind, INTERNET_COLOR, KIND_LABEL, pathKey, reportSummary, signalText, snrColor } from '../lib/format';
import type { HopKind } from '../lib/format';
import { useLive } from '../lib/live';
import { pathsThrough } from '../lib/mapdata';
import type { FrameView, KindsView, NodeView, PathView } from '../lib/types';
import type { Selection } from './MapView';
import { Call, CallList } from './Call';

function role(i: number, calls: string[], nodes: Record<string, NodeView>): string {
  if (i === 0) return 'origin';
  if (nodes[calls[i] as string]?.own) return 'this node, receiver';
  if (i === calls.length - 1) return 'last relay';
  return `relay ${i}`;
}

function nodeInfo(n: NodeView | undefined): string {
  if (!n) return 'unknown node';
  const p = n.position;
  const pos = p ? `${p.lat.toFixed(4)}, ${p.lon.toFixed(4)}${p.alt_m != null ? ` · ${p.alt_m} m` : ''}` : 'no position';
  return [pos, n.hw != null ? `hw ${n.hw}` : null, n.firmware ? `fw ${n.firmware}` : null, `seen ${ago(n.last_seen)}`].filter(Boolean).join(' · ');
}

function Kinds({ kinds }: { kinds: KindsView }) {
  return (
    <div>
      {(Object.keys(kinds) as (keyof KindsView)[])
        .filter((k) => kinds[k] > 0)
        .map((k) => (
          <span key={k} className={`badge k-${k}`}>
            {KIND_LABEL[k]} {kinds[k]}
          </span>
        ))}
    </div>
  );
}

export function FrameTitle({ f }: { f: FrameView }) {
  if (f.kind !== 'message' && f.kind !== 'control') return <Call call={f.origin} />;
  const dest = f.dest === '' || f.dest === '*' || f.dest == null ? 'all' : f.dest;
  return (
    <>
      <Call call={f.origin} /> → <Call call={dest} />
    </>
  );
}

export function frameSummary(f: FrameView): string {
  switch (f.kind) {
    case 'message':
      return f.text ?? '';
    case 'position': {
      const p = f.position;
      return p ? [`${p.lat.toFixed(4)}, ${p.lon.toFixed(4)}${p.alt_m != null ? ` · ${p.alt_m} m` : ''}`, ...reportSummary(f.report)].join(' · ') : '';
    }
    case 'control':
      return controlSummary(f.control, f.text ?? '');
    case 'hey':
      return `HEY beacon${f.neighbours != null ? ` · reports ${f.neighbours} neighbours` : ''}`;
    default:
      return `type ${f.type_char ?? '?'}: ${f.text ?? ''}`;
  }
}

interface Props {
  path: PathView;
  selection: Selection;
  onClose: () => void;
  onSelectPath: (key: string) => void;
  onFocusNode: (call: string) => void;
}

export function PathBanner({ path, selection, onClose, onSelectPath, onFocusNode }: Props) {
  const live = useLive();
  const calls = path.calls;
  const seg = selection.segment;
  const alternatives = seg ? pathsThrough(live.paths, seg.from, seg.to) : [];
  const f = selection.frame;
  const hops = calls.length - 1;
  const firstHop: HopKind =
    f && pathKey(f.path) === pathKey(calls) ? (f.route.kind === 'internet' ? 'internet' : 'radio') : hopKind(path.internet, path.count);
  return (
    <section className="banner" aria-live="polite" onWheel={(e) => e.stopPropagation()}>
      <header>
        <b>
          Path · {hops} hop{hops === 1 ? '' : 's'}
        </b>
        <button className="close" title="Close" aria-label="Close" onClick={onClose}>
          ×
        </button>
      </header>
      <div className="route">
        <CallList calls={calls} sep=" → " />
      </div>
      <div className="meta">
        seen {path.count}× · last {ago(path.last_seen)}
        {path.first_seen ? ` · first ${ago(path.first_seen)}` : ''}
      </div>
      <Kinds kinds={path.kinds} />
      {f && (
        <div className="frame-ref">
          <span className={`badge k-${f.kind}`}>{KIND_LABEL[f.kind]}</span>
          <FrameTitle f={f} /> · {clock(f.received_at)}
          <br />
          {frameSummary(f)}
        </div>
      )}
      <h3>Nodes and hops</h3>
      <ol className="steps">
        {calls.map((call, i) => {
          const node = live.nodes[call];
          const hop = path.hops[i];
          const measured = hop?.snr !== null && hop?.snr !== undefined;
          const kind: HopKind = i === 0 ? firstHop : 'radio';
          const next = <Call call={calls[i + 1] as string} />;
          return (
            <Fragment key={`${call}-${i}`}>
              <li className={`node${node?.own ? ' own' : ''}`} onClick={() => onFocusNode(call)}>
                <span className="num">{i + 1}</span>
                <span className="call">
                  <Call call={call} />
                  <span className="role">{role(i, calls, live.nodes)}</span>
                </span>
                <span className="info">{nodeInfo(node)}</span>
              </li>
              {i < calls.length - 1 && (
                <li
                  className={`hop${measured || kind === 'internet' ? '' : ' unmeasured'}`}
                  style={{ borderLeftColor: kind === 'internet' ? INTERNET_COLOR : snrColor(hop?.snr) }}
                >
                  {kind === 'internet' ? (
                    <>
                      ↓ {next} received the frame of <Call call={call} /> from the internet and put it on the radio
                    </>
                  ) : (
                    <>
                      ↓ {next} {kind === 'mixed' ? `received ${path.internet} of ${path.count} frames from the internet, the others heard by radio from` : 'heard'}{' '}
                      <Call call={call} />: {signalText(hop?.rssi, hop?.snr)}
                      {measured ? ` (${ago(hop?.signal_seen)})` : ''}
                    </>
                  )}
                </li>
              )}
            </Fragment>
          );
        })}
      </ol>
      {seg && alternatives.length > 1 && (
        <>
          <h3>
            All {alternatives.length} paths through <Call call={seg.from} /> → <Call call={seg.to} />
          </h3>
          <ul className="alts">
            {alternatives.map((a) => {
              const key = pathKey(a.calls);
              return (
                <li key={key} className={key === selection.key ? 'current' : ''} onClick={() => onSelectPath(key)}>
                  <span className="route-text">
                    <CallList calls={a.calls} sep=" → " />
                  </span> <span className="meta">· {a.count}× · {ago(a.last_seen)}</span>
                </li>
              );
            })}
          </ul>
        </>
      )}
    </section>
  );
}
