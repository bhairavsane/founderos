import { isTauri } from './api';

export interface TapStatusPayload {
  port: number;
  token: string;
}

async function getInvoke() {
  if (!isTauri()) return null;
  const tauri = await import('@tauri-apps/api/core');
  return tauri.invoke;
}

export async function getTapStatus(): Promise<TapStatusPayload | null> {
  const invoke = await getInvoke();
  if (!invoke) return null;
  try {
    return await invoke<TapStatusPayload>('get_tap_status');
  } catch {
    return null;
  }
}

export async function syncLocalNotionCache(dbPath?: string): Promise<number> {
  const invoke = await getInvoke();
  if (!invoke) return 0;
  return invoke<number>('ingest_local_notion_cache', { dbPath: dbPath || null });
}

export async function pickArchiveFile(): Promise<string | null> {
  const invoke = await getInvoke();
  if (!invoke) return null;
  try {
    return await invoke<string | null>('pick_archive_file');
  } catch {
    return null;
  }
}

export async function importWorkExportZip(zipPath: string): Promise<number> {
  const invoke = await getInvoke();
  if (!invoke) return 0;
  return invoke<number>('ingest_export_archive', { zipPath });
}
