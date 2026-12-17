import { render, screen, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { it, expect, vi } from 'vitest';
import type { PairSessionHttp } from '../../../lib/services/pair-session';
import { HubError } from '../../../lib/services/http';
import NetworkPairScreen from './NetworkPairScreen.svelte';

function open(get: PairSessionHttp['get'], post = vi.fn()) {
  const result = render(NetworkPairScreen, { http: { get, post }, hub: { pairSession: null } });
  return { ...result, post };
}
it('follows a conflict through PIN and replacement, reporting unmatched keys', async () => {
  const get = vi
    .fn()
    .mockResolvedValue({ stage: 'choose', candidates: [{ index: 3, name: 'Bedroom' }] });
  const post = vi
    .fn()
    .mockRejectedValueOnce(
      new HubError('http', 'Conflict', {
        status: 409,
        data: { stage: 'pin_required', started_by: 'app' },
      }),
    )
    .mockResolvedValueOnce({
      stage: 'paired',
      device_name: 'TV',
      activities: [{ id: '4', name: 'Watch', replaces: '2', suggest: 'replace' }],
    })
    .mockResolvedValueOnce({ stage: 'done', result: { kept: ['Mute'] } });
  const view = open(get, post);
  await userEvent.click(await screen.findByText('Bedroom'));
  expect(post.mock.calls[0][1].candidate).toBe(3);
  await userEvent.type(await screen.findByRole('textbox'), '0123{Enter}');
  expect(post.mock.calls[1][1].pin).toBe('0123');
  await userEvent.click(await screen.findByRole('button', { name: 'Save' }));
  expect(post.mock.calls[2][1]).toEqual({
    client: 'app',
    action: 'finish',
    name: 'TV',
    activities: [{ id: '4', mode: 'replace', replaces: '2' }],
  });
  expect(await screen.findByText(/Mute/)).toBeVisible();
  view.unmount();
  expect(post).toHaveBeenCalledTimes(3);
});
it.each(['app', 'remote:1'])('cancels only a session owned by the app (%s)', async (started_by) => {
  const { unmount, post } = open(
    vi.fn().mockResolvedValue({ stage: 'listening', started_by }),
    vi.fn().mockResolvedValue({ stage: 'idle' }),
  );
  await waitFor(() => expect(screen.getByText(/Accept the request/)).toBeVisible());
  unmount();
  expect(post).toHaveBeenCalledTimes(started_by === 'app' ? 1 : 0);
});
it('explains a 404', async () => {
  open(vi.fn().mockRejectedValue(new HubError('http', 'Missing', { status: 404 })));
  expect(await screen.findByText(/cannot search the network/)).toBeVisible();
});
