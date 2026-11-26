import { describe, test } from 'node:test';
import assert from 'node:assert/strict';
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { SummonHUD } from './SummonHUD.tsx';
import { HUDAskPanel } from './HUDAskPanel.tsx';
import { HUDResultRow, formatRowSubtitle, formatShortParent } from './HUDResultRow.tsx';
import type { SearchResultItem } from '../types.ts';

describe('SummonHUD copy, glass shell, and ARIA combobox', () => {
  test('renders updated copy, ARIA combobox, kbd keycaps, and zero banned jargon or dim muted colors', () => {
    const html = renderToStaticMarkup(<SummonHUD />);
    assert.match(html, /role="combobox"/);
    assert.match(html, /aria-controls="hud-results-listbox"/);
    assert.match(html, /aria-live="polite"/);
    assert.match(html, /role="listbox"/);
    assert.match(html, /hud-results-list/);
    assert.match(html, /Search files, PDFs, media, or type #clip\.\.\./);
    assert.match(html, /Type to search files, slides, images, audio &amp; clips/);
    assert.match(html, /Select an item to preview/);
    assert.match(html, /<kbd class="hud-kbd">Esc<\/kbd>\s*<span>Close<\/span>/);
    assert.ok(!html.includes('Lexical only'));
    assert.ok(!html.includes('company memory'));
    assert.ok(!html.includes('Related Semantic'));
    assert.ok(!html.includes('#525660'));
    assert.ok(!html.includes('--color-muted'));
  });

  test('renders 2-line result row and strips UUID temp folders from parent subtitle', () => {
    const uuidPath = 'D:\\Devs\\kautilai-platform\\backups\\gcs_data\\resumes\\2840a395-d274-4bdd-9186-f3041871aed8_temp\\t2qrhsvlvhj_1792753972586.pdf';
    assert.equal(formatShortParent(uuidPath), 'gcs_data/resumes');
    const hit: SearchResultItem = {
      id: 'h-1',
      assetId: 'a-1',
      fileName: 't2qrhsvlvhj_1792753972586.pdf',
      filePath: uuidPath,
      modality: 'text',
      snippet: 'Cloud DevOps Engineer with 9 years of experience',
      score: 0.92,
      matchType: 'lexical_fts',
    };
    const sub = formatRowSubtitle(hit);
    assert.ok(!sub.includes('2840a395'));
    assert.match(sub, /gcs_data\/resumes · Cloud DevOps Engineer/);
    const html = renderToStaticMarkup(
      <HUDResultRow item={hit} selected={true} onSelect={() => {}} onHover={() => {}} onOpen={() => {}} />
    );
    assert.match(html, />Exact</);
    assert.match(html, /t2qrhsvlvhj_1792753972586\.pdf/);
  });

  test('renders updated HUDAskPanel copy', () => {
    const html = renderToStaticMarkup(<HUDAskPanel query="" pinnedHit={null} />);
    assert.match(html, /Answers use only your local files with citations/);
    assert.ok(!html.includes('company memory'));
  });
});
