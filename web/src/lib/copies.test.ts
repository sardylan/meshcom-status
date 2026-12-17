import { describe, expect, it } from 'vitest';

import { groupCopies, groupOf } from './copies';
import type { FrameView } from './types';

const frame = (id: string, at: string, msg_id?: string, copy = 1, first_id = id): FrameView => ({
  id,
  first_id,
  received_at: `2026-11-19T${at}Z`,
  source: 'console',
  ...(msg_id ? { msg_id } : {}),
  copy,
  origin: 'QA0A',
  relays: [],
  path: ['QA0A', 'QA0OWN'],
  rssi: null,
  snr: null,
  hw: null,
  firmware: null,
  kind: 'message',
  route: { kind: 'direct' },
});

describe('copies', () => {
  it('groups copies by message ID, in order of reception, newest group first', () => {
    const frames = [frame('c', '10:00:20', 'M1', 3, 'a'), frame('x', '10:00:10', 'M2'), frame('b', '10:00:05', 'M1', 2, 'a'), frame('a', '10:00:00', 'M1')];
    const groups = groupCopies(frames);
    expect(groups.map((g) => [g.key, g.copies.map((f) => f.id)])).toEqual([
      ['x', ['x']],
      ['a', ['a', 'b', 'c']],
    ]);
  });

  it('keeps frames without a message ID apart', () => {
    expect(groupCopies([frame('a', '10:00:00'), frame('b', '10:00:01')]).map((g) => g.copies.length)).toEqual([1, 1]);
  });

  it('follows the stored link to the first reception, not the message ID', () => {
    const groups = groupCopies([frame('a', '10:00:00', 'M1'), frame('b', '10:30:00', 'M1', 2, 'a'), frame('c', '10:00:05', 'M1')]);
    expect(groups.map((g) => g.copies.map((f) => f.id))).toEqual([['c'], ['a', 'b']]);
  });

  it('keeps a copy whose first reception is outside the window as its own entry', () => {
    const groups = groupCopies([frame('b', '10:00:05', 'M1', 2, 'gone'), frame('c', '10:00:06', 'M1', 3, 'gone')]);
    expect(groups.map((g) => [g.key, g.copies.map((f) => f.id)])).toEqual([['b', ['b', 'c']]]);
  });

  it('orders copies received at the same instant by copy number', () => {
    const groups = groupCopies([frame('b', '10:00:00', 'M1', 2, 'a'), frame('a', '10:00:00', 'M1', 1)]);
    expect(groups[0]?.copies.map((f) => f.id)).toEqual(['a', 'b']);
  });

  it('finds the group of a frame', () => {
    const groups = groupCopies([frame('a', '10:00:00', 'M1'), frame('b', '10:00:05', 'M1', 2, 'a')]);
    expect(groupOf(groups, 'b')?.key).toBe('a');
    expect(groupOf(groups, 'z')).toBeUndefined();
    expect(groupOf(groups, null)).toBeUndefined();
  });

  it('is empty for no frames', () => {
    expect(groupCopies([])).toEqual([]);
  });
});
