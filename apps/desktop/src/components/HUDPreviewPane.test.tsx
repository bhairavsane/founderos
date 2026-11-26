import { describe, test } from 'node:test';
import assert from 'node:assert/strict';
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import {
  HUDPreviewPane,
  isHeavyEmbedSettled,
  parsePageBadge,
  PREVIEW_SETTLE_DEBOUNCE_MS,
  shouldCommitPreviewLoad,
} from './HUDPreviewPane.tsx';
import { MediaPreview } from './preview/MediaPreview.tsx';
import type { BoundedPreviewResult, SearchResultItem } from '../types.ts';

const CODE_HIT: SearchResultItem = {
  id: 'code-1',
  assetId: 'asset-code',
  fileName: 'retriever.rs',
  filePath: '/crates/pipeline/src/retriever.rs',
  modality: 'text',
  snippet: 'pub async fn search_lexical_fast() {}',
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

describe('HUDPreviewPane rendering and stale async cancellation', () => {
  test('renders code snippet lines with match highlight and bounded window badge', () => {
    const preview: BoundedPreviewResult = {
      exists: true,
      isBinary: false,
      isPdf: false,
      totalLines: 120,
      startLine: 19,
      matchLine: 20,
      truncated: true,
      lines: [
        { lineNumber: 19, text: '// retrieval step', isMatch: false },
        { lineNumber: 20, text: 'pub async fn search_lexical_fast() {}', isMatch: true },
      ],
    };

    const html = renderToStaticMarkup(
      <HUDPreviewPane item={CODE_HIT} query="lexical" previewOverride={preview} />
    );
    assert.match(html, /data-match="true"/);
    assert.match(html, /<mark[^>]*>lexical<\/mark>/);
    assert.match(html, /Lines 19–20 of 120/);
    assert.match(html, /Bounded ≤32 KB window/);
  });

  test('renders PDF page badge, Prev/Next navigation, and Open at Page trigger', () => {
    assert.equal(parsePageBadge('Page 4'), 4);
    const preview: BoundedPreviewResult = {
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
    const html = renderToStaticMarkup(<HUDPreviewPane item={PDF_HIT} previewOverride={preview} />);
    assert.match(html, /Page 4 \/ 12/);
    assert.match(html, /Matched Excerpt/);
    assert.match(html, /Open at Page 4/);
    assert.match(html, />Prev</);
    assert.match(html, />Next</);
    assert.match(html, /cohort retention was 96%/);

    const corruptPdfHtml = renderToStaticMarkup(
      <HUDPreviewPane
        item={{ ...PDF_HIT, duplicateCount: 2 }}
        previewOverride={{ ...preview, excerptText: 'endobj 11 0 obj << /Filter /FlateDecode >>' }}
      />
    );
    assert.ok(!corruptPdfHtml.includes('endobj'));
    assert.match(corruptPdfHtml, /\+1 copy/);
  });

  test('renders missing-file and binary fallbacks cleanly without leaking raw bytes', () => {
    const missingHtml = renderToStaticMarkup(
      <HUDPreviewPane
        item={CODE_HIT}
        previewOverride={{
          exists: false,
          isBinary: false,
          isPdf: false,
          totalLines: 0,
          startLine: 1,
          truncated: false,
          lines: [],
          error: 'File not found on disk',
        }}
      />
    );
    assert.match(missingHtml, /Missing file: no longer found on disk/);

    const binaryHtml = renderToStaticMarkup(
      <HUDPreviewPane
        item={{ ...CODE_HIT, fileName: 'archive.bin', filePath: '/tmp/archive.bin', snippet: '' }}
        previewOverride={{
          exists: true,
          isBinary: true,
          isPdf: false,
          totalLines: 0,
          startLine: 1,
          truncated: false,
          lines: [],
        }}
      />
    );
    assert.match(binaryHtml, /Binary file detected/);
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
