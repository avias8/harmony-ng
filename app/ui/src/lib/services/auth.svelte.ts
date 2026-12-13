/**
 * The app's sign-in state for the active Hub: the kept login, sign-in and sign-out. Setting the
 * HTTP client's token makes the Hub store reconnect with it (hub.svelte.ts listens).
 */
import type { HubHttpClient } from './http';
import {
  revokeLogin,
  signIn,
  type CredentialStore,
  type LoginKind,
  type StoredLogin,
} from './auth';

export interface AuthSessionOptions {
  http: HubHttpClient;
  store: CredentialStore;
  /** Which Hub the kept login belongs to: its origin in the apps, `self` on the Hub's page. */
  hubKey: string;
  kind: LoginKind;
  /** Name of the access token the apps make; called at each sign-in. */
  tokenName?: () => string;
  pickPassword?: () => Promise<[string, string] | null>;
}

export class AuthSession {
  /** The kept login of this Hub; null when signed out or the Hub needs none. */
  login = $state<StoredLogin | null>(null);
  /** True after a sign-in that found authentication off on the Hub. */
  authOff = $state(false);

  constructor(private readonly options: AuthSessionOptions) {}

  get pickPassword() {
    return this.options.pickPassword;
  }

  /** Loads the kept login and gives its token to the HTTP client. Call before the app mounts. */
  async restore(): Promise<void> {
    let login: StoredLogin | null = null;
    try {
      login = await this.options.store.load(this.options.hubKey);
    } catch {
      // An unreadable store is a signed-out start: the sign-in card asks again.
    }
    this.login = login;
    this.options.http.setToken(login?.token ?? null);
  }

  /** Throws `SignInError`; on success the Hub store reconnects with the new token. */
  async signIn(username: string, password: string): Promise<void> {
    const { http, store, hubKey, kind, tokenName } = this.options;
    const previous = this.login;
    const result = await signIn(http, { username, password, kind, tokenName: tokenName?.() });
    if (result.authOff) {
      this.authOff = true;
      this.login = null;
      await store.remove(hubKey).catch(() => undefined);
      // The Hub needs no token: reconnect without one.
      http.setToken(null);
      return;
    }
    const login: StoredLogin = {
      token: result.token,
      tokenId: result.tokenId,
      username: result.username,
      role: result.role,
    };
    this.authOff = false;
    this.login = login;
    try {
      await store.save(hubKey, login);
    } catch {
      // Still signed in for this run; the next start asks again.
    }
    http.setToken(login.token);
    // The login this one replaces is of no use any more (usually already refused).
    if (previous && previous.token !== login.token) {
      void revokeLogin(http, previous);
    }
  }

  /** Deletes the login on the Hub when it answers, and forgets it here in every case. */
  async signOut(): Promise<void> {
    const { http, store, hubKey } = this.options;
    const login = this.login;
    this.login = null;
    await store.remove(hubKey).catch(() => undefined);
    if (login) await revokeLogin(http, login);
    http.setToken(null);
  }
}

let current: AuthSession | null = null;

/** Builds the app's session once, from main.ts. */
export function configureAuth(options: AuthSessionOptions): AuthSession {
  current = new AuthSession(options);
  return current;
}

/** The app's session; null before {@link configureAuth} (tests, the gallery). */
export function getAuth(): AuthSession | null {
  return current;
}
