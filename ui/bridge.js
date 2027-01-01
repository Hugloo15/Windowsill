// Stands between the pages and the Rust side; runs before every page's own scripts
(() => {
  const OUT = new Set(['set', 'hot', 'grab', 'type', 'settings', 'media', 'system', 'timer', 'shelfadd', 'shelfdel', 'shelfopen', 'shelfdrag', 'note', 'clearnotes', 'call', 'discord', 'page', 'open', 'new', 'quitapp', 'pin', 'unpin', 'order', 'addapp', 'drop', 'pickphotos', 'pickpicture', 'log', 'felt', 'match', 'quit', 'vol', 'clip', 'soundtab', 'up', 'agenda', 'pong', 'pageerror']);
  const IN = new Set(['state', 'weather', 'song', 'lyrics', 'apps', 'shown', 'enter', 'leave', 'tab', 'timer', 'done', 'shelf', 'tucked', 'note', 'recent', 'call', 'links', 'clips', 'agenda', 'mixer', 'stats', 'drag', 'parse', 'quiet']);
  const invoke = (c, a) => window.__TAURI_INTERNALS__.invoke(c, a), ears = {}, queue = []; let busy = false;
  // One message at a time, so they arrive in the order they were sent. One that takes long (a file dialog, a drag) doesn't hold up the rest
  function next() {
    const m = queue.shift(); if (!m) { busy = false; return; } busy = true; let over = false; const on = () => { if (!over) { over = true; clearTimeout(t); next(); } }, t = setTimeout(on, 300);
    try { Promise.resolve(invoke('send', m)).then(on, on); } catch { on(); }
  }
  const now = c => { try { Promise.resolve(invoke('send', { c, a: [] })).catch(() => {}); } catch {} };
  const send = (c, ...a) => { if (!OUT.has(c)) return; while (a.length && a[a.length - 1] === undefined) a.pop(); queue.push({ c, a }); if (!busy) next(); };
  window.sill = {
    init: async () => { const d = await invoke('init'); if (!d.state.city) { const z = Intl.DateTimeFormat().resolvedOptions().timeZone || ''; d.state.city = !z || /^(Etc|UTC|GMT)/.test(z) ? 'Amsterdam' : z.split('/').pop().replace(/_/g, ' '); send('set', { city: d.state.city }); } return d; }, calendar: (c, v) => invoke('calendar', { c, v }), fonts: () => invoke('fonts'), send,
    on: (c, f) => { if (IN.has(c)) (ears[c] ||= []).push(f); },
    shelve: paths => send('shelfadd', paths), drop: paths => send('drop', paths),
  };
  window.__sill = (c, d) => { for (const f of ears[c] || []) try { f(d); } catch (e) { reportError(e); } };
  window.__ping = () => now('pong');
  addEventListener('pointerdown', () => now('felt'), true); // tells that the press really arrived; doesn't wait in the queue
  let told = 0; const tell = t => { if (told++ < 20) send('pageerror', String(t).slice(0, 600)); };
  addEventListener('error', e => { if (!/^ResizeObserver loop/.test(e.message)) tell(`${e.message} (${(e.filename || '').split('/').pop()}:${e.lineno}:${e.colno})`); });
  addEventListener('unhandledrejection', e => tell(e.reason?.stack || e.reason));
  // Files come in through 'drag'; this only keeps a dropped one from replacing the page
  for (const k of ['dragover', 'drop']) addEventListener(k, e => { if (e.dataTransfer?.types.includes('Files')) e.preventDefault(); });
})();
