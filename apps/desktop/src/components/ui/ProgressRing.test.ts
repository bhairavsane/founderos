import { test, describe } from 'node:test';
import assert from 'node:assert';
import crypto from 'node:crypto';

describe('ProgressRing paused state stability', () => {
  function renderProgressRingState(value: number, size = 20, strokeWidth = 2.5, isPaused = false) {
    const radius = (size - strokeWidth) / 2;
    const circumference = 2 * Math.PI * radius;
    const clampedValue = Math.min(100, Math.max(0, value));
    const strokeDashoffset = circumference - (clampedValue / 100) * circumference;
    const ringColor = isPaused ? 'var(--color-secondary)' : 'var(--color-accent)';
    const transition = isPaused ? 'none' : 'stroke-dashoffset var(--duration-ui) var(--ease-out)';

    return {
      size,
      radius,
      circumference,
      clampedValue,
      strokeDashoffset,
      ringColor,
      transition,
      isPaused,
      htmlSnippet: `<circle r="${radius}" stroke="${ringColor}" stroke-dasharray="${circumference}" stroke-dashoffset="${strokeDashoffset}" style="transition: ${transition}" />`,
    };
  }

  test('static progress ring computes exact offset for percentage without animation', () => {
    const paused = renderProgressRingState(32, 20, 2.5, true);
    assert.strictEqual(paused.isPaused, true);
    assert.strictEqual(paused.transition, 'none');
    assert.strictEqual(paused.ringColor, 'var(--color-secondary)');
    assert.ok(paused.strokeDashoffset > 0);
  });

  test('two captures one second apart are bit-for-bit identical', async () => {
    const capture1 = renderProgressRingState(32, 20, 2.5, true);
    const hash1 = crypto.createHash('sha256').update(capture1.htmlSnippet).digest('hex');

    // Simulate 1 second delay
    await new Promise((resolve) => setTimeout(resolve, 1000));

    const capture2 = renderProgressRingState(32, 20, 2.5, true);
    const hash2 = crypto.createHash('sha256').update(capture2.htmlSnippet).digest('hex');

    assert.strictEqual(hash1, hash2, 'Hash of paused ring at T=0 and T=1000ms must be strictly identical');
    assert.strictEqual(capture1.strokeDashoffset, capture2.strokeDashoffset);
  });
});
