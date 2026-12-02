import { SearchResultItem } from '../types.ts';
import { hideHud, openSourceFile, revealInFolder } from '../services/api';

export type HUDActionId =
  | 'open_file'
  | 'copy_excerpt'
  | 'copy_path'
  | 'open_parent_folder'
  | 'ask_ai';

export interface HUDActionDescriptor {
  id: HUDActionId;
  shortcut: string;
  label: string;
  hint: string;
}

export interface HUDActionOutcome {
  ok: boolean;
  message: string;
  closeDrawer: boolean;
  hideHud?: boolean;
  switchedToAsk?: boolean;
}

export interface HUDActionDeps {
  openFile?: (filePath: string) => Promise<void>;
  revealFolder?: (filePath: string) => Promise<void>;
  copyText?: (text: string) => Promise<void>;
  hideHud?: () => Promise<void>;
  onPinAskContext?: (hit: SearchResultItem) => void;
}

export function getHUDActions(hit: SearchResultItem | null): HUDActionDescriptor[] {
  if (!hit) return [];
  return [
    { id: 'open_file', shortcut: '1', label: 'Open File', hint: 'Enter' },
    { id: 'copy_excerpt', shortcut: '2', label: 'Copy Excerpt', hint: 'Snippet' },
    { id: 'copy_path', shortcut: '3', label: 'Copy Path', hint: 'Full path' },
    { id: 'open_parent_folder', shortcut: '4', label: 'Open Parent Folder', hint: 'Reveal' },
    { id: 'ask_ai', shortcut: '5', label: 'Ask AI about this', hint: 'Pin context' },
  ];
}

async function copyViaClipboard(text: string): Promise<void> {
  if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
    await navigator.clipboard.writeText(text);
    return;
  }
  throw new Error('Clipboard API is unavailable.');
}

function formatActionError(prefix: string, err: unknown): string {
  const detail = err instanceof Error ? err.message : String(err);
  return detail ? `${prefix}: ${detail}` : prefix;
}

export async function executeHUDAction(
  actionId: HUDActionId,
  hit: SearchResultItem | null,
  deps: HUDActionDeps = {}
): Promise<HUDActionOutcome> {
  if (!hit) {
    return { ok: false, message: 'No result selected.', closeDrawer: true };
  }
  const openFn = deps.openFile ?? openSourceFile;
  const revealFn = deps.revealFolder ?? revealInFolder;
  const copyFn = deps.copyText ?? copyViaClipboard;
  const hideFn = deps.hideHud ?? hideHud;

  try {
    switch (actionId) {
      case 'open_file': {
        await openFn(hit.filePath);
        await hideFn();
        return { ok: true, message: `Opened ${hit.fileName}`, closeDrawer: true, hideHud: true };
      }
      case 'copy_excerpt': {
        const excerpt = hit.snippet.trim();
        if (!excerpt) {
          return { ok: false, message: 'No excerpt available to copy.', closeDrawer: true };
        }
        await copyFn(excerpt);
        return { ok: true, message: 'Copied excerpt', closeDrawer: true };
      }
      case 'copy_path': {
        await copyFn(hit.filePath);
        return { ok: true, message: 'Copied path', closeDrawer: true };
      }
      case 'open_parent_folder': {
        await revealFn(hit.filePath);
        return { ok: true, message: 'Opened parent folder', closeDrawer: true };
      }
      case 'ask_ai': {
        deps.onPinAskContext?.(hit);
        return {
          ok: true,
          message: `Pinned ${hit.fileName} for Ask AI`,
          closeDrawer: true,
          switchedToAsk: true,
        };
      }
    }
  } catch (err: unknown) {
    return {
      ok: false,
      message: formatActionError('Action failed', err),
      closeDrawer: false,
    };
  }
}
