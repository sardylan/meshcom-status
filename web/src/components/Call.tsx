import { Fragment } from 'react';
import { qrzUrl } from '../lib/format';

export function Call({ call }: { call: string }) {
  const href = qrzUrl(call);
  if (!href) return <>{call}</>;
  return (
    <a className="call-link" href={href} target="_blank" rel="noopener noreferrer" title={`${call.split('-')[0]} on QRZ.com`} onClick={(e) => e.stopPropagation()}>
      {call}
    </a>
  );
}

export function CallList({ calls, sep }: { calls: string[]; sep: string }) {
  return (
    <>
      {calls.map((c, i) => (
        <Fragment key={`${c}-${i}`}>
          {i > 0 && sep}
          <Call call={c} />
        </Fragment>
      ))}
    </>
  );
}
