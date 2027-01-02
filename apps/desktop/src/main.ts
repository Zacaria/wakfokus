import '@fontsource-variable/instrument-sans';
import '@fontsource-variable/bricolage-grotesque';
import '@fontsource-variable/jetbrains-mono';
import { applyTheme, watchTheme } from './lib/theme';
import './app.css';
import App from './App.svelte';
import CalibrationOverlay from './CalibrationOverlay.svelte';
import Overlay from './Overlay.svelte';
import Kikimeter from './Kikimeter.svelte';
import Souffleur from './Souffleur.svelte';
import SouffleurDetail from './SouffleurDetail.svelte';
import KikimeterHandle from './KikimeterHandle.svelte';

const target = document.getElementById('app');

if (!target) {
  throw new Error('Mount element not found');
}

const params = new URLSearchParams(window.location.search);
const mode = params.get('window') || params.get('mode');

if (
  mode === 'notify' ||
  mode === 'calibrate' ||
  mode === 'kikimeter' ||
  mode === 'souffleur' ||
  mode === 'souffleur-detail' ||
  mode === 'kikimeter-handle'
) {
  document.body.classList.add('overlay-window');
  document.documentElement.classList.add('overlay-window');
  target.classList.add('overlay-window');
  applyTheme('dark'); // windows drawn over the game stay dark in both themes
} else {
  // The desktop window is transparent; only the rounded shell paints, so no square corner shows behind it.
  if ('__TAURI_IPC__' in window) {
    document.body.classList.add('app-window');
    document.documentElement.classList.add('app-window');
  }
  void watchTheme();
}

const app =
  mode === 'notify'
    ? new Overlay({ target })
    : mode === 'calibrate'
      ? new CalibrationOverlay({ target })
      : mode === 'souffleur-detail'
        ? new SouffleurDetail({ target })
        : mode === 'souffleur'
          ? new Souffleur({ target })
          : mode === 'kikimeter'
            ? new Kikimeter({ target })
            : mode === 'kikimeter-handle'
              ? new KikimeterHandle({ target })
              : new App({ target });

export default app;
