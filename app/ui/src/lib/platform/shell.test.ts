import { describe, expect, it, vi } from 'vitest';
import { normalizeHubOrigin, ShellSocket } from './shell';

describe('normalizeHubOrigin', () => {
  it.each([
    ['10.0.0.5', 'http://10.0.0.5:8089'],
    [' hub.local:8090 ', 'http://hub.local:8090'],
    ['http://10.0.0.5:8089/', 'http://10.0.0.5:8089'],
    ['https://hub.example', 'https://hub.example'],
  ])('%s becomes %s', (input, expected) => {
    expect(normalizeHubOrigin(input)).toBe(expected);
  });

  it.each(['', '   ', 'ftp://hub', 'http://'])('rejects %j', (input) => {
    expect(normalizeHubOrigin(input)).toBeNull();
  });
});

type Listener = (message: { type: string; data: unknown }) => void;

function fakePlugin(connect: () => Promise<unknown>) {
  return { connect: vi.fn(connect) } as unknown as ConstructorParameters<typeof ShellSocket>[1];
}

function fakeConnection() {
  let listener: Listener = () => undefined;
  return {
    send: vi.fn(() => Promise.resolve()),
    disconnect: vi.fn(() => Promise.resolve()),
    addListener: (cb: Listener) => {
      listener = cb;
      return () => undefined;
    },
    emit: (message: { type: string; data: unknown }) => listener(message),
  };
}

describe('ShellSocket', () => {
  it('opens, delivers text frames and reports the close frame', async () => {
    const conn = fakeConnection();
    const socket = new ShellSocket(
      'ws://hub/ws',
      fakePlugin(() => Promise.resolve(conn)),
    );
    const onopen = vi.fn();
    const onmessage = vi.fn();
    const onclose = vi.fn();
    Object.assign(socket, { onopen, onmessage, onclose });
    expect(socket.readyState).toBe(0);

    await vi.waitFor(() => expect(onopen).toHaveBeenCalled());
    expect(socket.readyState).toBe(1);
    socket.send('{"type":"ping"}');
    expect(conn.send).toHaveBeenCalledWith('{"type":"ping"}');

    conn.emit({ type: 'Text', data: '{"type":"snapshot"}' });
    expect((onmessage.mock.calls[0][0] as MessageEvent).data).toBe('{"type":"snapshot"}');

    conn.emit({ type: 'Close', data: { code: 4001, reason: 'bye' } });
    expect(socket.readyState).toBe(3);
    expect((onclose.mock.calls[0][0] as CloseEvent).code).toBe(4001);
  });

  it('reports a failed connection as error then close', async () => {
    const socket = new ShellSocket(
      'ws://hub/ws',
      fakePlugin(() => Promise.reject(new Error('x'))),
    );
    const onerror = vi.fn();
    const onclose = vi.fn();
    Object.assign(socket, { onerror, onclose });
    await vi.waitFor(() => expect(onclose).toHaveBeenCalled());
    expect(onerror).toHaveBeenCalled();
    expect((onclose.mock.calls[0][0] as CloseEvent).code).toBe(1006);
  });

  it('closes a connection that opens after close() was called', async () => {
    const conn = fakeConnection();
    const socket = new ShellSocket(
      'ws://hub/ws',
      fakePlugin(() => Promise.resolve(conn)),
    );
    const onopen = vi.fn();
    const onclose = vi.fn();
    Object.assign(socket, { onopen, onclose });
    socket.close();
    await vi.waitFor(() => expect(onclose).toHaveBeenCalled());
    expect(conn.disconnect).toHaveBeenCalled();
    expect(onopen).not.toHaveBeenCalled();
  });
});
