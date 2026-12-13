<script lang="ts">
  import Button from '../../lib/components/Button.svelte';
  import ListGroup from '../../lib/components/ListGroup.svelte';
  import ListRow from '../../lib/components/ListRow.svelte';
  import ScreenTitle from '../../lib/components/ScreenTitle.svelte';
  import SectionLabel from '../../lib/components/SectionLabel.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { forgetHubOrigin, isTauriShell, savedHubOrigin } from '../../lib/platform/shell-hub';
  import { getAuth } from '../../lib/services/auth.svelte';
  import { getHub } from '../../lib/services/hub.svelte';

  const auth = getAuth();
  const hub = getHub();
  // In the apps the Hub is chosen on the connect screen; this is the way back to it on phones,
  // which have no menu bar.
  const hubOrigin = isTauriShell() ? savedHubOrigin() : null;
  let signingOut = $state(false);

  async function signOut(): Promise<void> {
    if (!auth) return;
    signingOut = true;
    try {
      await auth.signOut();
    } finally {
      signingOut = false;
    }
  }

  async function switchHub(): Promise<void> {
    await auth?.windows?.cancel();
    forgetHubOrigin();
    location.reload();
  }
</script>

<ScreenTitle title={t('nav.settings')} />
{#if auth?.notice}<p role="status">{auth.notice}</p>{/if}

{#if auth?.login || hubOrigin}
  <section class="group">
    <SectionLabel id="settings-account" label={t('auth.account')} />
    <ListGroup labelledby="settings-account">
      {#if hubOrigin}
        <ListRow
          title={hub.snapshot?.hub.hub_name ?? t('terms.hub')}
          subtitle={hubOrigin.replace(/^https?:\/\//, '')}
        >
          {#snippet trailing()}
            <Button variant="text" size="small" onclick={switchHub}>
              {t('auth.switch_hub')}
            </Button>
          {/snippet}
        </ListRow>
      {/if}
      {#if auth?.login}
        <ListRow
          title={t('auth.signed_in_as', { name: auth.login.username })}
          subtitle={auth.login.role}
        >
          {#snippet trailing()}
            <Button variant="text" size="small" loading={signingOut} onclick={signOut}>
              {t('auth.sign_out')}
            </Button>
          {/snippet}
        </ListRow>
      {/if}
    </ListGroup>
  </section>
{/if}

<style>
  .group {
    margin-top: var(--space-5);
  }
</style>
