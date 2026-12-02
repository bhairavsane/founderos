import assert from 'node:assert/strict';
import test from 'node:test';
import { buildAskHistory } from './memoryApi.ts';

test('buildAskHistory extracts completed user-assistant pairs and caps maxTurns', () => {
  const msgs = [
    { sender: 'assistant' as const, text: 'Welcome' },
    { sender: 'user' as const, text: 'First question' },
    { sender: 'assistant' as const, text: 'First answer' },
    { sender: 'user' as const, text: 'keywords only' },
    { sender: 'assistant' as const, text: 'Route prompt', routingPrompt: { query: 'x' } },
    { sender: 'user' as const, text: 'Second question' },
    { sender: 'assistant' as const, text: 'Second answer' },
    { sender: 'user' as const, text: 'In progress question' },
    { sender: 'assistant' as const, text: 'Partial...', isStreaming: true },
  ];

  const turns = buildAskHistory(msgs, 4);
  assert.deepEqual(turns, [
    ['First question', 'First answer'],
    ['Second question', 'Second answer'],
  ]);

  const capped = buildAskHistory(msgs, 1);
  assert.deepEqual(capped, [['Second question', 'Second answer']]);
});
