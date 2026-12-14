<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { api, resetConnection } from '$lib/api/client';
  import { loadTasks, tasksLoading } from '$lib/stores/tasks';

  interface DaemonStatus {
    running: boolean;
    port: number;
    autostart: boolean;
  }

  let status = $state<DaemonStatus | null>(null);
  let actionLabel = $state('');
  let error = $state('');
  let busy = $derived(!!actionLabel);
  let checking = $derived((!status && !error) || (!status?.running && $tasksLoading && !busy));
  let statusRequest = 0;
  const statusError = 'Could not check daemon status.';

  async function refreshStatus() {
    const request = ++statusRequest;
    const latest = await invoke<DaemonStatus>('daemon_status');
    if (request === statusRequest) status = latest;
    return latest;
  }

  async function pollStatus() {
    if (busy) return;
    try {
      await refreshStatus();
      if (error === statusError) error = '';
    } catch (e) {
      console.error('Failed to fetch daemon status:', e);
      if (!error) error = statusError;
    }
  }

  onMount(() => {
    void pollStatus();
    const interval = setInterval(pollStatus, 3000);
    return () => clearInterval(interval);
  });

  async function stopDaemon() {
    // The daemon may close the connection before replying. Verify the result.
    try {
      await api.daemon.shutdown();
    } catch { /* Check the listener below. */ }
    for (let i = 0; i < 20; i++) {
      await new Promise(resolve => setTimeout(resolve, 200));
      if (!(await refreshStatus()).running) return;
    }
    throw new Error('The daemon is still running. Try again.');
  }

  async function controlDaemon(action: 'start' | 'stop' | 'restart') {
    if (busy) return;
    actionLabel = { start: 'Starting…', stop: 'Stopping…', restart: 'Restarting…' }[action];
    error = '';
    try {
      if (action !== 'start') await stopDaemon();
      if (action !== 'stop') {
        await invoke('start_daemon');
        resetConnection();
        await refreshStatus();
        await loadTasks();
      }
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      actionLabel = '';
    }
  }
</script>

{#if error}
  <div class="daemon-error" role="alert">
    <span>{error}</span>
    <button class="btn" onclick={() => error = ''}>Dismiss</button>
  </div>
{/if}
<footer class="daemon-bar glass">
  <div class="status-section">
    <span
      class="status-dot"
      class:running={status?.running}
      class:pending={busy || checking}
      aria-hidden="true"
    ></span>
    <span class="status-label" aria-live="polite">
      {#if busy && actionLabel}
        {actionLabel}
      {:else if checking}
        Connecting…
      {:else if !status}
        Status unknown
      {:else if status.running}
        Daemon running
      {:else}
        Daemon stopped
      {/if}
    </span>
    {#if status}
      <span class="port-badge">Port {status.port}</span>
    {/if}
    {#if status?.autostart}
      <span class="autostart-badge">autostart</span>
    {/if}
  </div>

  <div class="controls">
    {#if !status?.running && !busy && !checking}
      <button class="btn btn-sm btn-primary" onclick={() => controlDaemon('start')} aria-label="Start daemon">
        Start
      </button>
    {/if}
    {#if status?.running && !busy}
      <button class="btn btn-sm" onclick={() => controlDaemon('restart')} aria-label="Restart daemon">
        Restart
      </button>
      <button class="btn btn-sm btn-danger" onclick={() => controlDaemon('stop')} aria-label="Stop daemon">
        Stop
      </button>
    {/if}
  </div>
</footer>

<style>
  .daemon-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 1.25rem;
    min-height: 42px;
    border-radius: 0;
    border-left: none;
    border-right: none;
    border-bottom: none;
    flex-shrink: 0;
    z-index: 50;
  }

  .status-section {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    min-width: 0;
  }

  .status-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--status-crashed);
    flex-shrink: 0;
    transition: background 0.2s;
  }

  .status-dot.running {
    background: var(--status-running);
  }

  .status-label {
    font-size: 0.75rem;
    font-weight: 500;
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .port-badge {
    font-size: 0.6875rem;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .autostart-badge {
    font-size: 0.625rem;
    font-weight: 600;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--text-muted);
    background: var(--bg-surface-hover);
    border: 1px solid var(--border-subtle);
    border-radius: 4px;
    padding: 1px 5px;
    white-space: nowrap;
  }

  .controls {
    display: flex;
    align-items: center;
    gap: 0.375rem;
    flex-shrink: 0;
  }

  .btn-sm {
    padding: 0.2rem 0.625rem;
    font-size: 0.75rem;
    line-height: 1.4;
  }

  .status-dot.pending { background: var(--status-starting); }

  .daemon-error {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    padding: 0.5rem 1.25rem;
    overflow-wrap: anywhere;
    overflow-y: auto;
    max-height: 25vh;
    font-size: 0.8125rem;
    color: var(--status-crashed);
    background: var(--bg-glass-strong);
  }

  @media (max-width: 490px) {
    .autostart-badge { display: none; }
    .daemon-bar { padding-inline: 0.75rem; flex-wrap: wrap; }
  }

  @media (max-width: 380px) {
    .port-badge { display: none; }
  }
</style>
