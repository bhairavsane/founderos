import { IndexingProgress } from '../types';

export const indexingRunningFixture: IndexingProgress = {
  runId: 'fixture-run-running',
  state: 'running',
  stage: 'embedding',
  filesDone: 49,
  filesTotal: 100,
  bytesDone: 51200000,
  bytesTotal: 104857600,
  skipped: 0,
  failed: 0,
  etaSeconds: 14,
  rssMb: 120,
  currentFile: { name: 'q3-financial-report.pdf', path: '/docs/finance/q3-financial-report.pdf' },
};

export const indexingPausedFixture: IndexingProgress = {
  runId: 'fixture-run-paused',
  state: 'paused',
  stage: 'parsing',
  filesDone: 32,
  filesTotal: 100,
  bytesDone: 33554432,
  bytesTotal: 104857600,
  skipped: 1,
  failed: 0,
  etaSeconds: 28,
  rssMb: 110,
  currentFile: { name: 'annual-presentation.pptx', path: '/docs/decks/annual-presentation.pptx' },
};

export const indexingErrorFixture: IndexingProgress = {
  runId: 'fixture-run-failed',
  state: 'failed',
  stage: 'storing',
  filesDone: 42,
  filesTotal: 100,
  bytesDone: 44000000,
  bytesTotal: 104857600,
  skipped: 2,
  failed: 3,
  etaSeconds: 0,
  rssMb: 115,
  currentFile: { name: 'corrupt-scan.tiff', path: '/docs/scans/corrupt-scan.tiff' },
  issues: [
    { fileName: 'corrupt-scan.tiff', filePath: '/docs/scans/corrupt-scan.tiff', reason: 'Unsupported compression' },
    { fileName: 'confidential.pdf', filePath: '/docs/legal/confidential.pdf', reason: 'Encrypted PDF' },
    { fileName: 'database_dump.bin', filePath: '/docs/backups/database_dump.bin', reason: 'Zero valid text extracted' },
  ],
};

export const indexingIdleFixture: IndexingProgress = {
  runId: 'fixture-run-idle',
  state: 'completed',
  stage: 'storing',
  filesDone: 100,
  filesTotal: 100,
  bytesDone: 104857600,
  bytesTotal: 104857600,
  skipped: 0,
  failed: 0,
  etaSeconds: 0,
  rssMb: 85,
};
