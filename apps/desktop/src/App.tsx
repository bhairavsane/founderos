import React, { useState, useMemo, useEffect, useCallback } from 'react';
import { Sidebar } from './components/Sidebar';
import { IndexingStatusPill } from './components/IndexingStatusPill';
import { UniversalSearch } from './components/UniversalSearch';
import { AskNodra } from './components/AskNodra';
import { MeetingsView } from './components/MeetingsView';
import { MeetingAutoPopup } from './components/MeetingAutoPopup';
import { Library } from './components/Library';
import { ModelsIndexing } from './components/ModelsIndexing';
import { useMeetingDetector } from './hooks/useMeetingDetector';
import { NavTab, IndexingProgress, StartupStatus, ModelConfigState, CleanupStatusPayload } from './types';
import { indexingRunningFixture, indexingPausedFixture, indexingErrorFixture } from './fixtures/indexing';
import {
  fetchIndexingProgress, fetchStartupStatus, fetchModelStatus, isTauri,
  listenToIndexingProgress, listenToStartupStatus,
} from './services/api';
import { fetchCleanupStatus, listenToCleanupStatus, logFrontendEvent } from './services/libraryApi';

const DevGallery = import.meta.env.DEV ? React.lazy(() => import('./components/dev/DevGallery')) : null;
const isDevModeUrl = () =>
  typeof window !== 'undefined' &&
  (window.location.hash.startsWith('#/dev/gallery') ||
    new URLSearchParams(window.location.search).get('view') === 'gallery' ||
    new URLSearchParams(window.location.search).get('fixtures') === 'true');

function buildFixtureProgress(popoverMode: string | null): IndexingProgress | null {
  if (popoverMode === 'running') return indexingRunningFixture;
  if (popoverMode === 'paused') return indexingPausedFixture;
  if (popoverMode === 'error') return indexingErrorFixture;
  return null;
}

export const App: React.FC = () => {
  const [isDevRoute, setIsDevRoute] = useState(isDevModeUrl);
  const queryParams = useMemo(() => (typeof window === 'undefined' ? new URLSearchParams() : new URLSearchParams(window.location.search)), []);
  const rawTab = queryParams.get('tab') as NavTab | null;
  const [currentTab, setCurrentTab] = useState<NavTab>(!rawTab || rawTab === 'home' ? 'search' : rawTab);
  const [isSidebarCollapsed, setIsSidebarCollapsed] = useState(queryParams.get('collapsed') === 'true');
  const [openAttentionInLibrary, setOpenAttentionInLibrary] = useState(() => queryParams.get('sheet') === 'attention');
  const [searchInitialQuery, setSearchInitialQuery] = useState('');
  const [askInitialQuery, setAskInitialQuery] = useState('');
  const [indexingProgress, setIndexingProgress] = useState<IndexingProgress | null>(null);
  const [startupStatus, setStartupStatus] = useState<StartupStatus | null>(null);
  const [modelStatus, setModelStatus] = useState<ModelConfigState | null>(null);
  const [isFetchingModelStatus, setIsFetchingModelStatus] = useState(true);
  const [cleanupStatus, setCleanupStatus] = useState<CleanupStatusPayload>({ isCleaning: false, message: null });
  const { detector, startNotes, pauseNotes, resumeNotes, dismissPrompt, wipeLast60s, stopNotes } = useMeetingDetector();

  const hoverTab = (queryParams.get('hover') as NavTab) || null;
  const focusTab = (queryParams.get('focus') as NavTab) || null;
  const tooltipTab = (queryParams.get('tooltip') as NavTab) || null;
  const tooltipStatus = queryParams.get('tooltipStatus') === 'true';
  const popoverMode = queryParams.get('popover');
  const fixtureProgress = useMemo(() => buildFixtureProgress(popoverMode), [popoverMode]);

  const refreshModelStatus = useCallback(() => {
    fetchModelStatus()
      .then(setModelStatus)
      .catch(() => {})
      .finally(() => setIsFetchingModelStatus(false));
  }, []);

  useEffect(() => {
    const handleHash = () => setIsDevRoute(isDevModeUrl());
    window.addEventListener('hashchange', handleHash);
    return () => window.removeEventListener('hashchange', handleHash);
  }, []);

  useEffect(() => {
    fetchIndexingProgress().then((snap) => { if (snap) setIndexingProgress(snap); }).catch(() => {});
    fetchStartupStatus()
      .then(setStartupStatus)
      .catch(() => setStartupStatus({ vectorsLoaded: true, vectorCount: 0, engineReady: false, engineChecked: true, ollamaOnline: false }));
    fetchCleanupStatus().then(setCleanupStatus).catch(() => {});
    refreshModelStatus();

    let unsubIndex: (() => void) | undefined;
    let unsubStartup: (() => void) | undefined;
    let unsubCleanup: (() => void) | undefined;
    let unsubNav: (() => void) | undefined;
    listenToIndexingProgress(setIndexingProgress).then((fn) => { unsubIndex = fn; });
    listenToCleanupStatus(setCleanupStatus).then((fn) => { unsubCleanup = fn; });
    listenToStartupStatus((st) => { setStartupStatus(st); refreshModelStatus(); }).then((fn) => { unsubStartup = fn; });
    if (isTauri()) {
      void import('@tauri-apps/api/event')
        .then(({ listen }) => listen<string>('nodra:navigate-tab', (ev) => { if (ev.payload === 'meetings') setCurrentTab('meetings'); }))
        .then((fn) => { unsubNav = fn; })
        .catch(() => {});
    }

    const onWinError = (ev: ErrorEvent) => logFrontendEvent('ERROR', 'frontend', `${ev.message} (${ev.filename}:${ev.lineno})`);
    const onRejection = (ev: PromiseRejectionEvent) => logFrontendEvent('ERROR', 'frontend', `Unhandled promise: ${String(ev.reason)}`);
    const onContextMenu = (ev: MouseEvent) => {
      const el = ev.target instanceof HTMLElement ? ev.target : null;
      const isInput = Boolean(el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable));
      if (!isInput && !window.getSelection()?.toString()) ev.preventDefault();
    };
    window.addEventListener('error', onWinError);
    window.addEventListener('unhandledrejection', onRejection);
    window.addEventListener('contextmenu', onContextMenu);
    return () => {
      unsubIndex?.(); unsubStartup?.(); unsubCleanup?.(); unsubNav?.();
      window.removeEventListener('error', onWinError);
      window.removeEventListener('unhandledrejection', onRejection);
      window.removeEventListener('contextmenu', onContextMenu);
    };
  }, [refreshModelStatus]);

  useEffect(() => {
    const handleGlobalKeyDown = (e: KeyboardEvent) => {
      const key = e.key.toLowerCase();
      if (e.key === 'F5' || ((e.ctrlKey || e.metaKey) && (key === 'r' || key === 'p'))) { e.preventDefault(); return; }
      if ((e.ctrlKey || e.metaKey) && key === 'k') {
        e.preventDefault();
        if (currentTab === 'home' || currentTab === 'search') { window.dispatchEvent(new CustomEvent('nodra:focus-search')); }
        else { setCurrentTab('search'); window.setTimeout(() => window.dispatchEvent(new CustomEvent('nodra:focus-search')), 40); }
      }
    };
    window.addEventListener('keydown', handleGlobalKeyDown);
    return () => window.removeEventListener('keydown', handleGlobalKeyDown);
  }, [currentTab]);

  const handleOptimisticIndexingStart = useCallback((folderPath: string) => {
    const folderName = folderPath.split(/[\\/]/).filter(Boolean).pop() || folderPath;
    setIndexingProgress({
      runId: `pending-${Date.now()}`, state: 'running', stage: 'scanning',
      filesDone: 0, bytesDone: 0, skipped: 0, failed: 0, rssMb: 0, currentFile: { name: folderName, path: folderPath },
    });
  }, []);

  if (isDevRoute && DevGallery) {
    return (
      <div style={{ display: 'flex', flexDirection: 'column', width: '100vw', height: '100vh', overflow: 'hidden', background: 'var(--color-canvas)' }}>
        <div style={{ flex: 1, overflowY: 'auto' }}>
          <React.Suspense fallback={null}>
            <DevGallery initialTab={queryParams.get('fixtures') === 'true' ? 'fixtures' : 'primitives'} onBack={() => { window.location.hash = ''; setIsDevRoute(false); }} />
          </React.Suspense>
        </div>
      </div>
    );
  }

  return (
    <div style={{ display: 'flex', flexDirection: 'column', width: '100vw', height: '100vh', overflow: 'hidden', background: 'var(--color-canvas)' }}>
      <div style={{ display: 'flex', flex: 1, height: '100vh', minHeight: 0, overflow: 'hidden' }}>
        <Sidebar
          currentTab={currentTab}
          onSelectTab={setCurrentTab}
          isCollapsed={isSidebarCollapsed}
          onToggleCollapse={() => setIsSidebarCollapsed((prev) => !prev)}
          hoverTab={hoverTab}
          focusTab={focusTab}
          tooltipTab={tooltipTab}
          footerSlot={(
            <IndexingStatusPill
              isCollapsed={isSidebarCollapsed}
              initialOpen={Boolean(popoverMode)}
              liveProgress={indexingProgress}
              startupStatus={startupStatus}
              fixtureProgress={fixtureProgress}
              isModelSetupReady={modelStatus ? (modelStatus.ollamaConnected || !modelStatus.embeddingModel.includes('not installed')) : true}
              forceTooltip={tooltipStatus}
              onViewDetails={() => { setCurrentTab('library'); setOpenAttentionInLibrary(true); }}
            />
          )}
        />
        <main style={{ flex: 1, overflowY: 'auto', scrollbarGutter: 'stable', background: 'var(--color-canvas)', position: 'relative' }}>
          <div key={currentTab} className="nodra-view-enter" style={{ minHeight: '100%', height: currentTab === 'ask' ? '100%' : 'auto' }}>
            {(currentTab === 'search' || currentTab === 'home') && (
              <UniversalSearch initialQuery={searchInitialQuery} onAskAboutResults={(q) => { setAskInitialQuery(q); setCurrentTab('ask'); }} />
            )}
            {currentTab === 'ask' && (
              <AskNodra
                initialQuery={askInitialQuery}
                modelStatus={modelStatus}
                isEngineChecking={isFetchingModelStatus || (startupStatus ? !startupStatus.engineChecked : true)}
                onModelChange={refreshModelStatus}
                onNavigateToSearch={(q) => { setSearchInitialQuery(q); setCurrentTab('search'); }}
              />
            )}
            {currentTab === 'meetings' && <MeetingsView detector={detector} onIncinerate60s={wipeLast60s} />}
            {currentTab === 'library' && (
              <Library
                initialOpenAttention={openAttentionInLibrary}
                onCloseAttention={() => setOpenAttentionInLibrary(false)}
                indexingProgress={indexingProgress}
                cleanupStatus={cleanupStatus}
                onOptimisticIndexStart={handleOptimisticIndexingStart}
              />
            )}
            {currentTab === 'models' && <ModelsIndexing onModelConfigChanged={refreshModelStatus} />}
          </div>
        </main>
      </div>
      {!isTauri() && (
        <MeetingAutoPopup snapshot={detector} onStart={startNotes} onPause={pauseNotes} onResume={resumeNotes} onDismiss={dismissPrompt} onOpenCopilot={() => setCurrentTab('meetings')} onIncinerate60s={wipeLast60s} onStop={stopNotes} />
      )}
    </div>
  );
};

export default App;
