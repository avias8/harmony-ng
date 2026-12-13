<script lang="ts">
  import { untrack } from 'svelte';
  import Button from '../../lib/components/Button.svelte';
  import TextField from '../../lib/components/TextField.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { SignInError } from '../../lib/services/auth';

  /**
   * The sign-in card shown in place of the screen while the Hub refuses the app (docs/UI_DESIGN.md
   * 7.7). A wrong password is an inline error. On success the Hub store reconnects with the new
   * token and the shell shows the screen again.
   */
  interface Props {
    signIn: (username: string, password: string) => Promise<void>;
    /** The Hub's name, when known. */
    hubName?: string;
    pickPassword?: () => Promise<[string, string] | null>;
  }

  let { signIn, hubName, pickPassword }: Props = $props();

  let username = $state(untrack(() => (pickPassword ? 'admin' : '')));
  let password = $state('');
  let busy = $state(false);
  let error = $state<string | null>(null);

  async function autofill() {
    if (!pickPassword || busy) return;
    const request = pickPassword;
    busy = true;
    error = null;
    try {
      const selected = await request();
      if (selected?.[1] && request === pickPassword) {
        username = selected[0] || username;
        password = selected[1];
      }
    } catch {
      error = t('auth.autofill_unavailable');
    } finally {
      busy = false;
    }
  }

  function messageFor(failure: unknown): string {
    if (failure instanceof SignInError) {
      switch (failure.reason) {
        case 'invalid':
          return t('auth.invalid');
        case 'locked':
          return t('auth.locked', { count: Math.max(1, Math.ceil(failure.retryAfter ?? 2)) });
        case 'unreachable':
          return t('auth.unreachable');
        default:
          return t('auth.failed', { error: failure.message });
      }
    }
    return t('auth.failed', {
      error: failure instanceof Error ? failure.message : String(failure),
    });
  }

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (busy || !username.trim() || !password) return;
    busy = true;
    error = null;
    try {
      await signIn(username.trim(), password);
      password = '';
    } catch (failure) {
      error = messageFor(failure);
    } finally {
      busy = false;
    }
  }
</script>

<section class="card" aria-labelledby="sign-in-title">
  <h1 id="sign-in-title" class="title" tabindex="-1">{t('auth.title')}</h1>
  <p class="body">{hubName ? `${hubName} · ${t('auth.body')}` : t('auth.body')}</p>

  <form class="form" onsubmit={submit} autocomplete="on" novalidate>
    <TextField
      label={t('auth.username')}
      bind:value={username}
      name="username"
      autocomplete="username"
      autocorrect="off"
      enterkeyhint="next"
      autocapitalize="none"
      spellcheck={false}
      required
    />
    <TextField
      label={t('auth.password')}
      type="password"
      bind:value={password}
      name="password"
      autocomplete="current-password"
      autocapitalize="none"
      autocorrect="off"
      spellcheck={false}
      enterkeyhint="go"
      showPasswordLabel={t('actions.show_password')}
      hidePasswordLabel={t('actions.hide_password')}
      error={error ?? undefined}
      required
    />
    {#if pickPassword}
      <Button variant="tonal" onclick={autofill} disabled={busy}>{t('auth.autofill')}</Button>
    {/if}
    <Button type="submit" size="large" loading={busy} disabled={!username.trim() || !password}>
      {t('auth.submit')}
    </Button>
  </form>
</section>

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    max-width: 420px;
    margin: var(--space-6) auto 0;
    padding: var(--space-6) var(--space-5);
    border-radius: var(--radius-card);
    background: var(--card);
  }

  .title {
    margin: 0;
    color: var(--text);
    font-size: var(--size-screen-title);
    font-weight: 500;
    outline: none;
  }

  .body {
    margin: 0;
    color: var(--text-variant);
    font-size: var(--size-body);
  }

  .form {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    margin-top: var(--space-2);
  }
</style>
