import test from 'node:test';
import assert from 'node:assert/strict';
import { getFriendlyModelName } from './ModelDownloadRow.tsx';

test('getFriendlyModelName distinguishes Gemma 2 multimodal projector from text weights', () => {
  assert.equal(
    getFriendlyModelName('embeddinggemma-2-740m-q8_0'),
    'EmbeddingGemma 2 (Text)'
  );
  assert.equal(
    getFriendlyModelName('mmproj-embeddinggemma-2-740m-f16'),
    'EmbeddingGemma 2 (Images, Audio & Video)'
  );
  assert.equal(
    getFriendlyModelName('llama-3.2-3b-instruct-q4_k_m'),
    'Llama 3.2 3B (Chat)'
  );
});
