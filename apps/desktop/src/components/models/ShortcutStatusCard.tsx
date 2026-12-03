import React, { useEffect, useState } from 'react';
import { Keyboard, CheckCircle2, AlertTriangle } from 'lucide-react';
import { Card } from '../ui/Card';
import { Chip } from '../ui/Chip';
import { Button } from '../ui/Button';
import { getHudShortcutConfig, registerHudShortcut, HudShortcutStatus } from '../../services/api';
import { isMac } from '../../utils/platform';

const OPTIONS_WIN_LINUX = ['Alt+Space', 'Alt+Shift+Space', 'Ctrl+Shift+Space'];
const OPTIONS_MAC = ['Option+Space'];

export const ShortcutStatusCard: React.FC = () => {
  const [status, setStatus] = useState<HudShortcutStatus | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    void getHudShortcutConfig().then(setStatus);
  }, []);

  const options = isMac() ? OPTIONS_MAC : OPTIONS_WIN_LINUX;
  const activeShortcut = status?.active_shortcut ?? null;
  const hasCollision = status?.status === 'collision' || (status !== null && !status.registered);

  const handleSelect = async (shortcut: string) => {
    setBusy(true);
    try {
      const next = await registerHudShortcut(shortcut);
      if (next) setStatus(next);
    } finally {
      setBusy(false);
    }
  };

  return (
    <Card variant="surface" style={{ padding: '24px' }}>
      <div style={{ display: 'flex', alignItems: 'flex-start', justifyContent: 'space-between', gap: '16px', flexWrap: 'wrap' }}>
        <div style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: '8px', flexWrap: 'wrap' }}>
            <Keyboard size={16} color="var(--color-secondary)" />
            <h3 style={{ margin: 0, fontSize: '18px', fontWeight: 'var(--font-medium)', color: 'var(--color-text)' }}>
              Quick Summon shortcut
            </h3>
            {status && (
              <Chip variant={hasCollision ? 'warning' : 'success'}>
                {hasCollision ? <AlertTriangle size={12} /> : <CheckCircle2 size={12} />}
                {activeShortcut ? `${activeShortcut} active` : 'Not registered'}
              </Chip>
            )}
          </div>
          <p style={{ margin: 0, fontSize: 'var(--text-xs)', color: 'var(--color-secondary)', lineHeight: 1.5 }}>
            Press anywhere on your computer to open instant search, ask AI, or check your clipboard.
          </p>
        </div>

        <div style={{ display: 'flex', alignItems: 'center', gap: '8px', flexWrap: 'wrap' }}>
          {options.map((opt) => {
            const isSelected = activeShortcut?.toLowerCase() === opt.toLowerCase();
            return (
              <Button
                key={opt}
                size="sm"
                variant={isSelected ? 'primary' : 'secondary'}
                disabled={busy}
                onClick={() => void handleSelect(opt)}
              >
                {opt}
              </Button>
            );
          })}
        </div>
      </div>

      {status?.error && (
        <div style={{ marginTop: '12px', fontSize: 'var(--text-xs)', color: 'var(--color-warning)', background: 'var(--color-warning-subtle)', padding: '8px 12px', borderRadius: 'var(--radius-sm)' }}>
          {status.error}
        </div>
      )}
    </Card>
  );
};
