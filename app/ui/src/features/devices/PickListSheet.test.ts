import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { mockHubHttp } from '../../test/mock-hub-http';
import type { PluginPairStatus } from '../../lib/services/types';
import { pickedIds, writePicked } from './pick-list';
import PickListSheet from './PickListSheet.svelte';

type Get = (path: string) => Promise<unknown>;
type Post = (path: string, body: Record<string, unknown>) => Promise<unknown>;

function renderSheet(value: string, replies: PluginPairStatus[]) {
  const http = mockHubHttp<Get, Post>(
    async () => ({}),
    async () => replies.shift() ?? { ok: true, stage: 'waiting' },
  );
  const onpick = vi.fn();
  render(PickListSheet, {
    http,
    open: true,
    pluginId: 'demo',
    title: 'Find consoles',
    pairing: { supported: true, type: 'listen' },
    value,
    port: 80,
    onpick,
    onclose: vi.fn(),
    pollMs: 1,
  });
  return { http, onpick };
}

const found: PluginPairStatus = {
  ok: true,
  stage: 'done',
  config: {},
  items: [
    { id: '192.0.2.1', label: 'Console one', detail: '192.0.2.1' },
    { id: '192.0.2.3', label: 'Console three' },
    { id: 'a, b', label: 'Not storable' },
  ],
};

describe('writePicked', () => {
  it('reads ids with and without groups', () => {
    expect(pickedIds('a, b; left=c d; right=e')).toEqual(['a', 'b', 'c', 'd', 'e']);
  });

  it('leaves the value as typed when nothing changes', () => {
    expect(writePicked('left=a b', new Set(['b', 'a']))).toBe('left=a b');
  });

  it('keeps groups and adds new ids at the end, outside them', () => {
    expect(writePicked('left=a, b; right=c', new Set(['a', 'c', 'd']))).toBe('left=a; right=c; d');
    expect(writePicked('', new Set(['a', 'b']))).toBe('a, b');
    expect(writePicked('a', new Set())).toBe('');
  });
});

describe('PickListSheet', () => {
  it('shows saved and found together and changes the value only on use', async () => {
    const { http, onpick } = renderSheet('192.0.2.1, 192.0.2.2', [
      { ok: true, stage: 'listening' },
      found,
    ]);
    const one = await screen.findByRole('switch', { name: 'Console one' });
    expect(one).toBeChecked();
    const three = screen.getByRole('switch', { name: 'Console three' });
    expect(three).not.toBeChecked();
    const missing = screen.getByRole('switch', { name: '192.0.2.2' });
    expect(missing).toBeChecked();
    expect(missing).toHaveAccessibleDescription('Saved, not found this time');
    expect(screen.queryByRole('switch', { name: 'Not storable' })).toBeNull();
    expect(http.post.mock.calls.map((call) => call[1])).toEqual([
      { id: 'demo', action: 'start', port: 80 },
      { id: 'demo', action: 'status' },
    ]);

    await userEvent.click(three);
    expect(onpick).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole('button', { name: 'Use selection' }));
    expect(onpick).toHaveBeenCalledWith('192.0.2.1, 192.0.2.2, 192.0.2.3');
  });

  it('keeps the saved ids when the search fails', async () => {
    renderSheet('192.0.2.2', [{ ok: false, stage: 'error', message: 'Nothing answered' }]);
    expect(await screen.findByRole('alert')).toHaveTextContent('Nothing answered');
    expect(screen.getByRole('switch', { name: '192.0.2.2' })).toBeChecked();
  });
});
