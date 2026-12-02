import React, { useEffect, useState } from 'react';
import '../styles/hud-glass.css';

export interface HudCapabilitiesState {
  platform: string;
  vibrancyActive: boolean;
  continuousCorners: boolean;
  reduceTransparency: boolean;
}

interface HUDGlassShellProps {
  onKeyDown: (e: React.KeyboardEvent) => void;
  compact?: boolean;
  children: React.ReactNode;
}

function detectInitialPlatform(): string {
  if (typeof navigator === 'undefined') return 'win11';
  const ua = navigator.userAgent.toLowerCase();
  if (ua.includes('mac')) return 'macos';
  if (ua.includes('linux')) return 'linux';
  return 'win11';
}

export const HUDGlassShell: React.FC<HUDGlassShellProps> = ({ onKeyDown, compact = false, children }) => {
  const [caps, setCaps] = useState<HudCapabilitiesState>(() => ({
    platform: detectInitialPlatform(),
    vibrancyActive: false,
    continuousCorners: false,
    reduceTransparency: false,
  }));

  useEffect(() => {
    if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
      void import('@tauri-apps/api/core')
        .then(({ invoke }) => invoke('set_hud_compact', { compact }))
        .catch(() => {});
    }
  }, [compact]);

  useEffect(() => {
    document.documentElement.classList.add('hud-root');
    const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
    const mq = typeof window.matchMedia === 'function'
      ? window.matchMedia('(prefers-reduced-transparency: reduce)')
      : null;

    const syncReduce = async (reduced: boolean) => {
      if (!isTauri) {
        setCaps((prev) => ({ ...prev, reduceTransparency: reduced }));
        return;
      }
      try {
        const { invoke } = await import('@tauri-apps/api/core');
        const next = await invoke<HudCapabilitiesState>('set_hud_reduce_transparency', { enabled: reduced });
        setCaps(next);
      } catch {
        setCaps((prev) => ({ ...prev, reduceTransparency: reduced }));
      }
    };

    const init = async () => {
      const reduced = Boolean(mq?.matches);
      if (isTauri) {
        try {
          const { invoke } = await import('@tauri-apps/api/core');
          const res = reduced
            ? await invoke<HudCapabilitiesState>('set_hud_reduce_transparency', { enabled: true })
            : await invoke<HudCapabilitiesState>('get_hud_platform_capabilities');
          setCaps(res);
          return;
        } catch {
          // Fall back cleanly
        }
      }
      setCaps((prev) => ({ ...prev, reduceTransparency: reduced }));
    };

    void init();
    const onChange = (ev: MediaQueryListEvent) => void syncReduce(ev.matches);
    mq?.addEventListener?.('change', onChange);
    return () => {
      mq?.removeEventListener?.('change', onChange);
      document.documentElement.classList.remove('hud-root');
    };
  }, []);

  return (
    <div
      className="hud-shell"
      data-platform={caps.platform}
      data-compact={compact ? 'true' : 'false'}
      data-vibrancy={caps.vibrancyActive && !caps.reduceTransparency ? 'true' : 'false'}
      data-reduced-transparency={caps.reduceTransparency ? 'true' : 'false'}
      onKeyDown={onKeyDown}
    >
      {children}
    </div>
  );
};
