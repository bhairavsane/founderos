export type FileIconKind =
  | 'pdf'
  | 'sheet'
  | 'slides'
  | 'image'
  | 'audio'
  | 'video'
  | 'code'
  | 'json'
  | 'archive'
  | 'doc'
  | 'file';

export interface FileTypeDescriptor {
  kind: FileIconKind;
  label: string;
  color: string;
  tint: string;
}

const CODE_EXTS = new Set([
  'rs', 'ts', 'tsx', 'js', 'jsx', 'mjs', 'cjs', 'py', 'go', 'java',
  'kt', 'swift', 'c', 'cpp', 'h', 'hpp', 'cs', 'rb', 'php', 'sql',
  'sh', 'bash', 'ps1', 'css', 'scss', 'html', 'htm', 'vue', 'svelte',
]);
const DATA_EXTS = new Set(['json', 'yaml', 'yml', 'toml', 'xml', 'ini', 'env', 'conf']);
const SHEET_EXTS = new Set(['csv', 'tsv', 'xlsx', 'xls', 'ods', 'numbers']);
const SLIDE_EXTS = new Set(['pptx', 'ppt', 'odp', 'key']);
const IMG_EXTS = new Set(['png', 'jpg', 'jpeg', 'webp', 'svg', 'gif', 'bmp', 'ico', 'tiff']);
const AUDIO_EXTS = new Set(['mp3', 'wav', 'm4a', 'flac', 'ogg', 'aac', 'wma']);
const VIDEO_EXTS = new Set(['mp4', 'mov', 'webm', 'mkv', 'avi']);
const ARCHIVE_EXTS = new Set(['zip', 'tar', 'gz', 'bz2', '7z', 'rar']);
const DOC_EXTS = new Set(['md', 'mdx', 'txt', 'doc', 'docx', 'odt', 'pages', 'rtf', 'log']);
const MAIL_EXTS = new Set(['eml', 'mbox']);
const TRANSCRIPT_EXTS = new Set(['vtt', 'srt']);
const DESIGN_EXTS = new Set(['fig', 'excalidraw', 'drawio']);

export function describeFileType(fileName: string, mimeType = ''): FileTypeDescriptor {
  const ext = fileName.split('.').pop()?.toLowerCase() || '';
  const mime = mimeType.toLowerCase();

  if (fileName.startsWith('Notion:')) {
    return { kind: 'doc', label: 'Notion', color: '#e2e8f0', tint: 'rgba(148, 163, 184, 0.16)' };
  }
  if (fileName.startsWith('Slack #')) {
    return { kind: 'doc', label: 'Slack', color: '#e879f9', tint: 'rgba(232, 121, 249, 0.14)' };
  }
  if (MAIL_EXTS.has(ext) || mime === 'message/rfc822' || mime === 'application/mbox') {
    return { kind: 'doc', label: 'Mail', color: '#60a5fa', tint: 'rgba(96, 165, 250, 0.16)' };
  }
  if (ext === 'ics' || mime === 'text/calendar') {
    return { kind: 'doc', label: 'Calendar', color: '#38bdf8', tint: 'rgba(56, 189, 248, 0.14)' };
  }
  if (TRANSCRIPT_EXTS.has(ext)) {
    return { kind: 'audio', label: 'Transcript', color: '#818cf8', tint: 'rgba(129, 140, 248, 0.14)' };
  }
  if (DESIGN_EXTS.has(ext) || mime === 'application/x-figma') {
    return { kind: 'image', label: ext === 'fig' ? 'Figma' : 'Diagram', color: '#f472b6', tint: 'rgba(244, 114, 182, 0.14)' };
  }
  if (ext === 'ipynb') {
    return { kind: 'code', label: 'Notebook', color: '#fb923c', tint: 'rgba(251, 146, 60, 0.14)' };
  }

  if (ext === 'pdf' || mime.includes('pdf')) {
    return { kind: 'pdf', label: 'PDF', color: '#f87171', tint: 'rgba(248, 113, 113, 0.14)' };
  }
  if (SHEET_EXTS.has(ext) || mime.includes('spreadsheet') || mime.includes('csv')) {
    return { kind: 'sheet', label: ext.toUpperCase() || 'CSV', color: '#34d399', tint: 'rgba(52, 211, 153, 0.14)' };
  }
  if (SLIDE_EXTS.has(ext) || mime.includes('presentation')) {
    return { kind: 'slides', label: 'Slides', color: '#fbbf24', tint: 'rgba(251, 191, 36, 0.14)' };
  }
  if (IMG_EXTS.has(ext) || mime.startsWith('image/')) {
    return { kind: 'image', label: 'Image', color: '#2dd4bf', tint: 'rgba(45, 212, 191, 0.14)' };
  }
  if (AUDIO_EXTS.has(ext) || mime.startsWith('audio/')) {
    return { kind: 'audio', label: 'Audio', color: '#818cf8', tint: 'rgba(129, 140, 248, 0.14)' };
  }
  if (VIDEO_EXTS.has(ext) || mime.startsWith('video/')) {
    return { kind: 'video', label: 'Video', color: '#fb923c', tint: 'rgba(251, 146, 60, 0.14)' };
  }
  if (CODE_EXTS.has(ext)) {
    return { kind: 'code', label: ext.toUpperCase(), color: '#a78bfa', tint: 'rgba(167, 139, 250, 0.14)' };
  }
  if (DATA_EXTS.has(ext) || mime.includes('json') || mime.includes('xml')) {
    return { kind: 'json', label: ext ? ext.toUpperCase() : 'JSON', color: '#38bdf8', tint: 'rgba(56, 189, 248, 0.14)' };
  }
  if (ARCHIVE_EXTS.has(ext)) {
    return { kind: 'archive', label: ext.toUpperCase(), color: '#94a3b8', tint: 'rgba(148, 163, 184, 0.14)' };
  }
  if (ext === 'md' || ext === 'mdx') {
    return { kind: 'doc', label: 'Markdown', color: '#60a5fa', tint: 'rgba(96, 165, 250, 0.14)' };
  }
  if (DOC_EXTS.has(ext) || mime.startsWith('text/') || mime.includes('document')) {
    return { kind: 'doc', label: ext === 'docx' || ext === 'doc' ? 'Doc' : 'Text', color: '#93c5fd', tint: 'rgba(147, 197, 253, 0.12)' };
  }
  return { kind: 'file', label: ext ? ext.toUpperCase() : 'File', color: 'var(--color-secondary)', tint: 'var(--color-hairline)' };
}
