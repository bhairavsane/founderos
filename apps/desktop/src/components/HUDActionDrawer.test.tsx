import { describe, test } from 'node:test';
import assert from 'node:assert/strict';
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { HUDActionDrawer } from './HUDActionDrawer.tsx';
import { resolveHUDKeyTransition } from '../utils/hudKeyState.ts';
import type { SearchResultItem } from '../types.ts';

const SAMPLE_HIT: SearchResultItem = {
  id: 'hit-1',
  assetId: 'asset-1',
  fileName: 'roadmap.md',
  filePath: '/docs/roadmap.md',
  modality: 'text',
  snippet: 'Q3 revenue milestone details',
  score: 0.88,
  matchType: 'lexical_fts',
};

describe('HUDActionDrawer UI and layered keyboard state machine', () => {
  test('renders action drawer items when open with selection and guards null selection', () => {
    const closedMarkup = renderToStaticMarkup(
      <HUDActionDrawer open={true} item={null} activeIndex={0} onSelectIndex={() => {}} onExecute={() => {}} onClose={() => {}} />
    );
    assert.equal(closedMarkup, '');

    const html = renderToStaticMarkup(
      <HUDActionDrawer open={true} item={SAMPLE_HIT} activeIndex={1} onSelectIndex={() => {}} onExecute={() => {}} onClose={() => {}} />
    );
    assert.match(html, /Actions · roadmap\.md/);
    assert.match(html, /Copy Excerpt/);
    assert.match(html, /Open Parent Folder/);
    assert.match(html, /Ask AI about this/);
    assert.match(html, /aria-selected="true"/);
  });

  test('Tab opens drawer with preventDefault, ArrowDown + Enter runs action, first Esc closes drawer, second Esc hides HUD', () => {
    let drawerOpen = false;
    let drawerIndex = 0;
    let hideCalled = 0;
    const executed: number[] = [];

    const tabCmd = resolveHUDKeyTransition(
      {
        mode: 'search',
        drawerOpen,
        drawerIndex,
        actionCount: 5,
        hasSelection: true,
        hasPinnedContext: false,
        resultsCount: 3,
        selectedIndex: 0,
      },
      'Tab'
    );
    assert.equal(tabCmd.type, 'open_drawer');
    assert.equal(tabCmd.preventDefault, true);
    drawerOpen = true;

    const downCmd = resolveHUDKeyTransition(
      {
        mode: 'search',
        drawerOpen,
        drawerIndex,
        actionCount: 5,
        hasSelection: true,
        hasPinnedContext: false,
        resultsCount: 3,
        selectedIndex: 0,
      },
      'ArrowDown'
    );
    assert.equal(downCmd.type, 'move_drawer_index');
    if (downCmd.type === 'move_drawer_index') drawerIndex = downCmd.index;
    assert.equal(drawerIndex, 1);

    const enterCmd = resolveHUDKeyTransition(
      {
        mode: 'search',
        drawerOpen,
        drawerIndex,
        actionCount: 5,
        hasSelection: true,
        hasPinnedContext: false,
        resultsCount: 3,
        selectedIndex: 0,
      },
      'Enter'
    );
    assert.equal(enterCmd.type, 'run_drawer_action');
    if (enterCmd.type === 'run_drawer_action') executed.push(enterCmd.actionIndex);
    assert.deepEqual(executed, [1]);

    const firstEsc = resolveHUDKeyTransition(
      {
        mode: 'search',
        drawerOpen,
        drawerIndex,
        actionCount: 5,
        hasSelection: true,
        hasPinnedContext: false,
        resultsCount: 3,
        selectedIndex: 0,
      },
      'Escape'
    );
    assert.equal(firstEsc.type, 'close_drawer');
    assert.equal(hideCalled, 0);
    drawerOpen = false;

    const secondEsc = resolveHUDKeyTransition(
      {
        mode: 'search',
        drawerOpen,
        drawerIndex,
        actionCount: 5,
        hasSelection: true,
        hasPinnedContext: false,
        resultsCount: 3,
        selectedIndex: 0,
      },
      'Escape'
    );
    assert.equal(secondEsc.type, 'hide_hud');
    if (secondEsc.type === 'hide_hud') hideCalled += 1;
    assert.equal(hideCalled, 1);
  });

  test('Esc clears pinned Ask context before hiding HUD on subsequent Esc', () => {
    const escPinned = resolveHUDKeyTransition(
      {
        mode: 'ask',
        drawerOpen: false,
        drawerIndex: 0,
        actionCount: 5,
        hasSelection: true,
        hasPinnedContext: true,
        resultsCount: 0,
        selectedIndex: -1,
      },
      'Escape'
    );
    assert.equal(escPinned.type, 'clear_context_or_mode');
  });
});
