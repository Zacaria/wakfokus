import './app.css';
import App from './App.svelte';
import Overlay from './Overlay.svelte';
import CalibrationOverlay from './CalibrationOverlay.svelte';
import Kikimeter from './Kikimeter.svelte';
import KikimeterHandle from './KikimeterHandle.svelte';
import MonstersWindow from './MonstersWindow.svelte';
import DungeonWindow from './DungeonWindow.svelte';

const target = document.getElementById('app');

if (!target) {
  throw new Error('Mount element not found');
}

const params = new URLSearchParams(window.location.search);
const mode = params.get('window') || params.get('mode');

if (mode === 'notify' || mode === 'calibrate' || mode === 'kikimeter' || mode === 'kikimeter-handle' || mode === 'monsters' || mode === 'dungeon') {
  document.body.classList.add('overlay-window');
  document.documentElement.classList.add('overlay-window');
  target.classList.add('overlay-window');
}

const app =
  mode === 'notify'
    ? new Overlay({ target })
    : mode === 'calibrate'
      ? new CalibrationOverlay({ target, props: { } })
      : mode === 'kikimeter'
        ? new Kikimeter({ target })
        : mode === 'kikimeter-handle'
          ? new KikimeterHandle({ target })
          : mode === 'monsters'
            ? new MonstersWindow({ target })
            : mode === 'dungeon'
              ? new DungeonWindow({ target })
              : new App({ target });

export default app;
