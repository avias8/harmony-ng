<script lang="ts">
  // Proof of concept (roadmap 5.16): the shell's first screen when no Hub is chosen yet. It moves
  // into the real Hubs page with 5.11 and 5.13, and its texts into the catalogues then.
  import { onMount } from 'svelte';
  import Button from '../components/Button.svelte';
  import TextField from '../components/TextField.svelte';
  import {
    normalizeHubOrigin,
    saveHubOrigin,
    type DiscoveredHub,
    type ShellTransport,
  } from './shell';

  interface Props {
    transport: ShellTransport;
  }

  let { transport }: Props = $props();

  let hubs = $state<DiscoveredHub[]>([]);
  let searching = $state(false);
  let discoveryNote = $state('');
  let address = $state('');
  let error = $state('');
  let checking = $state<string | null>(null);

  async function search(): Promise<void> {
    searching = true;
    discoveryNote = '';
    try {
      hubs = await transport.discover(2500);
      if (hubs.length === 0) discoveryNote = 'No Hub answered. Enter its address below.';
    } catch (e) {
      discoveryNote =
        String(e) === 'unsupported'
          ? 'Finding Hubs is not available on this device yet. Enter the Hub’s address below.'
          : `Could not search the network: ${String(e)}`;
    } finally {
      searching = false;
    }
  }

  async function connect(origin: string): Promise<void> {
    error = '';
    checking = origin;
    try {
      const response = await transport.fetch(`${origin}/health`, {
        method: 'GET',
        signal: AbortSignal.timeout(5000),
      });
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      saveHubOrigin(origin);
      location.reload();
    } catch (e) {
      error = `No Harmony-NG Hub answered at ${origin} (${e instanceof Error ? e.message : String(e)}).`;
      checking = null;
    }
  }

  function connectTyped(event: SubmitEvent): void {
    event.preventDefault();
    const origin = normalizeHubOrigin(address);
    if (!origin) {
      error = 'Enter an address such as 192.168.1.20 or harmony-ng.local.';
      return;
    }
    void connect(origin);
  }

  // Keep browsing while the screen is open and nothing answered: a Hub that is booting, or the
  // first browse after the Local Network prompt, shows up a few seconds later.
  onMount(() => {
    let rounds = 0;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const loop = async (): Promise<void> => {
      await search();
      rounds += 1;
      if (hubs.length === 0 && rounds < 8) timer = setTimeout(() => void loop(), 4000);
    };
    void loop();
    return () => clearTimeout(timer);
  });
</script>

<main class="connect">
  <h1>Connect to a Hub</h1>

  <section aria-labelledby="found-title">
    <div class="row">
      <h2 id="found-title">On this network</h2>
      <Button variant="text" size="small" loading={searching} onclick={() => void search()}>
        Search again
      </Button>
    </div>
    {#if hubs.length > 0}
      <ul class="hubs">
        {#each hubs as hub (hub.id)}
          <li>
            <Button
              variant="tonal"
              class="hub"
              loading={checking === hub.origin}
              disabled={checking !== null}
              onclick={() => void connect(hub.origin)}
            >
              <span class="name">{hub.name}</span>
              <span class="meta">
                {hub.origin.replace('http://', '')}{hub.version ? ` · ${hub.version}` : ''}
              </span>
            </Button>
          </li>
        {/each}
      </ul>
    {:else if searching}
      <p class="note">Looking for Hubs…</p>
    {/if}
    {#if discoveryNote}<p class="note">{discoveryNote}</p>{/if}
  </section>

  <form onsubmit={connectTyped}>
    <TextField
      label="Hub address"
      bind:value={address}
      placeholder="192.168.1.20"
      autocapitalize="off"
      autocomplete="off"
      spellcheck={false}
      inputmode="url"
      error={error || undefined}
    />
    <Button type="submit" disabled={checking !== null}>Connect</Button>
  </form>
</main>

<style>
  .connect {
    max-width: 32rem;
    margin: 0 auto;
    padding: calc(env(safe-area-inset-top, 0px) + 1.5rem) 1rem
      calc(env(safe-area-inset-bottom, 0px) + 1.5rem);
    display: flex;
    flex-direction: column;
    gap: 1.5rem;
  }
  h1 {
    font-size: 1.5rem;
    margin: 0;
  }
  h2 {
    font-size: 1rem;
    margin: 0;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .hubs {
    list-style: none;
    margin: 0.75rem 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }
  .hubs :global(.hub) {
    width: 100%;
    justify-content: flex-start;
  }
  .name {
    font-weight: 600;
    margin-right: 0.5rem;
  }
  .meta,
  .note {
    opacity: 0.75;
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }
</style>
