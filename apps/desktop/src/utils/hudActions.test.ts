import { describe, test } from 'node:test';
import assert from 'node:assert/strict';
import { executeHUDAction, getHUDActions } from './hudActions.ts';
import { buildPinnedAskPrompt } from '../components/HUDAskPanel.tsx';
import type { SearchResultItem } from '../types.ts';

const SAMPLE_HIT: SearchResultItem = {
  id: 'chunk-1',
  assetId: 'asset-1',
  fileName: 'architecture.rs',
  filePath: '/repo/src/architecture.rs',
  modality: 'text',
  snippet: 'pub async fn search_stream() {}',
  score: 0.92,
  matchType: 'hybrid_fused',
};

describe('hudActions registry and executors', () => {
  test('returns empty action list when no result is selected', async () => {
    assert.deepEqual(getHUDActions(null), []);
    const res = await executeHUDAction('copy_path', null);
    assert.equal(res.ok, false);
    assert.equal(res.closeDrawer, true);
  });

  test('executes copy_excerpt and copy_path via injected clipboard', async () => {
    const copied: string[] = [];
    const copyRes = await executeHUDAction('copy_excerpt', SAMPLE_HIT, {
      copyText: async (txt) => { copied.push(txt); },
    });
    assert.equal(copyRes.ok, true);
    assert.equal(copyRes.message, 'Copied excerpt');
    assert.deepEqual(copied, [SAMPLE_HIT.snippet]);

    const pathRes = await executeHUDAction('copy_path', SAMPLE_HIT, {
      copyText: async (txt) => { copied.push(txt); },
    });
    assert.equal(pathRes.ok, true);
    assert.equal(pathRes.message, 'Copied path');
    assert.deepEqual(copied, [SAMPLE_HIT.snippet, SAMPLE_HIT.filePath]);
  });

  test('executes open_parent_folder and handles missing-file errors cleanly', async () => {
    const revealed: string[] = [];
    const okRes = await executeHUDAction('open_parent_folder', SAMPLE_HIT, {
      revealFolder: async (p) => { revealed.push(p); },
    });
    assert.equal(okRes.ok, true);
    assert.deepEqual(revealed, [SAMPLE_HIT.filePath]);

    const errRes = await executeHUDAction('open_parent_folder', SAMPLE_HIT, {
      revealFolder: async () => { throw new Error('File not found on disk'); },
    });
    assert.equal(errRes.ok, false);
    assert.equal(errRes.closeDrawer, false);
    assert.match(errRes.message, /File not found on disk/);
  });

  test('hands off pinned context cleanly on ask_ai and builds grounded prompt', async () => {
    let pinned: SearchResultItem | null = null;
    const res = await executeHUDAction('ask_ai', SAMPLE_HIT, {
      onPinAskContext: (hit) => { pinned = hit; },
    });
    assert.equal(res.ok, true);
    assert.equal(res.switchedToAsk, true);
    assert.equal(pinned?.filePath, SAMPLE_HIT.filePath);

    const prompt = buildPinnedAskPrompt('How does cancellation work?', pinned);
    assert.match(prompt, /Focused file: architecture\.rs/);
    assert.match(prompt, /Question: How does cancellation work\?/);
  });

  test('open_file triggers openFile and hideHud in sequence', async () => {
    const events: string[] = [];
    const res = await executeHUDAction('open_file', SAMPLE_HIT, {
      openFile: async (p) => { events.push(`open:${p}`); },
      hideHud: async () => { events.push('hide'); },
    });
    assert.equal(res.ok, true);
    assert.equal(res.hideHud, true);
    assert.deepEqual(events, [`open:${SAMPLE_HIT.filePath}`, 'hide']);
  });
});
