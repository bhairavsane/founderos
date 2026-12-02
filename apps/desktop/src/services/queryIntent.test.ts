import { test, describe } from 'node:test';
import assert from 'node:assert/strict';
import { classifyQueryIntent } from './queryIntent.ts';

describe('classifyQueryIntent', () => {
  test('single-word queries route to search', () => {
    const res = classifyQueryIntent('tacitly');
    assert.strictEqual(res.isQuestion, false);
    assert.strictEqual(res.suggestedAction, 'search');
    assert.strictEqual(res.reason, 'single_word');

    const res2 = classifyQueryIntent('architecture');
    assert.strictEqual(res2.isQuestion, false);
    assert.strictEqual(res2.suggestedAction, 'search');
  });

  test('multi-word keyword queries without question words route to search', () => {
    const res = classifyQueryIntent('kautilai ai interviewer');
    assert.strictEqual(res.isQuestion, false);
    assert.strictEqual(res.suggestedAction, 'search');
    assert.strictEqual(res.reason, 'keyword_phrase');
  });

  test('queries ending with a question mark route to ask', () => {
    const res = classifyQueryIntent('tacitly?');
    assert.strictEqual(res.isQuestion, true);
    assert.strictEqual(res.suggestedAction, 'ask');
    assert.strictEqual(res.reason, 'question_mark');
  });

  test('queries starting with question words route to ask', () => {
    const what = classifyQueryIntent('what is the architecture of tacitly');
    assert.strictEqual(what.isQuestion, true);
    assert.strictEqual(what.suggestedAction, 'ask');

    const how = classifyQueryIntent('how do we run verify script');
    assert.strictEqual(how.isQuestion, true);
    assert.strictEqual(how.suggestedAction, 'ask');

    const explain = classifyQueryIntent('explain the local search indexing process');
    assert.strictEqual(explain.isQuestion, true);
    assert.strictEqual(explain.suggestedAction, 'ask');

    const tell = classifyQueryIntent('tell me about the q3 financials');
    assert.strictEqual(tell.isQuestion, true);
    assert.strictEqual(tell.suggestedAction, 'ask');
  });
});
