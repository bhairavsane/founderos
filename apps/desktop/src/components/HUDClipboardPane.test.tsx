import { describe, test } from 'node:test';
import assert from 'node:assert/strict';
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import {
  buildOptimisticPausedStatus,
  HUDClipboardPane,
  mergeClipboardSearchPhase2,
  parseClipQueryPrefix,
  removeClipboardItemFromList,
} from './HUDClipboardPane.tsx';
import type { ClipboardItem } from '../types.ts';

const SAMPLE_ITEMS: ClipboardItem[] = [
  {
    id: '4611686018427387905',
    kind: 'link',
    content: 'https://founderos.local/q4-plan',
    sourceApp: 'Chrome',
    sourceDomain: 'founderos.local',
    embedStatus: 'embedded',
    createdAt: 1_700_000_000,
    updatedAt: 1_700_000_000,
    expiresAt: 1_700_604_800,
  },
];

describe('HUDClipboardPane and #clip query routing', () => {
  test('parses #clip prefix and deduplicates Phase 2 semantic clipboard hits', () => {
    assert.deepEqual(parseClipQueryPrefix('#clip'), { isClip: true, term: '' });
    assert.deepEqual(parseClipQueryPrefix('#clip pricing tiers'), { isClip: true, term: 'pricing tiers' });
    assert.deepEqual(parseClipQueryPrefix('normal query'), { isClip: false, term: 'normal query' });

    const p2: ClipboardItem[] = [
      SAMPLE_ITEMS[0],
      { ...SAMPLE_ITEMS[0], id: '4611686018427387906', kind: 'text', content: 'Enterprise tier discount' },
    ];
    const merged = mergeClipboardSearchPhase2(SAMPLE_ITEMS, p2);
    assert.deepEqual(merged.map((i) => i.id), ['4611686018427387905', '4611686018427387906']);
  });

  test('renders Pause/Resume toggle, retention badge, Copy/Delete controls, and Wayland banner', () => {
    const pausedMarkup = renderToStaticMarkup(
      <HUDClipboardPane
        query="#clip"
        statusOverride={{
          status: 'waylandDegraded',
          paused: true,
          retentionDays: 30,
          reason: 'Wayland session blocks background clipboard capture.',
        }}
        itemsOverride={SAMPLE_ITEMS}
      />
    );
    assert.match(pausedMarkup, /Resume Capture/);
    assert.match(pausedMarkup, /Keep: 30d/);
    assert.match(pausedMarkup, /Clear history/);
    assert.match(pausedMarkup, /Wayland session blocks background clipboard capture/);
    assert.match(pausedMarkup, />Copy</);
    assert.match(pausedMarkup, />Delete</);
    assert.match(pausedMarkup, /Chrome/);
    const paused = buildOptimisticPausedStatus({ status: 'active', paused: false, retentionDays: 7, reason: null }, true);
    assert.deepEqual(paused, { status: 'paused', paused: true, retentionDays: 7, reason: null });
    assert.deepEqual(removeClipboardItemFromList(SAMPLE_ITEMS, '4611686018427387905'), []);
  });
});
