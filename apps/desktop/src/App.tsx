import React, { useState, useMemo, useEffect } from 'react';
import { TitleBar } from './components/TitleBar';
import { Sidebar } from './components/Sidebar';
import { IndexingStatusPill } from './components/IndexingStatusPill';
import { UniversalSearch } from './components/UniversalSearch';
import { AskFounderOS } from './components/AskFounderOS';
import { Library } from './components/Library';
import { ModelsIndexing } from './components/ModelsIndexing';
import { NavTab, IndexingProgress } from './types';

const DevGallery = import.meta.env.DEV
  ? React.lazy(() => import('./components/dev/DevGallery'))
  : null;

export const App: React.FC = () => {
  const [isDevRoute, setIsDevRoute] = useState(
    () => typeof window !== 'undefined' && (
      window.location.hash.startsWith('#/dev/gallery') ||
      new URLSearchParams(window.location.search).get('view') === 'gallery' ||
      new URLSearchParams(window.location.search).get('fixtures') === 'true'
    )
  );

  useEffect(() => {
    const handleHash = () => {
      setIsDevRoute(
        window.location.hash.startsWith('#/dev/gallery') ||
        new URLSearchParams(window.location.search).get('view') === 'gallery' ||
        new URLSearchParams(window.location.search).get('fixtures') === 'true'
      );
    };
    window.addEventListener('hashchange', handleHash);
    return () => window.removeEventListener('hashchange', handleHash);
  }, []);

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
  const hoverTab = (queryParams.get('hover') as NavTab) || null;
  const focusTab = (queryParams.get('focus') as NavTab) || null;
  const tooltipTab = (queryParams.get('tooltip') as NavTab) || null;
  const tooltipStatus = queryParams.get('tooltipStatus') === 'true';

  const handleViewAttentionDetails = () => {
    setCurrentTab('library');
    setOpenAttentionInLibrary(true);
  };

  const popoverMode = queryParams.get('popover');
  const fixtureProgress: IndexingProgress | null = useMemo(() => {
    if (popoverMode === 'running') {
      return {
        runId: 'fixture-run',
        state: 'running',
        stage: 'embedding',
        filesDone: 49,
        filesTotal: 100,
        bytesDone: 51200000,
        bytesTotal: 104857600,
        skipped: 0,
        failed: 0,
        etaSeconds: 14,
        rssMb: 120,
        currentFile: { name: 'q3-financial-report.pdf', path: '/docs/q3.pdf' },
      };
    }
    if (popoverMode === 'paused') {
      return {
        runId: 'fixture-run',
        state: 'paused',
        stage: 'parsing',
        filesDone: 32,
        filesTotal: 100,
        bytesDone: 33554432,
        bytesTotal: 104857600,
        skipped: 1,
        failed: 0,
        etaSeconds: 28,
        rssMb: 110,
        currentFile: { name: 'annual-presentation.pptx', path: '/docs/deck.pptx' },
      };
    }
    if (popoverMode === 'error') {
      return {
        runId: 'fixture-run',
        state: 'failed',
        stage: 'storing',
        filesDone: 42,
        filesTotal: 100,
        bytesDone: 44000000,
        bytesTotal: 104857600,
        skipped: 2,
        failed: 3,
        etaSeconds: 0,
        rssMb: 115,
        currentFile: { name: 'corrupt-scan.tiff', path: '/docs/corrupt-scan.tiff' },
        issues: [
          { fileName: 'corrupt-scan.tiff', filePath: '/docs/corrupt-scan.tiff', reason: 'Unsupported compression' },
          { fileName: 'confidential.pdf', filePath: '/docs/confidential.pdf', reason: 'Encrypted PDF' },
        ],
      };
    }
    return null;
  }, [popoverMode]);

  const navigateToSearch = (q: string) => {
    setSearchInitialQuery(q);
    setCurrentTab('search');
  };

  const navigateToAsk = (q: string) => {
    setAskInitialQuery(q);
    setCurrentTab('ask');
  };

  if (isDevRoute && DevGallery) {
    const galleryTab = queryParams.get('fixtures') === 'true' ? 'fixtures' : 'primitives';
    return (
      <div style={{ display: 'flex', flexDirection: 'column', width: '100vw', height: '100vh', overflow: 'hidden', background: 'var(--color-canvas)' }}>
        <TitleBar />
        <div style={{ flex: 1, overflowY: 'auto' }}>
          <React.Suspense fallback={null}>
            <DevGallery
              initialTab={galleryTab}
              onBack={() => {
                window.location.hash = '';
                setIsDevRoute(false);
              }}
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
              fixtureProgress={fixtureProgress}
              forceTooltip={tooltipStatus}
              onViewDetails={handleViewAttentionDetails}
            />
          )}
        />
        <main
          style={{
            flex: 1,
            overflowY: 'auto',
            background: 'var(--color-canvas)',
            position: 'relative',
          }}
        >
          {currentTab === 'search' && (
            <UniversalSearch
              initialQuery={searchInitialQuery}
              onAskAboutResults={navigateToAsk}
            />
          )}
          {currentTab === 'ask' && (
            <AskFounderOS
              initialQuery={askInitialQuery}
              onNavigateToSearch={navigateToSearch}
            />
          )}
          {currentTab === 'library' && (
            <Library
              initialOpenAttention={openAttentionInLibrary}
              onCloseAttention={() => setOpenAttentionInLibrary(false)}
            />
          )}
          {currentTab === 'models' && <ModelsIndexing />}
        </main>
      </div>
    </div>
  );
};

export default App;
