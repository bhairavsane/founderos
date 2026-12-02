import { ClipboardItem, ClipboardSearchEvent, ClipboardStatusPayload } from '../types.ts';

function isTauriEnv(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

async function callTauri<T>(cmd: string, args?: Record<string, unknown>): Promise<T | null> {
  if (!isTauriEnv()) return null;
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(cmd, args);
}

export async function getClipboardStatus(): Promise<ClipboardStatusPayload> {
  const res = await callTauri<ClipboardStatusPayload>('get_clipboard_status');
  return res ?? { status: 'active', paused: false, retentionDays: 7, reason: null };
}

export async function setClipboardPaused(paused: boolean): Promise<ClipboardStatusPayload> {
  const res = await callTauri<ClipboardStatusPayload>('set_clipboard_paused', { paused });
  return res ?? { status: paused ? 'paused' : 'active', paused, retentionDays: 7, reason: null };
}

export async function setClipboardRetention(days: number): Promise<ClipboardStatusPayload> {
  const res = await callTauri<ClipboardStatusPayload>('set_clipboard_retention', { days });
  return res ?? { status: 'active', paused: false, retentionDays: days >= 30 ? 30 : 7, reason: null };
}

export async function listClipboardItems(query = '', limit = 50): Promise<ClipboardItem[]> {
  return (await callTauri<ClipboardItem[]>('list_clipboard_items', { query, limit })) ?? [];
}

export async function deleteClipboardItem(id: string): Promise<boolean> {
  return (await callTauri<boolean>('delete_clipboard_item', { id })) ?? true;
}

export async function clearClipboardHistory(): Promise<number> {
  return (await callTauri<number>('clear_clipboard_history')) ?? 0;
}

export async function searchClipboardStream(
  query: string,
  requestId: number,
  onEvent: (event: ClipboardSearchEvent) => void
): Promise<void> {
  if (!isTauriEnv()) {
    onEvent({ type: 'phase1', requestId, items: [] });
    onEvent({ type: 'done', requestId });
    return;
  }
  const { invoke, Channel } = await import('@tauri-apps/api/core');
  const ch = new Channel<ClipboardSearchEvent>();
  ch.onmessage = (ev) => onEvent(ev);
  await invoke('search_clipboard_stream', { query, requestId, onEvent: ch });
}
