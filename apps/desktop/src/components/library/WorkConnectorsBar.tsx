import React, { useState } from 'react';
import { Archive, Database, Plug } from 'lucide-react';
import { Button } from '../ui';
import { getTapStatus, importWorkExportZip, pickArchiveFile, syncLocalNotionCache } from '../../services/connectorApi';
import { isTauri } from '../../services/api';

export interface WorkConnectorsBarProps {
  onStatus: (msg: string, variant: 'info' | 'success' | 'warning') => void;
  onRefreshed: () => void;
}

export const WorkConnectorsBar: React.FC<WorkConnectorsBarProps> = ({ onStatus, onRefreshed }) => {
  const [busy, setBusy] = useState(false);
  const [tapHint, setTapHint] = useState<string | null>(null);

  const handleSyncNotion = async () => {
    if (busy || !isTauri()) return;
    setBusy(true);
    try {
      const count = await syncLocalNotionCache();
      onStatus(`Synced ${count} local Notion pages.`, 'success');
      onRefreshed();
    } catch (e) {
      onStatus(e instanceof Error ? e.message : String(e), 'warning');
    } finally { setBusy(false); }
  };

  const handleImportZip = async () => {
    if (busy || !isTauri()) return;
    setBusy(true);
    try {
      const selected = await pickArchiveFile();
      if (selected) {
        const count = await importWorkExportZip(selected);
        onStatus(`Imported ${count} work channels/pages from archive.`, 'success');
        onRefreshed();
      }
    } catch (e) {
      onStatus(e instanceof Error ? e.message : String(e), 'warning');
    } finally { setBusy(false); }
  };

  const handleTapInfo = async () => {
    const info = await getTapStatus();
    if (!info || info.port === 0) {
      onStatus('Browser Work Tap is unavailable in preview mode.', 'info');
      return;
    }
    const hint = `http://127.0.0.1:${info.port}/v1/tap (Bearer ${info.token})`;
    setTapHint(hint);
    if (navigator.clipboard?.writeText) {
      void navigator.clipboard.writeText(hint);
    }
    onStatus(`Browser Tap ready on port ${info.port} (copied to clipboard).`, 'info');
  };

  return (
    <div style={{ display: 'flex', flexWrap: 'wrap', alignItems: 'center', gap: '8px', padding: '10px 16px', borderRadius: 'var(--radius-full)', background: 'var(--color-surface)', border: '1px solid var(--color-hairline)', boxShadow: '0 2px 8px rgba(17, 19, 23, 0.02)' }}>
      <span style={{ fontSize: 'var(--text-xs)', fontWeight: 500, color: 'var(--color-secondary)', marginRight: '4px' }}>
        Import from apps:
      </span>
      <Button variant="secondary" size="sm" leftIcon={<Database size={13} />} disabled={busy} onClick={() => void handleSyncNotion()}>
        Sync Notion app
      </Button>
      <Button variant="secondary" size="sm" leftIcon={<Archive size={13} />} disabled={busy} onClick={() => void handleImportZip()}>
        Import Slack / Notion .zip
      </Button>
      <Button variant="ghost" size="sm" leftIcon={<Plug size={13} />} onClick={() => void handleTapInfo()}>
        {tapHint ? 'Browser Tap copied' : 'Browser extension'}
      </Button>
    </div>
  );
};
