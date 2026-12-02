import { describe, test } from 'node:test';
import assert from 'node:assert/strict';
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { SummonHUD } from './SummonHUD.tsx';
import { HUDAskPanel } from './HUDAskPanel.tsx';
import { HUDResultRow, cleanRowSnippet, formatRowSubtitle, formatShortParent } from './HUDResultRow.tsx';
import type { SearchResultItem } from '../types.ts';

describe('SummonHUD copy, glass shell, and ARIA combobox', () => {
  test('renders updated copy, spellcheck-disabled combobox, kbd keycaps, and zero dim muted colors', () => {
    const html = renderToStaticMarkup(<SummonHUD />);
    assert.match(html, /role="combobox"/);
    assert.match(html, /spellcheck="false"/i);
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

  test('renders clean 2-line row, strips UUIDs, dedupes repeated segments, strips markdown, PDF metadata, & raw syntax', () => {
    const uuidPath = 'D:\\Devs\\kautilai-platform\\backups\\resumes\\resumes\\2840a395-d274-4bdd-9186-f3041871aed8_temp\\t2qrhsvlvhj_1792753972586.pdf';
    assert.equal(formatShortParent(uuidPath), 'backups/resumes');
    assert.equal(cleanRowSnippet('## **Unity**: deployed [k8s](https://x) `pod`'), 'Unity: deployed k8s pod');
    assert.equal(cleanRowSnippet('endobj 11 0 obj << /Filter /FlateDecode >>'), '');
    assert.equal(
      cleanRowSnippet("PALAKURU AKHILESH D:20261023163456+00'00' \\(unspecified\\ D:20261023163456+00'00' ReportLab PDF Library - \\(opensource\\ \\(unspecified\\ Kautilai DevOps Engineer Resume"),
      'PALAKURU AKHILESH Kautilai DevOps Engineer Resume'
    );

    const hit: SearchResultItem = {
      id: 'h-1',
      assetId: 'a-1',
      fileName: 't2qrhsvlvhj_1792753972586.pdf',
      filePath: uuidPath,
      modality: 'text',
      snippet: '**Cloud** DevOps Engineer',
      score: 0.92,
      matchType: 'hybrid_fused',
    };
    const sub = formatRowSubtitle(hit);
    assert.ok(!sub.includes('2840a395'));
    assert.ok(!sub.includes('**'));
    assert.match(sub, /backups\/resumes · Cloud DevOps Engineer/);
    const html = renderToStaticMarkup(
      <HUDResultRow item={hit} selected={true} onSelect={() => {}} onHover={() => {}} onOpen={() => {}} />
    );
    assert.ok(!html.includes('Exact + AI'));
    assert.ok(!html.includes('>Exact<'));
    assert.match(html, /t2qrhsvlvhj_1792753972586\.pdf/);
  });

  test('renders updated HUDAskPanel copy', () => {
    const html = renderToStaticMarkup(<HUDAskPanel query="" pinnedHit={null} />);
    assert.match(html, /Answers use only your local files with citations/);
    assert.ok(!html.includes('company memory'));
  });
});
