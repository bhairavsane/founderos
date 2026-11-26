import React from 'react';
import ReactDOM from 'react-dom/client';
import App from './App';
import { SummonHUD } from './components/SummonHUD';

const isHudRoute =
  window.location.hash === '#hud' ||
  window.location.search.includes('window=hud') ||
  window.location.pathname.includes('/hud');

if (isHudRoute) {
  document.documentElement.classList.add('hud-root');
}

ReactDOM.createRoot(document.getElementById('root') as HTMLElement).render(
  <React.StrictMode>
    {isHudRoute ? <SummonHUD /> : <App />}
  </React.StrictMode>
);
