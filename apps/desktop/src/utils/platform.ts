export function isMac(): boolean {
  if (typeof navigator === 'undefined') return false;
  const platform = (navigator as unknown as { userAgentData?: { platform?: string } }).userAgentData?.platform || navigator.platform || navigator.userAgent;
  return /Mac|iPhone|iPod|iPad/i.test(platform);
}

export function getModKey(): string {
  return isMac() ? 'Cmd' : 'Ctrl';
}

export function formatShortcut(key: string): string {
  return isMac() ? `Cmd+${key}` : `Ctrl+${key}`;
}
