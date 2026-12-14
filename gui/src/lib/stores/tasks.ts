import { writable, derived } from 'svelte/store';
import { api, type TaskDto, type TaskStats } from '$lib/api/client';

export const tasks = writable<TaskDto[]>([]);
export const tasksLoading = writable(false);
export const tasksError = writable<string | null>(null);

export const stats = derived(tasks, ($tasks): TaskStats => ({
  total: $tasks.length,
  running: $tasks.filter(t => t.status === 'running' || t.status === 'starting').length,
  stopped: $tasks.filter(t => t.status === 'stopped').length,
  crashed: $tasks.filter(t => t.status === 'crashed').length,
}));

// Keep a slow response from an earlier poll (or daemon) from overwriting a
// newer result. Explicit refreshes take precedence over background polling.
let latestRequest = 0;
let pending = false;

export async function loadTasks(silent = false) {
  if (silent && pending) return;
  const request = ++latestRequest;
  pending = true;
  if (!silent) {
    tasksLoading.set(true);
    tasksError.set(null);
  }
  try {
    const list = await api.tasks.list();
    if (request !== latestRequest) return;
    tasks.set(list);
    tasksError.set(null);
  } catch (e) {
    if (request === latestRequest) tasksError.set(String(e));
  } finally {
    if (request === latestRequest) {
      pending = false;
      tasksLoading.set(false);
    }
  }
}

export async function refreshTask(id: string) {
  try {
    const updated = await api.tasks.get(id);
    tasks.update(list => list.map(t =>
      t.config.id === id ? updated : t
    ));
  } catch { /* ignore */ }
}

export async function removeTask(id: string) {
  try {
    await api.tasks.remove(id);
    tasks.update(list => list.filter(t => t.config.id !== id));
  } catch (e) {
    tasksError.set(String(e));
    throw e;
  }
}

// Poll for status updates every 2 seconds (silent — no loading flash)
export function startPolling(): () => void {
  const interval = setInterval(() => loadTasks(true), 2000);
  return () => clearInterval(interval);
}
