import React from 'react';
import ReactDOM from 'react-dom/client';
import './styles/index.css';

// The desktop widget is its own tiny page: it never loads the rest of the app, so it
// stays small in memory.
const isWidget = location.search.includes('widget');
const isPet = location.search.includes('pet');
const isIsland = location.search.includes('island');
const isClock = location.search.includes('clock');
const root = ReactDOM.createRoot(document.getElementById('root')!);

if (isIsland) {
  import('./features/Overlays').then(({ Island }) => root.render(<Island />));
} else if (isClock) {
  import('./features/Overlays').then(({ DesktopClock }) => root.render(<DesktopClock />));
} else if (isPet) {
  import('./features/Pet').then(({ Pet }) => root.render(<Pet />));
} else if (isWidget) {
  import('./features/Widget').then(({ Widget }) => root.render(<Widget />));
} else {
  import('./App').then(({ App }) =>
    root.render(
      <React.StrictMode>
        <App />
      </React.StrictMode>,
    ),
  );
}
