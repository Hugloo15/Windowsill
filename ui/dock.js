const bar = $('#dock'), appsEl = $('#apps'), tip = $('#tip'); let apps = [], menu = null, drag = null, shown = true;
$('#start').innerHTML = icon('layout-grid', 1); $('#quick').innerHTML = icon('wifi');
const HUES = ['#e0697a', '#d98a4a', '#5aa587', '#4b8fc9', '#8a72d6', '#c765a8', '#5b7f95'], hue = s => HUES[[...s].reduce((a, c) => a + c.charCodeAt(0), 0) % HUES.length];
function tick() { const d = new Date(); $('#time').textContent = two(d.getHours()) + ':' + two(d.getMinutes()); setTimeout(tick, (60 - d.getSeconds()) * 1000 + 50); }
function hot() {
  const w = bar.offsetWidth, h = bar.offsetHeight, x = (innerWidth - w) / 2, y = innerHeight - 10 - h, big = S.dock.magnify ? S.dock.size * .5 : 0;
  const rs = shown ? [[x, y - (appsEl.dataset.over ? big : 0), w, h + 10 + (appsEl.dataset.over ? big : 0)]] : []; if (menu) { const r = menu.getBoundingClientRect(); rs.push([r.x - 6, r.y - 6, r.width + 12, r.height + 24]); }
  const box = [x, y, w, h], k = rs.join('|') + '/' + box; if (k !== hot.last) { hot.last = k; sill.send('hot', rs, box); }
  align(bar, (screen.width - w) / 2, screen.height - 10 - h);
}
function render() {
  if (drag) return;
  const old = new Map($$('.app', appsEl).map(e => [e.dataset.id, e])), kids = []; let sep = false;
  for (const a of apps) {
    if (!a.pinned && !sep) { sep = true; if (kids.length) kids.push(el('<div class="sep"></div>')); }
    let e = old.get(a.id); if (!e) { e = el('<button class="app"><span class="ic"></span></button>'); e.dataset.id = a.id; }
    const h = a.icon ? `<img src="${a.icon}" alt="" draggable="false">` : `<span class="tile" style="background:${hue(a.name)}">${esc(a.name[0] || '?')}</span>`; if (e.h !== h) { e.h = h; e.firstElementChild.innerHTML = h; }
    e.setAttribute('aria-label', a.name); e.className = 'app' + (a.n ? ' run' : '') + (a.n > 1 ? ' many' : '') + (a.active ? ' active' : '') + (e.classList.contains('bounce') && !a.n ? ' bounce' : ''); kids.push(e);
  }
  if (kids.length !== appsEl.children.length || kids.some((k, i) => k !== appsEl.children[i])) { appsEl.replaceChildren(...kids); shrink(); }
  hot();
}
// Many open apps: make the dock smaller instead of running off the screen
function shrink() { const n = appsEl.children.length + 4, s = Math.min(S.dock.size, (innerWidth - 60) / (n * 1.18)); document.documentElement.style.setProperty('--s', s + 'px'); }
function mag(x) {
  const s = S.dock.size;
  for (const e of $$('.app', appsEl)) { let m = 1; if (x !== null && S.dock.magnify) { const r = e.getBoundingClientRect(), d = Math.abs(x - (r.x + r.width / 2)); m = 1 + .42 * Math.max(0, Math.cos(Math.min(1, d / (s * 2.3)) * Math.PI / 2)); } e.style.setProperty('--m', m.toFixed(3)); e.style.width = m > 1.001 ? `calc(var(--s)*${m.toFixed(3)})` : ''; }
}
const label = (t, e) => { if (!t || menu) return tip.classList.remove('on'); const r = e.getBoundingClientRect(); tip.textContent = t; tip.style.left = r.x + r.width / 2 + 'px'; tip.style.bottom = S.dock.size * (S.dock.magnify && e.classList.contains('app') ? 1.42 : 1) + 34 + 'px'; tip.classList.add('on'); };
let offT; function off() { mag(null); label(); const was = appsEl.dataset.over; delete appsEl.dataset.over; if (was) hot(); clearTimeout(offT); offT = setTimeout(hot, 200); }
bar.addEventListener('pointermove', e => {
  if (drag) return;
  const a = e.target.closest('.app'), over = !!e.target.closest('#apps');
  if (over) { if (!appsEl.dataset.over) { appsEl.dataset.over = 1; hot(); } mag(e.clientX); } else off();
  const t = a ? apps.find(x => x.id === a.dataset.id)?.name : { start: 'Start', quick: 'Wi-Fi, sound and more', time: 'Notifications and calendar' }[e.target.closest('button')?.id]; label(t, a || e.target.closest('button'));
});
bar.addEventListener('pointerleave', off); sill.on('leave', () => { off(); if (menu) shut(); });
appsEl.addEventListener('pointerdown', e => {
  const a = e.target.closest('.app'); if (!a || e.button) return; shut(); a.classList.add('press'); sill.send('grab', true);
  const x0 = e.clientX, pinned = apps.find(x => x.id === a.dataset.id)?.pinned; a.setPointerCapture(e.pointerId);
  const mv = ev => {
    if (!drag && pinned && Math.abs(ev.clientX - x0) > 7) { drag = a; mag(null); label(); a.classList.add('lifted'); }
    if (!drag) return; const ps = $$('.app', appsEl).filter(q => apps.find(x => x.id === q.dataset.id)?.pinned);
    a.style.translate = '0 0'; const r = a.getBoundingClientRect(), i = ps.indexOf(a), dx = ev.clientX - (r.x + r.width / 2), p = ps[i - 1], n = ps[i + 1];
    if (n && ev.clientX > n.getBoundingClientRect().x + n.offsetWidth / 2) n.after(a); else if (p && ev.clientX < p.getBoundingClientRect().x + p.offsetWidth / 2) p.before(a);
    const r2 = a.getBoundingClientRect(); a.style.translate = ev.clientX - (r2.x + r2.width / 2) + 'px -6px';
  };
  const up = ev => {
    a.removeEventListener('pointermove', mv); a.removeEventListener('pointerup', up); a.removeEventListener('pointercancel', up); a.classList.remove('press', 'lifted'); a.style.translate = ''; sill.send('grab', false);
    if (drag) { drag = null; const ids = $$('.app', appsEl).map(q => q.dataset.id); apps.sort((p, q) => ids.indexOf(p.id) - ids.indexOf(q.id)); sill.send('order', ids); }
    else if (ev.type === 'pointerup') { const it = apps.find(x => x.id === a.dataset.id); if (it && !it.n) { a.classList.add('bounce'); setTimeout(() => a.classList.remove('bounce'), 1000); } sill.send('open', a.dataset.id); }
  };
  a.addEventListener('pointermove', mv); a.addEventListener('pointerup', up); a.addEventListener('pointercancel', up);
});
appsEl.addEventListener('auxclick', e => { const a = e.target.closest('.app'); if (a && e.button === 1) sill.send('new', a.dataset.id); });
function shut() { if (menu) { menu.remove(); menu = null; hot(); } }
bar.addEventListener('contextmenu', e => {
  e.preventDefault(); shut(); const a = e.target.closest('.app'), it = a && apps.find(x => x.id === a.dataset.id), m = [];
  if (it) { m.push(['app-window', it.n ? 'New window' : 'Open', 'new', it.id], it.pinned ? ['pin-off', 'Remove from dock', 'unpin', it.id] : ['pin', 'Keep in dock', 'pin', it.id]); if (it.n) m.push(['x', it.n > 1 ? `Close ${it.n} windows` : 'Close window', 'quitapp', it.id]); }
  else m.push(['plus', 'Add an app', 'addapp'], ['settings', 'Dock settings', 'settings', 'dock']);
  menu = el('<div class="menu glass" role="menu"></div>'); for (const [i, t, c, arg] of m) { const b = el(`<button role="menuitem">${icon(i)}<span>${t}</span></button>`); b.onclick = () => { sill.send(c, arg); shut(); }; menu.append(b); }
  document.body.append(menu); off(); const r = (a || bar).getBoundingClientRect(), w = menu.offsetWidth, h = menu.offsetHeight, x = Math.max(8, Math.min(innerWidth - w - 8, (a ? r.x + r.width / 2 : e.clientX) - w / 2)), y = innerHeight - bar.offsetHeight - 22 - h;
  menu.style.left = x + 'px'; menu.style.top = y + 'px'; align(menu, (screen.width - innerWidth) / 2 + x, screen.height - innerHeight + y); hot();
});
$('#start').onclick = () => sill.send('system', 'start'); $('#quick').onclick = () => sill.send('system', 'quick'); $('#time').onclick = () => sill.send('system', 'notes');
sill.on('drag', d => { if (d.type === 'drop' && d.paths?.length) sill.drop(d.paths); });
sill.on('apps', a => { apps = a; if (S) render(); }); sill.on('shown', v => { shown = v; document.body.classList.toggle('away', !v); if (!v) { shut(); off(); } hot(); });
const apply = async s => { await paint(s); shrink(); render(); }; sill.on('state', apply); addEventListener('resize', () => S && (shrink(), hot()));
sill.init().then(async d => { await apply(d.state); window.up = 1; sill.send('up'); tick(); new ResizeObserver(() => !appsEl.dataset.over && hot()).observe(bar); });
