import { describe, test } from 'node:test';
import assert from 'node:assert/strict';
import {
  applySearchStreamEvent,
  EMPTY_STREAM_SNAPSHOT,
  mergePhase2Results,
  resetForEmptyQuery,
} from './mergeSearchResults.ts';
import type { SearchResultItem } from '../types.ts';

function hit(id: string, score: number, matchType: SearchResultItem['matchType'] = 'lexical_fts'): SearchResultItem {
  return {
    id,
    assetId: `asset-${id}`,
    fileName: `${id}.md`,
    filePath: `/docs/${id}.md`,
    modality: 'text',
    snippet: `Excerpt for ${id}`,
    score,
    matchType,
  };
}

describe('mergePhase2Results and stream state', () => {
  test('deduplicates by canonical item_id and upgrades matchType in place', () => {
    const p1 = [hit('a', 0.05), hit('b', 0.04)];
    const p2 = [hit('b', 0.016, 'vector_semantic'), hit('c', 0.015, 'vector_semantic')];

    const res = mergePhase2Results(p1, p2, { selectedId: 'a', isCursorLocked: true });
    assert.deepEqual(res.mergedHits.map((r) => r.id), ['a', 'b', 'c']);
    assert.equal(res.mergedHits[1].matchType, 'hybrid_fused');
    assert.equal(res.mergedHits.filter((r) => r.id === 'b').length, 1);
  });

  test('cursor lock freezes exact order at and above selectedIndex while preserving selectedId', () => {
    const p1 = [hit('first', 0.04), hit('second', 0.03), hit('third', 0.02)];
    const p2 = [
      hit('second', 0.09, 'vector_semantic'),
      hit('semantic_top', 0.95, 'vector_semantic'),
      hit('semantic_mid', 0.01, 'vector_semantic'),
    ];

    const res = mergePhase2Results(p1, p2, { selectedId: 'second', isCursorLocked: true });
    assert.equal(res.selectedId, 'second');
    assert.deepEqual(res.mergedHits.slice(0, 2).map((r) => r.id), ['first', 'second']);
    assert.equal(res.mergedHits[2].id, 'semantic_top');
    assert.equal(res.mergedHits.findIndex((r) => r.id === 'second'), 1);
  });

  test('preserves selectedId across unlocked merge without resetting to index 0', () => {
    const p1 = [hit('alpha', 0.05), hit('beta', 0.03)];
    const p2 = [hit('beta', 0.09, 'vector_semantic'), hit('gamma', 0.2, 'vector_semantic')];

    const res = mergePhase2Results(p1, p2, { selectedId: 'alpha', isCursorLocked: false });
    assert.equal(res.selectedId, 'alpha');
    assert.equal(res.mergedHits[0].id, 'gamma');
  });

  test('ignores stale request_id events and clears state on empty query', () => {
    let state = applySearchStreamEvent(
      { ...EMPTY_STREAM_SNAPSHOT, isSemanticPending: true },
      5,
      'all',
      false,
      { type: 'phase1', requestId: 5, hits: [hit('fresh', 0.05)], elapsedMs: 4 }
    );
    state = applySearchStreamEvent(state, 5, 'all', true, {
      type: 'phase2',
      requestId: 4,
      hits: [hit('stale', 0.99, 'vector_semantic')],
      elapsedMs: 90,
    });
    assert.deepEqual(state.results.map((r) => r.id), ['fresh']);
    assert.equal(state.selectedId, 'fresh');

    state = applySearchStreamEvent(state, 5, 'all', true, {
      type: 'semanticUnavailable',
      requestId: 5,
      reason: 'Ollama unreachable',
    });
    assert.equal(state.semanticOffline, true);

    const cleared = resetForEmptyQuery();
    assert.deepEqual(cleared, EMPTY_STREAM_SNAPSHOT);
  });

  test('phase1 returning 0 hits lets phase2 render and highlight index 0 cleanly', () => {
    let state = applySearchStreamEvent(
      { ...EMPTY_STREAM_SNAPSHOT, isSemanticPending: true },
      7,
      'all',
      true,
      { type: 'phase1', requestId: 7, hits: [], elapsedMs: 2 }
    );
    assert.equal(state.selectedId, null);

    state = applySearchStreamEvent(state, 7, 'all', true, {
      type: 'phase2',
      requestId: 7,
      hits: [hit('sem1', 0.85, 'vector_semantic'), hit('sem2', 0.42, 'vector_semantic')],
      elapsedMs: 140,
    });
    assert.deepEqual(state.results.map((r) => r.id), ['sem1', 'sem2']);
    assert.equal(state.selectedId, 'sem1');
  });

  test('deduplicates different chunks pointing to the same canonical filePath', () => {
    const p1: SearchResultItem[] = [{ ...hit('chunk-1', 0.05), filePath: 'D:\\Docs\\GCP_QUICK_REFERENCE.md' }];
    const p2: SearchResultItem[] = [{ ...hit('chunk-2', 0.04, 'vector_semantic'), filePath: 'd:/docs/gcp_quick_reference.md' }];
    const merged = mergePhase2Results(p1, p2, { selectedId: 'chunk-1', isCursorLocked: false });
    assert.equal(merged.mergedHits.length, 1);
    assert.equal(merged.mergedHits[0].matchType, 'hybrid_fused');
  });

  test('collapses content clones across backup paths and preserves duplicateCount', () => {
    const p1: SearchResultItem[] = [{ ...hit('c1', 0.05), fileName: 'resume.pdf', filePath: 'D:\\Resumes\\resume.pdf', snippet: 'DevOps Engineer AWS', duplicateCount: 2 }];
    const p2: SearchResultItem[] = [{ ...hit('c2', 0.04, 'vector_semantic'), fileName: 'resume.pdf', filePath: 'D:\\Backups\\resume.pdf', snippet: 'DevOps Engineer AWS', duplicateCount: 2 }];
    const merged = mergePhase2Results(p1, p2, { selectedId: 'c1', isCursorLocked: false });
    assert.equal(merged.mergedHits.length, 1);
    assert.equal(merged.mergedHits[0].duplicateCount, 2);
  });
});
