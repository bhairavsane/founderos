import React, { useState, useEffect } from 'react';
import { listen } from '@tauri-apps/api/event';
import { AssetItem, IndexingProgress } from '../types';
import { ExternalLink } from './Icons';
import { fetchAssets, openSourceFile, indexDirectory } from '../services/api';

export const Library: React.FC = () => {
  const [assets, setAssets] = useState<AssetItem[]>([]);
  const [indexing, setIndexing] = useState(false);
  const [folderPath, setFolderPath] = useState('');
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [isDragOver, setIsDragOver] = useState(false);
  const [progress, setProgress] = useState<IndexingProgress | null>(null);

  useEffect(() => {
    fetchAssets().then(setAssets);
    let unlisten: (() => void) | undefined;
    listen<IndexingProgress>('indexing-progress', (e) => {
      setProgress(e.payload);
      if (e.payload.state === 'completed') {
        setStatusMessage(`Successfully indexed ${e.payload.filesDone} files.`);
        setIndexing(false);
        fetchAssets().then(setAssets);
      } else if (e.payload.state === 'cancelled') {
        setStatusMessage('Indexing cancelled.');
        setIndexing(false);
      }
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const handleIndexFolder = async (pathToIndex?: string) => {
    const dir = pathToIndex || folderPath.trim();
    if (!dir) return;
    setIndexing(true);
    setProgress(null);
    setStatusMessage(`Scanning ${dir}...`);
    try {
      const runId = await indexDirectory(dir);
      setStatusMessage(`Indexing started (run ${runId.slice(0, 8)})...`);
    } catch (e) {
      setStatusMessage(`Indexing failed: ${e}`);
      setIndexing(false);
    }
  };

  const handleDrop = (e: React.DragEvent) => {
    e.preventDefault();
    setIsDragOver(false);
    if (e.dataTransfer.files && e.dataTransfer.files.length > 0) {
      const droppedPath = (e.dataTransfer.files[0] as unknown as { path?: string }).path || folderPath;
      handleIndexFolder(droppedPath);
    }
  };

  const formatBytes = (bytes: number) => {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  };

  return (
    <div style={{ padding: '32px 40px', maxWidth: '960px', margin: '0 auto', width: '100%' }}>
      <div style={{ marginBottom: '20px' }}>
        <h1 style={{ fontSize: '24px', fontWeight: 600, color: 'var(--text)' }}>Knowledge Library</h1>
        <p style={{ color: 'var(--muted)', fontSize: '13px', marginTop: '4px' }}>
          Index company files into private local memory with universal 768-d vectors and FTS5.
        </p>
      </div>

      <div
        onDragOver={(e) => { e.preventDefault(); setIsDragOver(true); }}
        onDragLeave={() => setIsDragOver(false)}
        onDrop={handleDrop}
        style={{
          background: isDragOver ? '#1e284a' : 'var(--card)',
          border: isDragOver ? '2px dashed #3b82f6' : '1px solid var(--border)',
          borderRadius: '8px',
          padding: '16px 20px',
          marginBottom: '20px',
          display: 'flex',
          flexDirection: 'column',
          gap: '12px',
        }}
      >
        <div style={{ display: 'flex', gap: '10px' }}>
          <input
            type="text"
            value={folderPath}
            onChange={(e) => setFolderPath(e.target.value)}
            placeholder="Enter directory path (e.g. C:\docs or /path/to/docs)"
            style={{
              flex: 1,
              background: '#0d111d',
              border: '1px solid var(--border)',
              borderRadius: '6px',
              padding: '8px 12px',
              color: 'var(--text)',
              fontSize: '13px',
              outline: 'none',
            }}
          />
          <button
            onClick={() => handleIndexFolder()}
            disabled={indexing}
            style={{
              padding: '8px 18px',
              background: indexing ? '#4b5563' : '#2563eb',
              border: 'none',
              borderRadius: '6px',
              color: '#fff',
              fontWeight: 500,
              fontSize: '13px',
              cursor: indexing ? 'not-allowed' : 'pointer',
              whiteSpace: 'nowrap',
            }}
          >
            {indexing ? 'Indexing...' : '+ Index Directory'}
          </button>
        </div>
        <div style={{ fontSize: '12px', color: 'var(--muted)', display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <span>Supported: PDF, DOCX, TXT, PNG, JPG, WAV, MP4 · Drag & drop supported</span>
          {statusMessage && <span style={{ color: '#34d399', fontWeight: 500 }}>{statusMessage}</span>}
        </div>
        {indexing && progress && (
          <div style={{ marginTop: '8px', padding: '10px 14px', background: '#111827', borderRadius: '6px', border: '1px solid #1f2937' }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: '11px', color: '#93c5fd', marginBottom: '6px' }}>
              <span style={{ fontWeight: 600 }}>⚡ [{progress.filesDone}/{progress.filesTotal || '?'}] {progress.currentFile?.name || 'Processing...'}</span>
              <span>{Math.round((progress.filesDone / Math.max(progress.filesTotal || 1, 1)) * 100)}%</span>
            </div>
            <div style={{ width: '100%', height: '5px', background: '#374151', borderRadius: '3px', overflow: 'hidden' }}>
              <div
                style={{
                  height: '100%',
                  background: 'linear-gradient(90deg, #3b82f6, #60a5fa)',
                  width: `${(progress.filesDone / Math.max(progress.filesTotal || 1, 1)) * 100}%`,
                  transition: 'width 150ms ease-out',
                }}
              />
            </div>
          </div>
        )}
      </div>

      <div style={{ background: 'var(--card)', border: '1px solid var(--border)', borderRadius: '8px', overflow: 'hidden' }}>
        <table style={{ width: '100%', borderCollapse: 'collapse', textAlign: 'left', fontSize: '13px' }}>
          <thead>
            <tr style={{ borderBottom: '1px solid var(--border)', color: 'var(--muted)' }}>
              <th style={{ padding: '12px 16px' }}>Name</th>
              <th style={{ padding: '12px 16px' }}>Type</th>
              <th style={{ padding: '12px 16px' }}>Size</th>
              <th style={{ padding: '12px 16px' }}>Status</th>
              <th style={{ padding: '12px 16px' }}>Indexed At</th>
              <th style={{ padding: '12px 16px' }}>Action</th>
            </tr>
          </thead>
          <tbody>
            {assets.length === 0 ? (
              <tr>
                <td colSpan={6} style={{ padding: '36px 16px', textAlign: 'center', color: 'var(--muted)' }}>
                  No documents indexed yet. Enter a directory path above to index your files.
                </td>
              </tr>
            ) : (
              assets.map((a) => (
                <tr key={a.id} style={{ borderBottom: '1px solid var(--border)' }}>
                  <td style={{ padding: '12px 16px', fontWeight: 500, color: 'var(--text)' }}>{a.fileName}</td>
                  <td style={{ padding: '12px 16px', color: 'var(--muted)' }}>{a.mimeType}</td>
                  <td style={{ padding: '12px 16px', color: 'var(--muted)' }}>{formatBytes(a.fileSize)}</td>
                  <td style={{ padding: '12px 16px' }}>
                    <span style={{
                      padding: '2px 8px',
                      borderRadius: '4px',
                      fontSize: '11px',
                      fontWeight: 600,
                      background: a.status === 'indexed' ? '#064e3b' : '#374151',
                      color: a.status === 'indexed' ? '#34d399' : '#9ca3af',
                      textTransform: 'uppercase',
                    }}>
                      {a.status}
                    </span>
                  </td>
                  <td style={{ padding: '12px 16px', color: 'var(--muted)' }}>{a.indexedAt}</td>
                  <td style={{ padding: '12px 16px' }}>
                    <button
                      onClick={() => openSourceFile(a.filePath)}
                      title="Open Source"
                      style={{ background: 'transparent', border: 'none', color: '#60a5fa', cursor: 'pointer' }}
                    >
                      <ExternalLink size={14} />
                    </button>
                  </td>
                </tr>
              ))
            )}
          </tbody>
        </table>
      </div>
    </div>
  );
};
