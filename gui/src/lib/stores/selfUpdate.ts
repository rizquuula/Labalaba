import { writable, derived, get } from 'svelte/store';
import { check, type Update } from '@tauri-apps/plugin-updater';
import { relaunch } from '@tauri-apps/plugin-process';
import { invoke } from '@tauri-apps/api/core';
import { BundleType, getBundleType } from '@tauri-apps/api/app';
import { resetConnection } from '$lib/api/client';
import { loadTasks } from './tasks';

export type InstallPhase = 'idle' | 'downloading' | 'installing' | 'error';

// The daemon tells us *that* an update exists (GithubUpdater → /api/update/*);
// this store owns the separate question of whether we can install it ourselves
// and the act of doing so. It lives here rather than in a component because two
// unrelated surfaces offer the action — the update modal and the Settings panel
// — and they are never mounted at the same time. Shipping the install flow in
// only one of them is exactly the bug this replaces.

/** The pending update, or null when this platform can't install in place. */
export const selfUpdate = writable<Update | null>(null);
export const manualUpdateHint = writable('');
export const installPhase = writable<InstallPhase>('idle');
export const downloaded = writable(0);
export const contentLength = writable(0);
export const installError = writable<string | null>(null);

export const installBusy = derived(
  installPhase,
  ($p) => $p === 'downloading' || $p === 'installing'
);

export const downloadPct = derived([downloaded, contentLength], ([$d, $c]) =>
  $c > 0 ? Math.min(100, Math.round(($d / $c) * 100)) : 0
);

/** Only offer the updater package when it matches the installed bundle. */
export async function probeSelfUpdate(): Promise<void> {
  if (get(installBusy)) return;
  selfUpdate.set(null);
  manualUpdateHint.set('');
  try {
    const bundle = await getBundleType();
    // The Windows updater artifact is NSIS. Mixing it with an MSI install
    // can leave two independent installations using the same task data.
    if (bundle === BundleType.Msi) {
      manualUpdateHint.set('Download the matching .msi from the release page to update the desktop app and daemon together.');
      return;
    }
    if (bundle === BundleType.Deb || bundle === BundleType.Rpm) {
      manualUpdateHint.set('Use your package manager to install the matching desktop package.');
      return;
    }
    if (![BundleType.Nsis, BundleType.AppImage, BundleType.App].includes(bundle)) return;
    selfUpdate.set(await check());
  } catch (e) {
    console.warn('Self-update unavailable; falling back to manual download:', e);
    selfUpdate.set(null);
  }
}

/** Clear transient install state so a reopened surface offers Install again. */
export function resetInstallState(): void {
  installPhase.set('idle');
  installError.set(null);
  downloaded.set(0);
  contentLength.set(0);
}

export async function installSelfUpdate(): Promise<void> {
  const update = get(selfUpdate);
  if (!update || get(installBusy)) return;

  installError.set(null);
  downloaded.set(0);
  contentLength.set(0);
  installPhase.set('downloading');

  let preparationStarted = false;
  try {
    await update.download((e) => {
      switch (e.event) {
        case 'Started':
          contentLength.set(e.data.contentLength ?? 0);
          break;
        case 'Progress':
          downloaded.update((n) => n + e.data.chunkLength);
          break;
      }
    });

    // Keep the daemon online until the plugin has verified the entire download.
    installPhase.set('installing');
    preparationStarted = true;
    await invoke('prepare_for_update');
    await update.install();

    // Windows exits inside install() and never reaches this line; macOS and
    // Linux install in place and need the restart requested explicitly.
    await relaunch();
  } catch (e) {
    installPhase.set('error');
    installError.set(e instanceof Error ? e.message : String(e));

    // Reconnect even if the saved port changed while the old daemon was running.
    if (preparationStarted) {
      try {
        await invoke('start_daemon');
        resetConnection();
        await loadTasks();
      } catch (restartErr) {
        installError.update(
          (m) => `${m} — and the daemon could not be restarted: ${restartErr}. Restart Labalaba.`
        );
      }
    }
  }
}
