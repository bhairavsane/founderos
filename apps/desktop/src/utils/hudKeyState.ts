export type HUDMode = 'search' | 'ask' | 'clipboard';

export interface HUDKeyStateSnapshot {
  mode: HUDMode;
  drawerOpen: boolean;
  drawerIndex: number;
  actionCount: number;
  hasSelection: boolean;
  hasPinnedContext: boolean;
  resultsCount: number;
  selectedIndex: number;
}

export type HUDKeyCommand =
  | { type: 'noop'; preventDefault: boolean }
  | { type: 'open_drawer'; preventDefault: true }
  | { type: 'close_drawer'; preventDefault: true }
  | { type: 'move_drawer_index'; index: number; preventDefault: true }
  | { type: 'run_drawer_action'; actionIndex: number; preventDefault: true }
  | { type: 'move_result'; index: number; preventDefault: true }
  | { type: 'open_selected'; preventDefault: true }
  | { type: 'clear_context_or_mode'; preventDefault: true }
  | { type: 'hide_hud'; preventDefault: true };

export function resolveHUDKeyTransition(
  state: HUDKeyStateSnapshot,
  key: string
): HUDKeyCommand {
  if (state.drawerOpen) {
    if (key === 'Escape' || key === 'Tab') {
      return { type: 'close_drawer', preventDefault: true };
    }
    if (key === 'ArrowDown' && state.actionCount > 0) {
      return {
        type: 'move_drawer_index',
        index: Math.min(state.drawerIndex + 1, state.actionCount - 1),
        preventDefault: true,
      };
    }
    if (key === 'ArrowUp' && state.actionCount > 0) {
      return {
        type: 'move_drawer_index',
        index: Math.max(state.drawerIndex - 1, 0),
        preventDefault: true,
      };
    }
    if (key === 'Enter' && state.actionCount > 0) {
      return { type: 'run_drawer_action', actionIndex: state.drawerIndex, preventDefault: true };
    }
    const digit = Number(key);
    if (key.length === 1 && digit >= 1 && digit <= state.actionCount) {
      return { type: 'run_drawer_action', actionIndex: digit - 1, preventDefault: true };
    }
    return { type: 'noop', preventDefault: false };
  }

  if (key === 'Tab') {
    if (state.mode === 'search' && state.hasSelection) {
      return { type: 'open_drawer', preventDefault: true };
    }
    return { type: 'noop', preventDefault: true };
  }

  if (key === 'Escape') {
    if (state.hasPinnedContext || state.mode !== 'search') {
      return { type: 'clear_context_or_mode', preventDefault: true };
    }
    return { type: 'hide_hud', preventDefault: true };
  }

  if (state.mode !== 'search') {
    return { type: 'noop', preventDefault: false };
  }

  if (key === 'ArrowDown' && state.resultsCount > 0) {
    const nextIdx = state.selectedIndex < 0 ? 0 : Math.min(state.selectedIndex + 1, state.resultsCount - 1);
    return { type: 'move_result', index: nextIdx, preventDefault: true };
  }
  if (key === 'ArrowUp' && state.resultsCount > 0) {
    const nextIdx = Math.max(state.selectedIndex - 1, 0);
    return { type: 'move_result', index: nextIdx, preventDefault: true };
  }
  if (key === 'Enter' && state.hasSelection) {
    return { type: 'open_selected', preventDefault: true };
  }
  return { type: 'noop', preventDefault: false };
}
