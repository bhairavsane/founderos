import { describe, test } from 'node:test';
import assert from 'node:assert/strict';
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import {
  HUDPreviewPane,
  isHeavyEmbedSettled,
  isPdfHit,
  parsePageBadge,
  PREVIEW_SETTLE_DEBOUNCE_MS,
  resolvePreviewKind,
  shouldCommitPreviewLoad,
} from './HUDPreviewPane.tsx';
import { MediaPreview } from './preview/MediaPreview.tsx';
import type { BoundedPreviewResult, SearchResultItem } from '../types.ts';

const CODE_HIT: SearchResultItem = {
  id: 'code-1',
  assetId: 'asset-code',
  fileName: 'jobs.ts',
  filePath: '/src/constants/jobs.ts',
  modality: 'text',
  snippet: 'export const COMMON_JOB_ROLES = [];',
  timestampOrPage: 'Page 1',
  score: 0.95,
  matchType: 'lexical_fts',
};

const PDF_HIT: SearchResultItem = {
  id: 'pdf-1',
  assetId: 'asset-pdf',
  fileName: 'board_deck.pdf',
  filePath: '/docs/board_deck.pdf',
  modality: 'text',
  snippet: 'ARR reached 4.2M in Q4',
  timestampOrPage: 'Page 4',
  score: 0.91,
  matchType: 'hybrid_fused',
};

describe('HUDPreviewPane strict routing, minimal icon stage, and stale cancellation', () => {
  test('strictly routes only PDF and media extensions; code/markdown stay icon-only even with stale Page badge', () => {
    assert.equal(resolvePreviewKind('jobs.ts'), 'text');
    assert.equal(resolvePreviewKind('README.md'), 'text');
    assert.equal(resolvePreviewKind('app.py'), 'text');
    assert.equal(resolvePreviewKind('cfg.json'), 'text');
    assert.equal(resolvePreviewKind('archive.bin'), 'icon');
    assert.equal(resolvePreviewKind('board_deck.pdf'), 'pdf');
    assert.equal(resolvePreviewKind('chart.webp'), 'image');
    assert.equal(resolvePreviewKind('demo.mkv'), 'video');
    assert.equal(resolvePreviewKind('sync.flac'), 'audio');
    assert.equal(isPdfHit(CODE_HIT), false);

    const html = renderToStaticMarkup(<HUDPreviewPane item={CODE_HIT} query="jobs" />);
    assert.match(html, /aria-label="Open jobs\.ts"/);
    assert.match(html, />Open</);
    assert.match(html, /COMMON_JOB_ROLES/);
    assert.ok(!html.includes('<iframe'));
    assert.ok(!html.includes('Prev'));
    assert.ok(!html.includes('Next'));
  });

  test('renders unified low-profile PDF bar with stepper when totalPages > 1, Open CTA, and zero excerpt strips', () => {
    assert.equal(parsePageBadge('Page 4'), 4);
    const multiPage: BoundedPreviewResult = {
      exists: true,
      isBinary: false,
      isPdf: true,
      totalLines: 0,
      startLine: 1,
      truncated: false,
      page: 4,
      totalPages: 12,
      excerptText: 'Q4 enterprise cohort retention was 96%.',
      lines: [],
    };
    const html = renderToStaticMarkup(<HUDPreviewPane item={PDF_HIT} previewOverride={multiPage} />);
    assert.match(html, /4 \/ 12/);
    assert.match(html, />Open</);
    assert.match(html, /title="Open file"/);
    assert.ok(!html.includes('Open at Page'));
    assert.ok(!html.includes('More'));
    assert.ok(!html.includes('Collapse'));
    assert.ok(!html.includes('/docs/board_deck.pdf'));

    const singlePage = renderToStaticMarkup(
      <HUDPreviewPane item={{ ...PDF_HIT, timestampOrPage: 'Page 1' }} previewOverride={{ ...multiPage, page: 1, totalPages: 1 }} />
    );
    assert.ok(!singlePage.includes('Previous page'));
    assert.ok(!singlePage.includes('Next page'));

    const defaultPageOne = renderToStaticMarkup(
      <HUDPreviewPane item={{ ...PDF_HIT, timestampOrPage: 'Page 2' }} previewOverride={{ ...multiPage, page: undefined, totalPages: 2 }} />
    );
    assert.match(defaultPageOne, /1 \/ 2/);
  });

  test('ignores stale async preview responses when rapid selection changes occur', () => {
    assert.equal(shouldCommitPreviewLoad('hit-1:file', 'hit-2:file'), false);
    assert.equal(shouldCommitPreviewLoad('hit-2:file', 'hit-2:file'), true);
    assert.equal(shouldCommitPreviewLoad('hit-2:1', 'hit-2:2'), false);
    assert.equal(shouldCommitPreviewLoad('hit-1:file', null), false);
  });

  test('debounces heavy media/PDF embeds and unmounts media playback when HUD hides', () => {
    assert.ok(PREVIEW_SETTLE_DEBOUNCE_MS >= 120 && PREVIEW_SETTLE_DEBOUNCE_MS <= 150);
    assert.equal(isHeavyEmbedSettled('pdf-1:4', 'pdf-2:1'), false);
    assert.equal(isHeavyEmbedSettled('pdf-1:4', 'pdf-1:4'), true);

    const activeVideo = renderToStaticMarkup(
      <MediaPreview
        filePath="/media/demo.mp4"
        fileName="demo.mp4"
        modality="video"
        timestampOrPage="01:15"
        mediaActive={true}
        embedReady={true}
        onOpenExternal={() => {}}
      />
    );
    assert.match(activeVideo, /<video/);
    assert.match(activeVideo, /#t=75/);

    const hiddenVideo = renderToStaticMarkup(
      <MediaPreview
        filePath="/media/demo.mp4"
        fileName="demo.mp4"
        modality="video"
        timestampOrPage="01:15"
        mediaActive={false}
        embedReady={true}
        onOpenExternal={() => {}}
      />
    );
    assert.ok(!hiddenVideo.includes('<video'));
  });
});
