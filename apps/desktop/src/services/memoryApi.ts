import { ClipboardItem } from '../types.ts';
import type { HardwareProfile } from '../components/models/HardwareProfileSelector';

function isTauriEnv(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

async function callTauri<T>(cmd: string, args?: Record<string, unknown>): Promise<T | null> {
  if (!isTauriEnv()) return null;
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(cmd, args);
}

export async function pinMemoryItem(
  content: string,
  sourceLabel?: string | null
): Promise<ClipboardItem | null> {
  const trimmed = content.trim();
  if (!trimmed) return null;
  return callTauri<ClipboardItem>('pin_memory_item', {
    content: trimmed,
    sourceLabel: sourceLabel ?? null,
  });
}

export async function listPinnedMemories(): Promise<ClipboardItem[]> {
  return (await callTauri<ClipboardItem[]>('list_pinned_memories')) ?? [];
}

export async function unpinMemoryItem(id: string): Promise<boolean> {
  return (await callTauri<boolean>('unpin_memory_item', { id })) ?? false;
}

export async function getHardwareProfile(): Promise<HardwareProfile> {
  return (await callTauri<HardwareProfile>('get_hardware_profile')) ?? 'standard';
}

export async function setHardwareProfile(profile: HardwareProfile): Promise<HardwareProfile> {
  return (await callTauri<HardwareProfile>('set_hardware_profile', { profile })) ?? profile;
}

export async function getWatcherStatus(): Promise<number> {
  return (await callTauri<number>('get_watcher_status')) ?? 0;
}

export function buildAskHistory(
  messages: { sender: 'user' | 'assistant'; text: string; isStreaming?: boolean; routingPrompt?: unknown }[],
  maxTurns = 4
): [string, string][] {
  const turns: [string, string][] = [];
  for (let i = 0; i < messages.length; i += 1) {
    const m = messages[i];
    if (m.sender !== 'user' || !m.text.trim()) continue;
    const next = messages[i + 1];
    if (!next || next.sender !== 'assistant' || next.isStreaming || next.routingPrompt || !next.text.trim()) {
      continue;
    }
    turns.push([m.text.trim().slice(0, 320), next.text.trim().slice(0, 480)]);
  }
  return turns.slice(-maxTurns);
}
