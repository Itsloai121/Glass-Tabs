import init, { start_dropdown } from './app.js';

// opens at last time's size, so it doesn't jump while the tabs load
const height = Number(localStorage.getItem('gt-h'));
if (height > 0 && !location.search) document.body.style.minHeight = `${height}px`;

await init({ module_or_path: new URL('app_bg.wasm', import.meta.url) });
await start_dropdown();
