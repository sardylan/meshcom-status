import type { FrameView } from './types';

export interface FrameGroup {
  key: string;
  copies: FrameView[];
}

const time = (f: FrameView): number => Date.parse(f.received_at);

const byReception = (a: FrameView, b: FrameView): number => time(a) - time(b) || a.copy - b.copy || a.id.localeCompare(b.id);

export function groupCopies(frames: FrameView[]): FrameGroup[] {
  const groups = new Map<string, FrameGroup>();
  for (const f of [...frames].sort(byReception)) {
    const group = groups.get(f.first_id);
    if (group) group.copies.push(f);
    else groups.set(f.first_id, { key: f.id, copies: [f] });
  }
  return [...groups.values()].reverse();
}

export const groupOf = (groups: FrameGroup[], id: string | null): FrameGroup | undefined =>
  id === null ? undefined : groups.find((g) => g.copies.some((f) => f.id === id));
