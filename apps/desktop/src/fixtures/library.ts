import { AssetItem } from '../types';

export const emptyAssets: AssetItem[] = [];

export const standardAssets: AssetItem[] = [
  {
    id: 'asset-1',
    fileName: 'board_meeting_minutes_2026.pdf',
    filePath: '/Users/founder/Documents/Legal/board_meeting_minutes_2026.pdf',
    mimeType: 'application/pdf',
    fileSize: 2458000,
    status: 'indexed',
    indexedAt: '2026-11-20T14:32:00Z',
  },
  {
    id: 'asset-2',
    fileName: 'architecture_diagram_v2.png',
    filePath: '/Users/founder/Projects/founder-os/assets/architecture_diagram_v2.png',
    mimeType: 'image/png',
    fileSize: 842000,
    status: 'indexed',
    indexedAt: '2026-11-21T09:15:00Z',
  },
  {
    id: 'asset-3',
    fileName: 'all_hands_q3_recording.mp3',
    filePath: '/Users/founder/Media/Audio/all_hands_q3_recording.mp3',
    mimeType: 'audio/mpeg',
    fileSize: 42100000,
    status: 'indexed',
    indexedAt: '2026-11-21T11:04:00Z',
  },
  {
    id: 'asset-4',
    fileName: 'engine_core.rs',
    filePath: '/Users/founder/Projects/founderos/crates/runtime/src/engine_core.rs',
    mimeType: 'text/rust',
    fileSize: 18400,
    status: 'indexed',
    indexedAt: '2026-11-22T08:00:00Z',
  },
  {
    id: 'asset-5',
    fileName: 'corrupt_scan_2026.tiff',
    filePath: '/Users/founder/Documents/Scans/corrupt_scan_2026.tiff',
    mimeType: 'image/tiff',
    fileSize: 12400000,
    status: 'failed',
    indexedAt: '2026-11-22T10:18:00Z',
  },
];

export const errorAssets: AssetItem[] = [
  {
    id: 'asset-err-1',
    fileName: 'corrupt_scan_2026.tiff',
    filePath: '/Users/founder/Documents/Scans/corrupt_scan_2026.tiff',
    mimeType: 'image/tiff',
    fileSize: 12400000,
    status: 'failed',
    indexedAt: '2026-11-22T10:18:00Z',
  },
  {
    id: 'asset-err-2',
    fileName: 'locked_financials.pdf',
    filePath: '/Users/founder/Documents/Legal/locked_financials.pdf',
    mimeType: 'application/pdf',
    fileSize: 5120000,
    status: 'failed',
    indexedAt: '2026-11-22T10:19:00Z',
  },
];

export function generateSyntheticAssets(count = 17420, dirCount = 820): AssetItem[] {
  const exts = ['pdf', 'rs', 'ts', 'tsx', 'md', 'png', 'mp3', 'json', 'csv'];
  const mimes: Record<string, string> = {
    pdf: 'application/pdf',
    rs: 'text/rust',
    ts: 'text/typescript',
    tsx: 'text/typescript-jsx',
    md: 'text/markdown',
    png: 'image/png',
    mp3: 'audio/mpeg',
    json: 'application/json',
    csv: 'text/csv',
  };

  const assets: AssetItem[] = new Array(count);
  for (let i = 0; i < count; i++) {
    const dirIdx = i % dirCount;
    const ext = exts[i % exts.length];
    const name = `file_${i}.${ext}`;
    assets[i] = {
      id: `synthetic-${i}`,
      fileName: name,
      filePath: `/Users/founder/Workspace/Project_${dirIdx}/${name}`,
      mimeType: mimes[ext] || 'application/octet-stream',
      fileSize: 1024 + ((i * 37) % 50000000),
      status: i % 100 === 0 ? 'failed' : 'indexed',
      indexedAt: '2026-11-22T12:00:00Z',
    };
  }
  return assets;
}
