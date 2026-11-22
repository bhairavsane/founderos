import React from 'react';
import { SearchResultItem } from '../types.ts';

interface HUDPreviewPaneProps {
  item: SearchResultItem | null;
}

export const HUDPreviewPane: React.FC<HUDPreviewPaneProps> = ({ item }) => {
  if (!item) {
    return (
      <div style={{ flex: 1, display: 'flex', alignItems: 'center', justifyContent: 'center', color: 'var(--muted)', fontSize: '12px', padding: '24px', textAlign: 'center' }}>
        Select a result to preview grounded content
      </div>
    );
  }

  return (
    <div style={{ flex: 1, borderLeft: '1px solid var(--border)', background: '#0a0d14', padding: '20px', display: 'flex', flexDirection: 'column', gap: '14px', overflowY: 'auto' }}>
      <div>
        <div style={{ fontSize: '14px', fontWeight: 600, color: 'var(--text)', wordBreak: 'break-all' }}>
          {item.fileName}
        </div>
        <div style={{ fontSize: '11px', color: 'var(--muted)', marginTop: '4px', wordBreak: 'break-all' }}>
          {item.filePath}
        </div>
      </div>

      <div style={{ display: 'flex', gap: '8px', alignItems: 'center' }}>
        <span style={{ fontSize: '10px', background: '#1a2238', color: '#60a5fa', padding: '2px 8px', borderRadius: '4px', textTransform: 'uppercase', fontWeight: 700 }}>
          {item.modality}
        </span>
        <span style={{ fontSize: '11px', color: 'var(--muted)' }}>
          Match: {item.matchType.replace('_', ' ')} ({(item.score * 100).toFixed(0)}%)
        </span>
      </div>

      {item.modality === 'audio' && (
        <div style={{ background: '#111827', borderRadius: '6px', padding: '16px', border: '1px solid var(--border)' }}>
          <div style={{ fontSize: '12px', color: '#38bdf8', fontWeight: 600, marginBottom: '8px' }}>
            🎙️ Audio Playhead: {item.timestampOrPage ?? '00:00'}
          </div>
          <div style={{ display: 'flex', alignItems: 'center', gap: '3px', height: '36px', background: '#030712', padding: '0 8px', borderRadius: '4px' }}>
            {[40, 60, 25, 80, 95, 45, 70, 30, 85, 60, 50, 75, 90, 40, 65, 30].map((h, i) => (
              <div
                key={i}
                style={{
                  flex: 1,
                  height: `${h}%`,
                  background: i === 6 ? '#38bdf8' : 'rgba(255,255,255,0.2)',
                  borderRadius: '1px',
                }}
              />
            ))}
          </div>
        </div>
      )}

      {item.modality === 'video' && (
        <div style={{ background: '#111827', borderRadius: '6px', padding: '16px', border: '1px solid var(--border)' }}>
          <div style={{ fontSize: '12px', color: '#a78bfa', fontWeight: 600, marginBottom: '6px' }}>
            🎬 Sampled Video Frame: {item.timestampOrPage ?? '0s'}
          </div>
          <div style={{ height: '72px', background: '#030712', borderRadius: '4px', display: 'flex', alignItems: 'center', justifyContent: 'center', color: 'var(--muted)', fontSize: '11px', border: '1px dashed var(--border)' }}>
            Video keyframe at {item.timestampOrPage ?? '0s'}
          </div>
        </div>
      )}

      {item.modality === 'image' && (
        <div style={{ height: '90px', background: '#111827', borderRadius: '6px', display: 'flex', alignItems: 'center', justifyContent: 'center', color: 'var(--muted)', fontSize: '12px', border: '1px solid var(--border)' }}>
          🖼️ Image Preview
        </div>
      )}

      <div>
        <div style={{ fontSize: '11px', fontWeight: 600, color: 'var(--muted)', textTransform: 'uppercase', marginBottom: '6px' }}>
          Excerpt:
        </div>
        <div style={{ fontSize: '12px', color: '#e2e8f0', lineHeight: 1.5, background: 'rgba(255,255,255,0.02)', padding: '10px 12px', borderRadius: '6px', border: '1px solid rgba(255,255,255,0.06)' }}>
          "{item.snippet}"
        </div>
      </div>
    </div>
  );
};
