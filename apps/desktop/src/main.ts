import './app.css';
import App from './App.svelte';
import Overlay from './Overlay.svelte';
import CalibrationOverlay from './CalibrationOverlay.svelte';

const target = document.getElementById('app');

if (!target) {
  throw new Error('Mount element not found');
}

const mode = new URLSearchParams(window.location.search).get('window');

if (mode === 'notify' || mode === 'calibrate') {
  document.body.classList.add('overlay-window');
  document.documentElement.classList.add('overlay-window');
  target.classList.add('overlay-window');
}

const app =
  mode === 'notify'
    ? new Overlay({ target })
    : mode === 'calibrate'
      ? new CalibrationOverlay({ target, props: { } })
      : new App({ target });

export default app;
