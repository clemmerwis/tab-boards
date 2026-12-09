import { createApp } from 'vue';
import App from './App.vue';
import './styles.css';
import { boot } from './store.js';

// The page's own right-click menu has no place on a board; fields keep theirs.
window.addEventListener('contextmenu', (e) => {
  if (!/^(INPUT|TEXTAREA)$/.test(e.target.tagName)) e.preventDefault();
});

// Whatever no part of the window has taken is refused here. Left alone, a link dropped on
// a bare spot would load that website in the app's own window.
window.addEventListener('dragover', (e) => {
  if (e.defaultPrevented) return;
  e.preventDefault();
  if (e.dataTransfer) e.dataTransfer.dropEffect = 'none';
});
window.addEventListener('drop', (e) => {
  if (!e.defaultPrevented) e.preventDefault();
});

boot().then(() => createApp(App).mount('#app'));
