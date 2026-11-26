import { useState, useEffect, useRef, useCallback } from 'react';
import type { Modality, SearchPhase, SearchResultItem } from '../types';
import { searchStream } from '../services/api';
import {
  applySearchStreamEvent,
  EMPTY_STREAM_SNAPSHOT,
  isCurrentStreamEvent,
  resetForEmptyQuery,
  type StreamHookSnapshot,
} from '../utils/mergeSearchResults';

interface UseTwoPhaseSearchOptions {
  query: string;
  modality?: Modality | 'all';
  onSettledWithResults?: (query: string) => void;
}

export interface TwoPhaseSearchState {
  results: SearchResultItem[];
  selectedId: string | null;
  setSelectedId: (id: string | null, lockCursor?: boolean) => void;
  lockCursor: () => void;
  phase: SearchPhase;
  isSemanticPending: boolean;
  semanticOffline: boolean;
}

export function useTwoPhaseSearch({
  query,
  modality = 'all',
  onSettledWithResults,
}: UseTwoPhaseSearchOptions): TwoPhaseSearchState {
  const [snapshot, setSnapshot] = useState<StreamHookSnapshot>(EMPTY_STREAM_SNAPSHOT);
  const snapshotRef = useRef<StreamHookSnapshot>(EMPTY_STREAM_SNAPSHOT);
  const activeRequestIdRef = useRef(0);
  const isCursorLockedRef = useRef(false);
  const lockTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const settledCbRef = useRef(onSettledWithResults);
  settledCbRef.current = onSettledWithResults;

  const commit = useCallback((next: StreamHookSnapshot) => {
    snapshotRef.current = next;
    setSnapshot(next);
  }, []);

  const setSelectedId = useCallback(
    (id: string | null, lockCursor = true) => {
      if (lockCursor && id !== null) isCursorLockedRef.current = true;
      commit({ ...snapshotRef.current, selectedId: id });
    },
    [commit]
  );

  const lockCursor = useCallback(() => {
    isCursorLockedRef.current = true;
  }, []);

  useEffect(() => {
    let cancelled = false;
    const reqId = ++activeRequestIdRef.current;
    if (lockTimerRef.current) {
      clearTimeout(lockTimerRef.current);
      lockTimerRef.current = null;
    }
    isCursorLockedRef.current = false;

    const trimmed = query.trim();
    if (!trimmed) {
      commit(resetForEmptyQuery());
      void searchStream('', reqId, modality, () => {}).catch(() => {});
      return () => {
        cancelled = true;
        activeRequestIdRef.current += 1;
      };
    }

    commit({
      ...snapshotRef.current,
      phase: 'searching',
      isSemanticPending: true,
      semanticOffline: false,
    });

    searchStream(trimmed, reqId, modality, (event) => {
      if (cancelled || !isCurrentStreamEvent(activeRequestIdRef.current, event)) return;
      const next = applySearchStreamEvent(
        snapshotRef.current,
        activeRequestIdRef.current,
        modality,
        isCursorLockedRef.current,
        event
      );
      commit(next);
      if (event.type === 'phase1' && next.results.length > 0) {
        lockTimerRef.current = setTimeout(() => {
          if (!cancelled && activeRequestIdRef.current === reqId) isCursorLockedRef.current = true;
        }, 150);
      }
      if ((event.type === 'phase2' || event.type === 'done') && next.results.length > 0) {
        settledCbRef.current?.(trimmed);
      }
    }).catch(() => {
      if (!cancelled && activeRequestIdRef.current === reqId) {
        commit({ ...snapshotRef.current, phase: 'complete', isSemanticPending: false });
      }
    });

    return () => {
      cancelled = true;
      activeRequestIdRef.current += 1;
      if (lockTimerRef.current) {
        clearTimeout(lockTimerRef.current);
        lockTimerRef.current = null;
      }
    };
  }, [query, modality, commit]);

  return {
    results: snapshot.results,
    selectedId: snapshot.selectedId,
    setSelectedId,
    lockCursor,
    phase: snapshot.phase,
    isSemanticPending: snapshot.isSemanticPending,
    semanticOffline: snapshot.semanticOffline,
  };
}
