import React from 'react';
import { RotateCcw, EyeOff, FolderOpen, FileText } from 'lucide-react';
import { Sheet, Button } from '../ui';

export interface FileAttentionIssue {
  fileName: string;
  filePath: string;
  reason: string;
}

export interface NeedsAttentionSheetProps {
  isOpen: boolean;
  onClose: () => void;
  issues: FileAttentionIssue[];
  onRetry?: () => void;
  onRetryFile?: (filePath: string) => void;
  onIgnoreFile?: (filePath: string) => void;
  onShowInFolder?: (filePath: string) => void;
}

export const NeedsAttentionSheet: React.FC<NeedsAttentionSheetProps> = ({
  isOpen,
  onClose,
  issues,
  onRetry,
  onRetryFile,
  onIgnoreFile,
  onShowInFolder,
}) => {
  return (
    <Sheet
      isOpen={isOpen}
      onClose={onClose}
      title="Needs attention"
      description={`${issues.length} file${issues.length === 1 ? '' : 's'} could not be indexed into memory.`}
      footer={
        <>
          <Button variant="secondary" size="sm" onClick={onClose}>
            Dismiss
          </Button>
          {onRetry && (
            <Button variant="primary" size="sm" onClick={onRetry} leftIcon={<RotateCcw size={12} />}>
              Retry all
            </Button>
          )}
        </>
      }
    >
      <div style={{ display: 'flex', flexDirection: 'column', gap: '8px' }}>
        {issues.length === 0 ? (
          <div style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)', padding: '24px 0', textAlign: 'center' }}>
            No files currently require attention.
          </div>
        ) : (
          issues.map((issue, idx) => (
            <div
              key={idx}
              style={{
                display: 'flex',
                flexDirection: 'column',
                gap: '6px',
                padding: '10px 12px',
                borderRadius: 'var(--radius-sm)',
                background: 'var(--color-panel)',
                border: '1px solid var(--color-hairline)',
              }}
            >
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
                <div style={{ display: 'flex', alignItems: 'center', gap: '8px', overflow: 'hidden' }}>
                  <FileText size={14} color="var(--color-secondary)" style={{ flexShrink: 0 }} />
                  <span style={{ fontSize: 'var(--text-xs)', fontWeight: 'var(--font-medium)', color: 'var(--color-text)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                    {issue.fileName}
                  </span>
                </div>
                <span style={{ fontSize: '11px', color: 'var(--color-warning)', flexShrink: 0 }}>
                  {issue.reason}
                </span>
              </div>

              <div style={{ fontSize: '11px', color: 'var(--color-secondary)', fontFamily: 'var(--font-mono)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                {issue.filePath}
              </div>

              <div style={{ display: 'flex', gap: '6px', marginTop: '4px', justifyContent: 'flex-end' }}>
                <Button
                  size="sm"
                  variant="ghost"
                  onClick={() => onShowInFolder ? onShowInFolder(issue.filePath) : alert(`Location: ${issue.filePath}`)}
                  leftIcon={<FolderOpen size={11} />}
                  style={{ height: '24px', fontSize: '11px', padding: '0 8px' }}
                >
                  Show in folder
                </Button>
                <Button
                  size="sm"
                  variant="ghost"
                  onClick={() => onIgnoreFile ? onIgnoreFile(issue.filePath) : null}
                  leftIcon={<EyeOff size={11} />}
                  style={{ height: '24px', fontSize: '11px', padding: '0 8px' }}
                >
                  Ignore
                </Button>
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => onRetryFile ? onRetryFile(issue.filePath) : null}
                  leftIcon={<RotateCcw size={11} />}
                  style={{ height: '24px', fontSize: '11px', padding: '0 8px' }}
                >
                  Retry
                </Button>
              </div>
            </div>
          ))
        )}
      </div>
    </Sheet>
  );
};
