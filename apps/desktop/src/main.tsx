import React from 'react';
import ReactDOM from 'react-dom/client';
import App from './App';
import { SummonHUD } from './components/SummonHUD';
import { MeetingPopupWindow } from './components/meeting/MeetingPopupWindow';

const isHudRoute =
  window.location.hash === '#hud' ||
  window.location.search.includes('window=hud') ||
  window.location.pathname.includes('/hud');

const isMeetingPopupRoute =
  window.location.hash === '#meeting-popup' ||
  window.location.search.includes('window=meeting-popup');

if (isHudRoute || isMeetingPopupRoute) {
  document.documentElement.classList.add('hud-root');
}

ReactDOM.createRoot(document.getElementById('root') as HTMLElement).render(
  <React.StrictMode>
    {isHudRoute ? <SummonHUD /> : isMeetingPopupRoute ? <MeetingPopupWindow /> : <App />}
  </React.StrictMode>
);
