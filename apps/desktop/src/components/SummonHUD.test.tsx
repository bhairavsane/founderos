import { describe, test } from 'node:test';
import assert from 'node:assert/strict';
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { SummonHUD } from './SummonHUD.tsx';
import { HUDAskPanel } from './HUDAskPanel.tsx';

describe('SummonHUD copy, glass shell, and ARIA combobox', () => {
  test('renders updated copy, ARIA combobox attributes, and zero banned jargon or dim muted colors', () => {
    const html = renderToStaticMarkup(<SummonHUD />);
    assert.match(html, /role="combobox"/);
    assert.match(html, /aria-controls="hud-results-listbox"/);
    assert.match(html, /aria-live="polite"/);
    assert.match(html, /role="listbox"/);
    assert.match(html, /Search files, PDFs, media, or type #clip\.\.\./);
    assert.match(html, /Type to search files, slides, images, audio &amp; clips/);
    assert.match(html, /Select an item to preview/);
    assert.match(html, /Esc Close/);
    assert.ok(!html.includes('Lexical only'));
    assert.ok(!html.includes('company memory'));
    assert.ok(!html.includes('Related Semantic'));
    assert.ok(!html.includes('#525660'));
    assert.ok(!html.includes('--color-muted'));
  });

  test('renders updated HUDAskPanel copy', () => {
    const html = renderToStaticMarkup(<HUDAskPanel query="" pinnedHit={null} />);
    assert.match(html, /Answers use only your local files with citations/);
    assert.ok(!html.includes('company memory'));
  });
});
