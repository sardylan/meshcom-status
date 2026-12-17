import { Fragment } from 'react';
import { highlight, qrzUrl } from '../lib/format';

export function Highlighted({ text, query }: { text: string; query?: string }) {
  if (!query) return <>{text}</>;
  return (
    <>
      {highlight(text, query).map((p, i) => (p.match ? <mark key={i}>{p.text}</mark> : <Fragment key={i}>{p.text}</Fragment>))}
    </>
  );
}

export function Call({ call, query }: { call: string; query?: string }) {
  const href = qrzUrl(call);
  if (!href) return <Highlighted text={call} query={query} />;
  return (
    <a className="call-link" href={href} target="_blank" rel="noopener noreferrer" title={`${call.split('-')[0]} on QRZ.com`} onClick={(e) => e.stopPropagation()}>
      <Highlighted text={call} query={query} />
    </a>
  );
}

export function CallList({ calls, sep, query }: { calls: string[]; sep: string; query?: string }) {
  return (
    <>
      {calls.map((c, i) => (
        <Fragment key={`${c}-${i}`}>
          {i > 0 && sep}
          <Call call={c} query={query} />
        </Fragment>
      ))}
    </>
  );
}
