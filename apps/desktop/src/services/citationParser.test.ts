import { test, describe } from 'node:test';
import assert from 'node:assert/strict';
import {
  SplitTokenBuffer,
  parseGroundedText,
  isRefusalResponse,
  stripOrphanCitations,
} from './citationParser.ts';
import type { SourceChunk } from '../types.ts';

const mockSources: SourceChunk[] = [
  {
    chunkId: 'chunk-1',
    assetId: 'asset-1',
    filePath: '/workspace/tacitly/readme.md',
    displayName: 'readme.md',
    modality: 'text',
    excerpt: 'Tacitly is a local-first memory tool.',
    score: 0.85,
  },
  {
    chunkId: 'chunk-2',
    assetId: 'asset-2',
    filePath: '/workspace/tacitly/design.md',
    displayName: 'design.md',
    modality: 'text',
    excerpt: 'Architecture design principles.',
    score: 0.72,
  },
];

describe('SplitTokenBuffer', () => {
  test('buffers opening bracket across multiple chunks', () => {
    const buffer = new SplitTokenBuffer();
    const t1 = buffer.processToken('Based on local records ');
    assert.equal(t1, 'Based on local records ');

    const t2 = buffer.processToken('[');
    assert.equal(t2, '');

    const t3 = buffer.processToken('1');
    assert.equal(t3, '');

    const t4 = buffer.processToken(']');
    assert.equal(t4, '[1]');
  });

  test('flushes buffer on end of stream', () => {
    const buffer = new SplitTokenBuffer();
    buffer.processToken('unclosed [');
    const flushed = buffer.flush();
    assert.equal(flushed, '[');
  });
});

describe('parseGroundedText', () => {
  test('valid single citation maps to SourceChunk', () => {
    const segments = parseGroundedText('Found in Tacitly [1].', mockSources);
    assert.equal(segments.length, 3);
    assert.deepEqual(segments[0], { type: 'text', content: 'Found in Tacitly ' });
    assert.deepEqual(segments[1], { type: 'citation', sourceIndex: 1, chunk: mockSources[0] });
    assert.deepEqual(segments[2], { type: 'text', content: '.' });
  });

  test('multi-index forms [1, 2] expand to multiple citation segments', () => {
    const segments = parseGroundedText('Confirmed by docs [1, 2].', mockSources);
    assert.equal(segments.length, 4);
    assert.deepEqual(segments[1], { type: 'citation', sourceIndex: 1, chunk: mockSources[0] });
    assert.deepEqual(segments[2], { type: 'citation', sourceIndex: 2, chunk: mockSources[1] });
  });

  test('out-of-range index [99] renders as plain text, not a citation button', () => {
    const segments = parseGroundedText('Refer to [99].', mockSources);
    assert.equal(segments.map((s) => ('content' in s ? s.content : '')).join(''), 'Refer to [99].');
    assert.ok(!segments.some((s) => s.type === 'citation'));
  });

  test('no sources available renders [1] as plain text without crashing', () => {
    const segments = parseGroundedText('Refer to [1].', []);
    assert.equal(segments.map((s) => ('content' in s ? s.content : '')).join(''), 'Refer to [1].');
    assert.ok(!segments.some((s) => s.type === 'citation'));
  });

  test('isRefusalResponse and stripOrphanCitations clean up refusal outputs', () => {
    import('./citationParser.ts').then(({ isRefusalResponse, stripOrphanCitations }) => {
      const msg = 'I could not find enough detail in these files to answer completely [1] [2].';
      assert.equal(isRefusalResponse(msg), true);
      assert.equal(stripOrphanCitations(msg), 'I could not find enough detail in these files to answer completely.');
      assert.equal(isRefusalResponse('Found in pitch deck [1].'), false);
    });
  });
});
