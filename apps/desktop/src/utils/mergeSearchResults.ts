import type { Modality, SearchPhase, SearchResultItem, SearchStreamEvent } from '../types.ts';

export interface SelectionLockState {
  selectedId: string | null;
  isCursorLocked: boolean;
}

export interface MergeResult {
  mergedHits: SearchResultItem[];
  selectedId: string | null;
}

export interface StreamHookSnapshot {
  results: SearchResultItem[];
  selectedId: string | null;
  phase: SearchPhase;
  isSemanticPending: boolean;
  semanticOffline: boolean;
}

export const EMPTY_STREAM_SNAPSHOT: StreamHookSnapshot = {
  results: [],
  selectedId: null,
  phase: 'idle',
  isSemanticPending: false,
  semanticOffline: false,
};

export function isCurrentStreamEvent(activeRequestId: number, event: Pick<SearchStreamEvent, 'requestId'>): boolean {
  return event.requestId === activeRequestId;
}

export function applySearchStreamEvent(
  state: StreamHookSnapshot,
  activeRequestId: number,
  modality: Modality | 'all',
  isCursorLocked: boolean,
  event: SearchStreamEvent
): StreamHookSnapshot {
  if (!isCurrentStreamEvent(activeRequestId, event)) {
    return state;
  }
  if (event.type === 'phase1') {
    const filtered = event.hits.filter((h) => modality === 'all' || h.modality === modality);
    return {
      results: filtered,
      selectedId: filtered[0]?.id ?? null,
      phase: 'phase1',
      isSemanticPending: state.isSemanticPending,
      semanticOffline: state.semanticOffline,
    };
  }
  if (event.type === 'phase2') {
    const filtered = event.hits.filter((h) => modality === 'all' || h.modality === modality);
    const merged = mergePhase2Results(state.results, filtered, {
      selectedId: state.selectedId,
      isCursorLocked,
    });
    return {
      results: merged.mergedHits,
      selectedId: merged.selectedId,
      phase: 'complete',
      isSemanticPending: false,
      semanticOffline: state.semanticOffline,
    };
  }
  if (event.type === 'semanticUnavailable') {
    return { ...state, isSemanticPending: false, semanticOffline: true };
  }
  return { ...state, phase: 'complete', isSemanticPending: false };
}

export function resetForEmptyQuery(): StreamHookSnapshot {
  return { ...EMPTY_STREAM_SNAPSHOT };
}

function canonicalHitPath(filePath: string): string {
  return filePath.replace(/\\/g, '/').toLowerCase();
}

function contentCloneKey(hit: SearchResultItem): string {
  const snip = hit.snippet.replace(/\s+/g, ' ').trim().toLowerCase().slice(0, 120);
  if (!snip || snip.endsWith(': matching segment')) return canonicalHitPath(hit.filePath);
  return `${hit.fileName.toLowerCase()}::${snip}`;
}

export function mergePhase2Results(
  currentHits: SearchResultItem[],
  phase2Hits: SearchResultItem[],
  selectionState: SelectionLockState
): MergeResult {
  if (phase2Hits.length === 0) {
    return {
      mergedHits: currentHits,
      selectedId: resolvePreservedSelection(currentHits, selectionState.selectedId),
    };
  }

  const byId = new Map<string, SearchResultItem>();
  const byPath = new Map<string, SearchResultItem>();
  const byClone = new Map<string, SearchResultItem>();
  for (const hit of phase2Hits) {
    byId.set(hit.id, hit);
    byPath.set(canonicalHitPath(hit.filePath), hit);
    byClone.set(contentCloneKey(hit), hit);
  }

  const matchedIds = new Set<string>();
  const matchedPaths = new Set<string>();
  const matchedClones = new Set<string>();
  const updatedExisting: SearchResultItem[] = currentHits.map((cur) => {
    const pathKey = canonicalHitPath(cur.filePath);
    const cloneKey = contentCloneKey(cur);
    matchedPaths.add(pathKey);
    matchedClones.add(cloneKey);
    const sem = byId.get(cur.id) ?? byPath.get(pathKey) ?? byClone.get(cloneKey);
    if (!sem) return cur;
    matchedIds.add(sem.id);
    matchedIds.add(cur.id);
    return {
      ...cur,
      score: Math.max(cur.score, cur.score + sem.score),
      matchType: cur.matchType === 'vector_semantic' ? 'vector_semantic' : 'hybrid_fused',
      snippet: cur.snippet || sem.snippet,
      duplicateCount: Math.max(cur.duplicateCount ?? 1, sem.duplicateCount ?? 1),
    };
  });

  const netNew: SearchResultItem[] = [];
  for (const h of phase2Hits) {
    const pathKey = canonicalHitPath(h.filePath);
    const cloneKey = contentCloneKey(h);
    if (matchedIds.has(h.id) || matchedPaths.has(pathKey) || matchedClones.has(cloneKey)) continue;
    matchedPaths.add(pathKey);
    matchedClones.add(cloneKey);
    netNew.push(h);
  }
  netNew.sort((a, b) => b.score - a.score);
  const selectedId = resolvePreservedSelection([...updatedExisting, ...netNew], selectionState.selectedId);
  const selectedIndex = selectedId ? updatedExisting.findIndex((h) => h.id === selectedId) : -1;

  if (selectionState.isCursorLocked && selectedIndex >= 0) {
    // Freeze rows at or above the locked cursor so Phase 2 additions never hijack an imminent Enter.
    const frozenPrefix = updatedExisting.slice(0, selectedIndex + 1);
    const tail = [...updatedExisting.slice(selectedIndex + 1), ...netNew].sort((a, b) => b.score - a.score);
    return { mergedHits: [...frozenPrefix, ...tail], selectedId };
  }

  return {
    mergedHits: [...updatedExisting, ...netNew].sort((a, b) => b.score - a.score),
    selectedId,
  };
}

function resolvePreservedSelection(hits: SearchResultItem[], currentSelectedId: string | null): string | null {
  if (currentSelectedId && hits.some((h) => h.id === currentSelectedId)) return currentSelectedId;
  return hits[0]?.id ?? null;
}
