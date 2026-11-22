import React, { useState } from 'react';
import { Sidebar } from './components/Sidebar';
import { UniversalSearch } from './components/UniversalSearch';
import { AskFounderOS } from './components/AskFounderOS';
import { Library } from './components/Library';
import { ModelsIndexing } from './components/ModelsIndexing';
import { WatcherStatusBar } from './components/WatcherStatusBar';
import { IndexingBanner } from './components/IndexingBanner';
import { NavTab } from './types';

export const App: React.FC = () => {
  const [currentTab, setCurrentTab] = useState<NavTab>('search');
  const [searchInitialQuery, setSearchInitialQuery] = useState('');
  const [askInitialQuery, setAskInitialQuery] = useState('');

  const navigateToSearch = (q: string) => {
    setSearchInitialQuery(q);
    setCurrentTab('search');
  };

  const navigateToAsk = (q: string) => {
    setAskInitialQuery(q);
    setCurrentTab('ask');
  };

  return (
    <div style={{ display: 'flex', width: '100vw', height: '100vh', overflow: 'hidden' }}>
      <Sidebar currentTab={currentTab} onSelectTab={setCurrentTab} />
      <div style={{ flex: 1, display: 'flex', flexDirection: 'column', height: '100vh', overflow: 'hidden' }}>
        <div style={{ padding: '0 24px' }}>
          <IndexingBanner />
        </div>
        <main style={{ flex: 1, overflowY: 'auto', background: 'var(--bg)' }}>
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
          {currentTab === 'library' && <Library />}
          {currentTab === 'models' && <ModelsIndexing />}
        </main>
        <WatcherStatusBar />
      </div>
    </div>
  );
};

export default App;
