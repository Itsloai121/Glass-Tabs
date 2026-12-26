// Passes the browser's events on to the Rust code (app.js + app_bg.wasm). The browser wants
// every listener in place right away, so they wait here for Rust to be ready.
import init, * as rust from './app.js';

const ready = init({ module_or_path: new URL('app_bg.wasm', import.meta.url) });
const on = (event, f) => event.addListener((...args) => { ready.then(() => f(...args)); });

on(chrome.runtime.onInstalled, rust.installed);
on(chrome.action.onClicked, rust.toggle);
on(chrome.commands.onCommand, async (command, tab) => {
  if (command === 'toggle-dock') rust.toggle(tab ?? (await chrome.tabs.query({ active: true, currentWindow: true }))[0]);
});
on(chrome.contextMenus.onClicked, (item, tab) => { if (item.menuItemId === 'gt-hide-site') rust.menu_clicked(tab); });

on(chrome.tabs.onUpdated, rust.tab_updated);
for (const name of ['onCreated', 'onActivated', 'onMoved', 'onAttached', 'onDetached', 'onRemoved']) {
  on(chrome.tabs[name], () => rust.tabs_changed());
}

// A page with open bubbles. What it says while Rust is still loading waits too: a line that is
// not listened to at once loses its messages.
chrome.runtime.onConnect.addListener((line) => {
  if (line.name !== 'gt-dock' || !line.sender?.tab) return;
  const window = line.sender.tab.windowId;
  on(line.onMessage, (message) => rust.page_asks(message, window));
  on(line.onDisconnect, () => rust.page_closed(line));
  ready.then(() => rust.page_opened(line, window));
});
chrome.runtime.onMessage.addListener((message, _sender, respond) => {
  if (message?.type !== 'gt-web') return;
  ready.then(() => rust.open_web(message.target, message.windowId)).finally(() => respond({ ok: true }));
  return true; // the answer comes later
});
