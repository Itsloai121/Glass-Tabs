// Brings Glass Tabs' Rust code (page.js + page_bg.wasm) into a page. It loads before the
// website's own scripts, so it hears every key first and Rust can keep the ones meant for
// Glass Tabs. (AI chats otherwise move everything you type into their own box.)
(() => {
  // Alt+S on any keyboard layout, but not AltGr letters (AltGr = Ctrl+Alt). The same rule as in
  // crates/core/src/keys.rs, for the moments when no Rust is running.
  const isAltS = (e) => e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey &&
    (/^[a-z]$/i.test(e.key || '') ? e.key.toLowerCase() === 's' : e.code === 'KeyS');
  const keep = (e) => { e.preventDefault(); e.stopImmediatePropagation(); };

  if (window !== window.top) { // a frame on the page only passes Alt+S up
    if (window.__glassTabsKeyGuard) return;
    window.__glassTabsKeyGuard = true;
    let taken = null; // the S that was pressed: letting it go is not for the website either
    window.addEventListener('keydown', (e) => {
      if (!isAltS(e)) return;
      keep(e);
      taken = e.code;
      if (!e.repeat) window.top.postMessage({ glassTabs: 'open-search' }, '*');
    }, true);
    window.addEventListener('keyup', (e) => {
      if (e.code !== taken) return;
      keep(e);
      taken = null;
    }, true);
    return;
  }

  const old = window.__glassTabsDock;
  if (old) {
    if (old.alive()) return;
    old.destroy();
  }
  if (!(document.documentElement instanceof HTMLElement)) return; // a picture or data file
  if (location.protocol === 'about:') return;

  let rust = null, starting = null;
  const start = () => (starting ??= (async () => {
    const code = await import(chrome.runtime.getURL('page.js'));
    await code.default({ module_or_path: chrome.runtime.getURL('page_bg.wasm') });
    await code.start();
    return (rust = code);
  })());
  const failed = (e) => console.debug('Glass Tabs could not start here:', e);

  const KEYS = ['keydown', 'keypress', 'keyup'];
  const guard = (e) => {
    if (rust) {
      if (rust.take_key(e)) e.stopImmediatePropagation(); // typing still works, the website just never hears it
    } else if (e.type === 'keydown' && isAltS(e)) {
      keep(e);
      if (!e.repeat) start().then((r) => r.open_search()).catch(failed);
    }
  };
  KEYS.forEach((name) => window.addEventListener(name, guard, true));

  window.__glassTabsDock = {
    alive: () => !!chrome.runtime?.id,
    destroy() {
      KEYS.forEach((name) => window.removeEventListener(name, guard, true));
      rust?.stop();
    },
  };

  chrome.runtime.onMessage.addListener((message, _sender, respond) => {
    if (message?.type !== 'gt-dock-toggle') return;
    start().then((r) => r.toggle(message.tabs)).catch(failed);
    respond({ ok: true });
  });

  // a tab opened in the background gets its button when you first look at it
  const show = () => {
    if (document.hidden) document.addEventListener('visibilitychange', show, { once: true });
    else start().catch(failed);
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', show, { once: true });
  else show();
})();
