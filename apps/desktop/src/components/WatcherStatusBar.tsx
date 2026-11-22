import React, { useState, useEffect } from 'react';
import { listenToIndexingProgress } from '../services/api';

export interface IndexActivityItem {
  timestamp: string;
  filePath: string;
  action: string;
  reason: string;
}

interface WatcherStatusBarProps {
  activeWatchCount?: number;
  activityLog?: IndexActivityItem[];
}

export const WatcherStatusBar: React.FC<WatcherStatusBarProps> = ({
  activeWatchCount = 0,
  activityLog: initialLog = [],
}) => {
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [log, setLog] = useState<IndexActivityItem[]>(initialLog);
  const [isIndexing, setIsIndexing] = useState(false);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    listenToIndexingProgress((prog) => {
      setIsIndexing(prog.state === 'running');
      if (prog.currentFile) {
        const timeStr = new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' });
        setLog((prev) => [
          {
            timestamp: timeStr,
            filePath: prog.currentFile?.path || prog.currentFile?.name || '',
            action: prog.stage,
            reason: `${prog.modality || 'file'} indexed`,
          },
          ...prev.slice(0, 49),
        ]);
      }
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  return (
    <div style={{ position: 'relative' }}>
      {drawerOpen && (
        <div
          style={{
            position: 'absolute',
            bottom: '100%',
            right: '16px',
            width: '420px',
            maxHeight: '260px',
            overflowY: 'auto',
            background: 'var(--card)',
            border: '1px solid var(--border)',
            borderRadius: '8px 8px 0 0',
            padding: '12px 16px',
            boxShadow: '0 -4px 16px rgba(0,0,0,0.4)',
            zIndex: 100,
          }}
        >
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '8px' }}>
            <span style={{ fontSize: '12px', fontWeight: 600, color: 'var(--text)' }}>
              Watcher Activity Log (No Content)
            </span>
            <button
              onClick={() => setDrawerOpen(false)}
              style={{ background: 'transparent', border: 'none', color: 'var(--muted)', cursor: 'pointer', fontSize: '14px' }}
            >
              ✕
            </button>
          </div>
          {log.length === 0 ? (
            <div style={{ fontSize: '11px', color: 'var(--muted)', textAlign: 'center', padding: '16px 0' }}>
              No recent background watcher events.
            </div>
          ) : (
            <div style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
              {log.map((item, idx) => (
                <div
                  key={idx}
                  style={{
                    display: 'flex',
                    flexDirection: 'column',
                    gap: '2px',
                    fontSize: '11px',
                    padding: '6px 8px',
                    borderRadius: '4px',
                    background: '#0a0d14',
                    border: '1px solid rgba(255,255,255,0.05)',
                  }}
                >
                  <div style={{ display: 'flex', justifyContent: 'space-between', color: 'var(--muted)', fontSize: '10px' }}>
                    <span>{item.timestamp}</span>
                    <span style={{ color: '#60a5fa', textTransform: 'uppercase', fontWeight: 600 }}>{item.action}</span>
                  </div>
                  <div style={{ color: 'var(--text)', fontFamily: 'monospace', fontSize: '11px', wordBreak: 'break-all' }}>
                    {item.filePath.split(/[/\\]/).pop()}
                  </div>
                  <div style={{ color: 'var(--muted)', fontSize: '10px' }}>
                    Reason: {item.reason}
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      <div
        style={{
          height: '28px',
          background: '#090c14',
          borderTop: '1px solid var(--border)',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          padding: '0 16px',
          fontSize: '11px',
          color: 'var(--muted)',
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
          <span
            style={{
              width: '6px',
              height: '6px',
              borderRadius: '50%',
              background: isIndexing ? '#3b82f6' : activeWatchCount > 0 ? '#10b981' : '#6b7280',
            }}
          />
          <span>
            {isIndexing
              ? 'Pipeline: Ingestion in progress...'
              : activeWatchCount > 0
              ? `Background Watcher: ${activeWatchCount} folder(s) active`
              : 'Background Watcher: Standby'}
          </span>
        </div>
        <button
          onClick={() => setDrawerOpen((prev) => !prev)}
          style={{
            background: 'transparent',
            border: 'none',
            color: '#60a5fa',
            cursor: 'pointer',
            fontSize: '11px',
            padding: '2px 6px',
          }}
        >
          {drawerOpen ? 'Hide Log' : 'View Activity Log'}
        </button>
      </div>
    </div>
  );
};
