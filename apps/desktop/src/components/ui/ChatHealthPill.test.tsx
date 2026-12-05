import { describe, test } from 'node:test';
import assert from 'node:assert/strict';
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { ChatHealthPill } from './ChatHealthPill.tsx';
import type { ModelConfigState } from '../../types.ts';

const baseOfflineStatus: ModelConfigState = {
  ollamaConnected: false,
  embeddingModel: 'EmbeddingGemma (not installed)',
  dimension: 768,
  chatModel: 'smollm2-1.7b-instruct-q4_k_m',
  availableChatModels: [],
  isChatMultimodal: false,
  storageBudgetGb: 10,
  storageUsedGb: 1.5,
};

describe('ChatHealthPill startup checking states', () => {
  test('renders animated checking state while isChecking is true and not ready', () => {
    const html = renderToStaticMarkup(
      React.createElement(ChatHealthPill, { modelStatus: baseOfflineStatus, isChecking: true }),
    );
    assert.match(html, /Checking local AI\.\.\./);
    assert.match(html, /spin 0\.8s linear infinite/);
    assert.match(html, /pulse 1\.5s ease-in-out infinite/);
    assert.doesNotMatch(html, /Local AI offline/);
  });

  test('falls back to Local AI offline when checking completes with null or offline status', () => {
    const htmlNull = renderToStaticMarkup(
      React.createElement(ChatHealthPill, { modelStatus: null, isChecking: false }),
    );
    assert.match(htmlNull, /Local AI offline/);
    assert.match(htmlNull, /unavailable/);
    assert.doesNotMatch(htmlNull, /spin 0\.8s linear infinite/);

    const htmlOffline = renderToStaticMarkup(
      React.createElement(ChatHealthPill, { modelStatus: baseOfflineStatus, isChecking: false }),
    );
    assert.match(htmlOffline, /Local AI offline/);
  });

  test('renders Chat ready immediately when connected with chat models even if isChecking is true', () => {
    const html = renderToStaticMarkup(
      React.createElement(ChatHealthPill, {
        modelStatus: {
          ...baseOfflineStatus,
          ollamaConnected: true,
          availableChatModels: ['smollm2-1.7b-instruct-q4_k_m'],
        },
        isChecking: true,
        allowSelect: true,
      }),
    );
    assert.match(html, /Chat ready/);
    assert.match(html, /smollm2-1\.7b-instruct-q4_k_m/);
    assert.doesNotMatch(html, /Checking local AI\.\.\./);
  });
});
