import type { FrameView } from './types';

export const COPY_WINDOW_MS = 600_000;

export interface FrameGroup {
  key: string;
  copies: FrameView[];
}

const time = (f: FrameView): number => Date.parse(f.received_at);

const byReception = (a: FrameView, b: FrameView): number => time(a) - time(b) || a.copy - b.copy || a.id.localeCompare(b.id);

export function groupCopies(frames: FrameView[]): FrameGroup[] {
  const ordered = [...frames].sort(byReception);
  const open = new Map<string, FrameGroup>();
  const groups: FrameGroup[] = [];
  for (const f of ordered) {
    const id = f.msg_id ? `${f.msg_id}\u0000${f.origin}` : undefined;
    const current = id ? open.get(id) : undefined;
    const first = current?.copies[0];
    if (current && first && time(f) - time(first) <= COPY_WINDOW_MS) {
      current.copies.push(f);
      continue;
    }
    const group = { key: f.id, copies: [f] };
    groups.push(group);
    if (id) open.set(id, group);
  }
  return groups.reverse();
}

export const groupOf = (groups: FrameGroup[], id: string | null): FrameGroup | undefined =>
  id === null ? undefined : groups.find((g) => g.copies.some((f) => f.id === id));
