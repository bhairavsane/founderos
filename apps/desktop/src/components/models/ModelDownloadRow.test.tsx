import test from 'node:test';
import assert from 'node:assert/strict';
import { getFriendlyModelName, getModelCategory, getModelHint } from './ModelDownloadRow.tsx';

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

test('categorizes indexing, chat, and transcription models with CPU/GPU guidance', () => {
  assert.equal(getModelCategory('embeddinggemma-2-740m-q8_0'), 'indexing');
  assert.equal(getModelCategory('llama-3.2-3b-instruct-q4_k_m'), 'chat');
  assert.equal(getModelCategory('moonshine-tiny-en'), 'transcription');
  assert.equal(getModelCategory('moonshine-base-en'), 'transcription');
  assert.equal(getModelCategory('whisper-medium-q5_0'), 'transcription');
  assert.equal(getModelCategory('parakeet-tdt-0.6b-v3'), 'transcription');
  assert.match(getModelHint('moonshine-tiny-en'), /CPU/);
  assert.match(getModelHint('parakeet-tdt-0.6b-v3'), /GPU.*Apple Silicon/);
});
