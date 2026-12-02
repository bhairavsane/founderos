import { SearchResultItem, SourceChunk, CitationItem } from '../types';

export const emptySearchResults: SearchResultItem[] = [];

export const standardSearchResults: SearchResultItem[] = [
  {
    id: 'res-1',
    assetId: 'asset-doc-1',
    fileName: 'board_meeting_minutes_2026.pdf',
    filePath: '/Users/founder/Documents/Legal/board_meeting_minutes_2026.pdf',
    modality: 'text',
    snippet: 'Discussion of Q4 runway extension and local edge deployment architecture.',
    timestampOrPage: 'Page 4',
    score: 0.94,
    matchType: 'hybrid_fused',
  },
  {
    id: 'res-2',
    assetId: 'asset-img-1',
    fileName: 'architecture_diagram_v2.png',
    filePath: '/Users/founder/Projects/founder-os/assets/architecture_diagram_v2.png',
    modality: 'image',
    snippet: 'System topology depicting local embedding pipeline and SQLite FTS5 database.',
    score: 0.88,
    matchType: 'vector_semantic',
  },
  {
    id: 'res-3',
    assetId: 'asset-aud-1',
    fileName: 'all_hands_q3_recording.mp3',
    filePath: '/Users/founder/Media/Audio/all_hands_q3_recording.mp3',
    modality: 'audio',
    snippet: 'Transcription: We decided that offline-first privacy is our highest priority.',
    timestampOrPage: '14:22',
    score: 0.82,
    matchType: 'lexical_fts',
  },
];

export const longTextSearchResults: SearchResultItem[] = [
  {
    id: 'res-long-1',
    assetId: 'asset-long-1',
    fileName: 'Strategic_Plan_2026_Final_Draft_Reviewed_By_Board_With_Annotations_And_Financial_Appendices_Final.pdf',
    filePath: '/Users/founder/Documents/Archive/Corporate/Legal/Drafts/Subcommittees/Governance/2026/Q1/Strategic_Plan_2026_Final_Draft.pdf',
    modality: 'text',
    snippet: 'The overarching objective for the fiscal year involves comprehensive integration of localized semantic indices without reliance on cloud inference or third-party vector endpoints. All data remain strictly on-device with deterministic verification.',
    timestampOrPage: 'Page 142',
    score: 0.96,
    matchType: 'hybrid_fused',
  },
  {
    id: 'res-unicode-1',
    assetId: 'asset-unicode-1',
    fileName: 'レポート_2026年度第3四半期_業績推移と将来展望_確定版.docx',
    filePath: '/Users/founder/Documents/グローバル事業部/日本市場/レポート_2026年度第3四半期.docx',
    modality: 'text',
    snippet: 'ローカルAIアーキテクチャの導入により、セキュリティとプライバシーが大幅に向上しました。',
    timestampOrPage: 'Page 12',
    score: 0.91,
    matchType: 'vector_semantic',
  },
];

export const sourceChunksFixture: SourceChunk[] = [
  {
    chunkId: 'chunk-1',
    assetId: 'asset-doc-1',
    filePath: '/Users/founder/Documents/Legal/board_meeting_minutes_2026.pdf',
    displayName: 'board_meeting_minutes_2026.pdf',
    modality: 'text',
    pageNumber: 4,
    excerpt: 'The committee unanimously approved retaining 100% on-device data processing for enterprise clients.',
    score: 0.94,
  },
  {
    chunkId: 'chunk-2',
    assetId: 'asset-aud-1',
    filePath: '/Users/founder/Media/Audio/all_hands_q3_recording.mp3',
    displayName: 'all_hands_q3_recording.mp3',
    modality: 'audio',
    timestampStart: 862,
    timestampEnd: 890,
    excerpt: 'We decided that offline-first privacy is our highest priority across all upcoming releases.',
    score: 0.89,
  },
];

export const citationItemsFixture: CitationItem[] = [
  {
    fileName: 'board_meeting_minutes_2026.pdf',
    filePath: '/Users/founder/Documents/Legal/board_meeting_minutes_2026.pdf',
    citationType: 'native',
    evidence: 'The committee unanimously approved retaining 100% on-device data processing for enterprise clients.',
    timestampOrPage: 'Page 4',
  },
  {
    fileName: 'all_hands_q3_recording.mp3',
    filePath: '/Users/founder/Media/Audio/all_hands_q3_recording.mp3',
    citationType: 'derived',
    evidence: 'We decided that offline-first privacy is our highest priority across all upcoming releases.',
    timestampOrPage: '14:22',
  },
];
