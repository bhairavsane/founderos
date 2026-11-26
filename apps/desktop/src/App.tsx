import React, { useState, useMemo, useEffect, useCallback } from 'react';
import { TitleBar } from './components/TitleBar';
import { Sidebar } from './components/Sidebar';
import { IndexingStatusPill } from './components/IndexingStatusPill';
import { Home } from './components/Home';
import { UniversalSearch } from './components/UniversalSearch';
import { AskFounderOS } from './components/AskFounderOS';
import { Library } from './components/Library';
import { ModelsIndexing } from './components/ModelsIndexing';
import { NavTab, IndexingProgress, StartupStatus, ModelConfigState } from './types';
import {
  indexingRunningFixture,
  indexingPausedFixture,
  indexingErrorFixture,
} from './fixtures/indexing';
import {
  fetchIndexingProgress,
  fetchStartupStatus,
  fetchModelStatus,
  listenToIndexingProgress,
  listenToStartupStatus,
} from './services/api';

const DevGallery = import.meta.env.DEV
  ? React.lazy(() => import('./components/dev/DevGallery'))
  : null;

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
  const queryParams = useMemo(() => {
    if (typeof window === 'undefined') return new URLSearchParams();
    return new URLSearchParams(window.location.search);
  }, []);

  const initialTab = (queryParams.get('tab') as NavTab) || 'search';
  const [currentTab, setCurrentTab] = useState<NavTab>(initialTab);
  const [isSidebarCollapsed, setIsSidebarCollapsed] = useState(queryParams.get('collapsed') === 'true');
  const [openAttentionInLibrary, setOpenAttentionInLibrary] = useState(
    () => queryParams.get('sheet') === 'attention'
  );
  const [searchInitialQuery, setSearchInitialQuery] = useState('');
  const [askInitialQuery, setAskInitialQuery] = useState('');
  const [indexingProgress, setIndexingProgress] = useState<IndexingProgress | null>(null);
  const [startupStatus, setStartupStatus] = useState<StartupStatus | null>(null);
  const [modelStatus, setModelStatus] = useState<ModelConfigState | null>(null);

  const hoverTab = (queryParams.get('hover') as NavTab) || null;
  const focusTab = (queryParams.get('focus') as NavTab) || null;
  const tooltipTab = (queryParams.get('tooltip') as NavTab) || null;
  const tooltipStatus = queryParams.get('tooltipStatus') === 'true';
  const popoverMode = queryParams.get('popover');
  const fixtureProgress = useMemo(() => buildFixtureProgress(popoverMode), [popoverMode]);

  const refreshModelStatus = useCallback(() => {
    fetchModelStatus().then(setModelStatus).catch(() => {});
  }, []);

  useEffect(() => {
    const handleHash = () => setIsDevRoute(isDevModeUrl());
    window.addEventListener('hashchange', handleHash);
    return () => window.removeEventListener('hashchange', handleHash);
  }, []);

  useEffect(() => {
    fetchIndexingProgress().then((snap) => { if (snap) setIndexingProgress(snap); }).catch(() => {});
    fetchStartupStatus().then(setStartupStatus).catch(() => {});
    refreshModelStatus();

    let unsubIndex: (() => void) | undefined;
    let unsubStartup: (() => void) | undefined;
    listenToIndexingProgress((prog) => setIndexingProgress(prog)).then((fn) => { unsubIndex = fn; });
    listenToStartupStatus((st) => {
      setStartupStatus(st);
      refreshModelStatus();
    }).then((fn) => { unsubStartup = fn; });

    return () => {
      if (unsubIndex) unsubIndex();
      if (unsubStartup) unsubStartup();
    };
  }, [refreshModelStatus]);

  useEffect(() => {
    const handleGlobalKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        if (currentTab === 'home' || currentTab === 'search') {
          window.dispatchEvent(new CustomEvent('founderos:focus-search'));
        } else {
          setCurrentTab('search');
          window.setTimeout(() => {
            window.dispatchEvent(new CustomEvent('founderos:focus-search'));
          }, 40);
        }
      }
    };
    window.addEventListener('keydown', handleGlobalKeyDown);
    return () => window.removeEventListener('keydown', handleGlobalKeyDown);
  }, [currentTab]);

  const handleOptimisticIndexingStart = useCallback((folderPath: string) => {
    const folderName = folderPath.split(/[\\/]/).filter(Boolean).pop() || folderPath;
    setIndexingProgress({
      runId: `pending-${Date.now()}`,
      state: 'running',
      stage: 'scanning',
      filesDone: 0,
      bytesDone: 0,
      skipped: 0,
      failed: 0,
      rssMb: 0,
      currentFile: { name: folderName, path: folderPath },
    });
  }, []);

  if (isDevRoute && DevGallery) {
    const galleryTab = queryParams.get('fixtures') === 'true' ? 'fixtures' : 'primitives';
    return (
      <div style={{ display: 'flex', flexDirection: 'column', width: '100vw', height: '100vh', overflow: 'hidden', background: 'var(--color-canvas)' }}>
        <TitleBar />
        <div style={{ flex: 1, overflowY: 'auto' }}>
          <React.Suspense fallback={null}>
            <DevGallery
              initialTab={galleryTab}
              onBack={() => { window.location.hash = ''; setIsDevRoute(false); }}
            />
          </React.Suspense>
        </div>
      </div>
    );
  }

  return (
    <div style={{ display: 'flex', flexDirection: 'column', width: '100vw', height: '100vh', overflow: 'hidden', background: 'var(--color-canvas)' }}>
      <TitleBar />
      <div style={{ display: 'flex', flex: 1, height: 'calc(100vh - 36px)', overflow: 'hidden' }}>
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
        <main style={{ flex: 1, overflowY: 'auto', background: 'var(--color-canvas)', position: 'relative' }}>
          {currentTab === 'home' && <Home modelStatus={modelStatus} />}
          {currentTab === 'search' && (
            <UniversalSearch
              initialQuery={searchInitialQuery}
              onAskAboutResults={(q) => { setAskInitialQuery(q); setCurrentTab('ask'); }}
            />
          )}
          {currentTab === 'ask' && (
            <AskFounderOS
              initialQuery={askInitialQuery}
              modelStatus={modelStatus}
              onModelChange={refreshModelStatus}
              onNavigateToSearch={(q) => { setSearchInitialQuery(q); setCurrentTab('search'); }}
            />
          )}
          {currentTab === 'library' && (
            <Library
              initialOpenAttention={openAttentionInLibrary}
              onCloseAttention={() => setOpenAttentionInLibrary(false)}
              indexingProgress={indexingProgress}
              onOptimisticIndexStart={handleOptimisticIndexingStart}
            />
          )}
          {currentTab === 'models' && <ModelsIndexing onModelConfigChanged={refreshModelStatus} />}
        </main>
      </div>
    </div>
  );
};

export default App;
