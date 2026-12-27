import { beforeEach, expect, test, vi } from 'vitest';

const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({
  invoke,
  isTauri: () => true,
  Channel: class { onmessage = (_: number) => {}; },
}));
vi.mock('@tauri-apps/api/app', () => ({ getVersion: async () => '0.1.0' }));
import { DAY, Updates } from './updates.svelte';

beforeEach(() => {
  invoke.mockReset();
  vi.useRealTimers();
});

test('a check nobody asked for is silent, also when it fails', async () => {
  vi.spyOn(console, 'error').mockImplementation(() => {});
  const updates = new Updates();
  invoke.mockRejectedValueOnce('offline');
  await updates.check(true);
  expect([updates.step, updates.problem]).toEqual(['idle', '']);
  invoke.mockResolvedValueOnce(null);
  await updates.check(true);
  expect(updates.step).toBe('idle');
});

test('a check the reader asked for answers', async () => {
  vi.spyOn(console, 'error').mockImplementation(() => {});
  const updates = new Updates();
  invoke.mockResolvedValueOnce(null);
  await updates.check();
  expect(updates.step).toBe('newest');
  invoke.mockRejectedValueOnce('offline');
  await updates.check();
  expect(updates.problem).toContain('GitHub');
});

test('downloads and installs only when told to, and keeps the download if installing fails', async () => {
  const updates = new Updates();
  invoke.mockResolvedValueOnce('0.2.0');
  await updates.check(true);
  expect([updates.next, updates.step]).toEqual(['0.2.0', 'idle']);
  expect(invoke).toHaveBeenCalledTimes(1);
  invoke.mockImplementationOnce(async (_: string, { on }: { on: { onmessage(share: number): void } }) => on.onmessage(0.5));
  await updates.download();
  expect([updates.share, updates.step]).toEqual([0.5, 'ready']);
  // The daily check must not lose what is downloaded.
  await updates.check(true);
  expect(invoke).toHaveBeenCalledTimes(2);
  invoke.mockRejectedValueOnce('no room');
  await updates.install();
  expect([updates.step, updates.problem]).toEqual(['ready', 'cho could not be replaced. no room.']);
});

test('checks when cho starts and then once a day', async () => {
  vi.useFakeTimers();
  invoke.mockResolvedValue(null);
  const updates = new Updates();
  await updates.start(true);
  expect(updates.current).toBe('0.1.0');
  expect(invoke).toHaveBeenCalledTimes(1);
  await vi.advanceTimersByTimeAsync(DAY);
  expect(invoke).toHaveBeenCalledTimes(2);
});
