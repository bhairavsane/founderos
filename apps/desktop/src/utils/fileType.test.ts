import assert from 'node:assert/strict';
import test from 'node:test';
import { describeFileType } from './fileType.ts';

test('distinguishes PDF, spreadsheets, slides, code, and config files cleanly', () => {
  assert.equal(describeFileType('q3-report.pdf').kind, 'pdf');
  assert.equal(describeFileType('metrics.csv').kind, 'sheet');
  assert.equal(describeFileType('deck.pptx').kind, 'slides');
  assert.equal(describeFileType('retrieval.rs').kind, 'code');
  assert.equal(describeFileType('retrieval.rs').label, 'RS');
  assert.equal(describeFileType('settings.json').kind, 'json');
  assert.equal(describeFileType('architecture.md').label, 'Markdown');
  assert.equal(describeFileType('call.wav').kind, 'audio');
  assert.equal(describeFileType('cap.xlsx').kind, 'sheet');
  assert.equal(describeFileType('term-sheet.eml').label, 'Mail');
  assert.equal(describeFileType('board.ics').label, 'Calendar');
  assert.equal(describeFileType('onboarding.fig').label, 'Figma');
  assert.equal(describeFileType('Notion: Q4 Plan').label, 'Notion');
  assert.equal(describeFileType('Slack #fundraising').label, 'Slack');
});
