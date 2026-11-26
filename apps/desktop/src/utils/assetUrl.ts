import { convertFileSrc } from '@tauri-apps/api/core';

export function isLiveTauriWebview(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export function resolveLocalAssetUrl(filePath: string): string {
  if (/^https?:\/\//i.test(filePath) || filePath.startsWith('data:') || filePath.startsWith('blob:')) {
    return filePath;
  }
  try {
    return isLiveTauriWebview() ? convertFileSrc(filePath) : filePath;
  } catch {
    return filePath;
  }
}

export function parseTimestampSeconds(timestampOrPage?: string): number | null {
  if (!timestampOrPage) return null;
  const match = timestampOrPage.match(/(\d{1,2}):(\d{2})(?::(\d{2}))?/);
  if (!match) return null;
  if (match[3] !== undefined) {
    return Number(match[1]) * 3600 + Number(match[2]) * 60 + Number(match[3]);
  }
  return Number(match[1]) * 60 + Number(match[2]);
}
