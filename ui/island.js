const isle = $('#isle'), body = $('#body'), skin = $('#skin'), shade = $('#shade'), air = $('#air'), ml = $('#ml'), mt = $('#mt'), mr = $('#mr'), tabs = $('#tabs'), now = $('#now'); let song = null, lyr = [], T = { on: false, left: 0, end: 0 }, shelf = [], tab = 'music', open = false, call = null, recent = [], unread = 0, note = null, queue = [], noteT, held = false, peek = '', peekT, closeT, openT, swell = 0, last = '', dragging = false;
const TABS = [['call', 'phone', 'Call'], ['music', 'music', 'Music'], ['timer', 'timer', 'Focus timer'], ['todo', 'list-todo', 'To-do'], ['shelf', 'inbox', 'Files'], ['sound', 'volume-2', 'Sound'], ['notes', 'bell', 'Notifications']], SIZE = { sound: [440, 268], music: [470, 200], timer: [400, 158], todo: [400, 268], shelf: [500, 190], call: [480, 214], notes: [440, 268] };
const ago = t => { const m = Math.round((Date.now() - t) / 60000); return m < 1 ? 'now' : m < 60 ? m + ' min' : Math.round(m / 60) + ' h'; }, len = () => { const s = Math.max(0, (Date.now() - call.since) / 1000 | 0), h = s / 3600 | 0; return (h ? h + ':' : '') + two((s / 60 | 0) % 60) + ':' + two(s % 60); }, key = p => p.id || p.name, head = p => p.pic ? `<img src="${p.pic}" alt="" decoding="sync">` : `<b>${esc((p.name || '?')[0])}</b>`;
const set = p => sill.send('set', p), clock = () => { const d = new Date(); return two(d.getHours()) + ':' + two(d.getMinutes()); };
const left = () => { const l = Math.max(0, T.on ? Math.ceil((T.end - Date.now()) / 1000) : T.left || S.timer * 60); return two(l / 60 | 0) + ':' + two(l % 60); };
// ---------- motion ----------
// The shape is one outline whose width, height, corners and position each hang on a spring. A new goal only changes what the spring pulls towards,
// so it can turn round halfway and keep its speed. Times are in seconds; a spring is set by how quick it is (quick) and how much it bounces (damp, 1 = not at all).
const calm = matchMedia('(prefers-reduced-motion:reduce)'), STEP = 1 / 480, spring = near => ({ x: 0, d: 0, v: 0, to: null, k: 0, c: 0, near });
const W = spring(.05), H = spring(.05), R = spring(.05), Y = spring(.05), P = spring(.002), SHAPE = [W, H, R, Y, P], F = []; let raf = 0, then = 0, lag = 0;
function aim(s, to, quick, damp) { if (s.to === to) return; const first = s.to === null; s.to = to; s.k = (2 * Math.PI / quick) ** 2; s.c = 2 * damp * Math.sqrt(s.k); if (first || calm.matches) { s.x = s.d = to; s.v = 0; } if (!raf) { then = 0; raf = requestAnimationFrame(frame); } }
function frame(t) {
  const all = F.length ? [...SHAPE, ...F.map(f => f.p)] : SHAPE; lag += then ? Math.min(.034, (t - then) / 1000) : .008; then = t;
  for (; lag >= STEP; lag -= STEP) for (const s of all) { s.v += (s.k * (s.to - s.x) - s.c * s.v) * STEP; s.x += s.v * STEP; }
  let moving = false; for (const s of all) if (Math.abs(s.to - s.x) < s.near && Math.abs(s.v) < s.near * 20) { s.x = s.d = s.to; s.v = 0; } else { s.d = s.x + s.v * lag; moving = true; } // d is what gets drawn: the part of a step that is left over counts too, or 144 Hz would shudder
  paint(); if (F.length && F.every(f => f.p.x === f.p.to)) land(); if (moving) raf = requestAnimationFrame(frame); else { raf = 0; lag = 0; }
}
// The notch with its two little curves at the top edge of the screen, or the pill (n goes from 0 to 1 between them). Corners ease in and out of the straight parts as on a phone, not plain circles
function outline(w, h, r, n) {
  const l = 340 - w / 2, q = 340 + w / 2, e = Math.max(0, 10 * (1 - 2 * n)), m = Math.max(0, 2 * n - 1), room = Math.min(w / 2, m ? h * (1 - m / 2) : h - e), f = v => v.toFixed(2);
  const side = (r, room) => { r = Math.min(r, room); const p = Math.min(1.28 * r, room), k = p ? (4 - 2.3431 * r / p) / 3 : 0; return [p, p * (1 - k)]; }, [p, b] = side(r, room), [u, a] = side(r * m, h - p);
  const top = m ? [`M${f(l + u)} 0C${f(l + a)} 0 ${f(l)} ${f(a)} ${f(l)} ${f(u)}`, `V${f(u)}C${f(q)} ${f(a)} ${f(q - a)} 0 ${f(q - u)} 0Z`] : [`M${f(l - e)} 0C${f(l - e * .448)} 0 ${f(l)} ${f(e * .448)} ${f(l)} ${f(e)}`, `V${f(e)}C${f(q)} ${f(e * .448)} ${f(q + e * .448)} 0 ${f(q + e)} 0Z`];
  return `path("${top[0]}V${f(h - p)}C${f(l)} ${f(h - b)} ${f(l + b)} ${f(h)} ${f(l + p)} ${f(h)}H${f(q - p)}C${f(q - b)} ${f(h)} ${f(q)} ${f(h - b)} ${f(q)} ${f(h - p)}${top[1]}")`;
}
function paint() { // only writes, never reads the layout
  const w = W.d, n = P.d; let h = H.d, y = Y.d; if (n < .5 && y > 0) { h += y; y = 0; } // a notch cannot leave the edge, so it stretches instead
  const e = 2 * Math.round(w / 2), s = isle.style; s.width = e + 'px'; s.marginLeft = -e / 2 + 'px'; s.height = Math.round(h) + 'px'; s.transform = `translateY(${y.toFixed(2)}px)`;
  shade.style.borderRadius = n > .5 ? R.d + 'px' : `0 0 ${R.d}px ${R.d}px`; skin.style.clipPath = outline(w, h, R.d, n);
  const at = (e, x) => e.style.transform = `translateX(${x.toFixed(2)}px)`; at(ml, 11 - w / 2); at(mr, w / 2 - 11); at(tabs, 12 - w / 2); at(now, w / 2 - 20);
  for (const f of F) { const p = f.p.d, mix = (a, b) => a + (b - a) * p, k = mix(f.a.w, f.b.w) / f.b.w; edge = 340 - w / 2, x = edge + mix(11 + f.a.x, f.in) + Math.min(1, Math.abs(p)) ** 4 * (f.b.x - f.in - edge); f.e.style.transform = `translate(${x.toFixed(2)}px,${mix(f.a.y, f.b.y).toFixed(2)}px) scale(${k.toFixed(4)})`; f.e.style.opacity = mix(1, f.o); if (f.r) f.e.style.borderRadius = Math.max(0, mix(6, 18)) / k + 'px'; else f.e.style.boxShadow = `0 0 0 ${Math.max(0, 2 * (1 - p)) / k}px #000`; }
}
let hot = '';
function size(w, h) {
  const pill = S.island.style === 'pill', away = document.body.classList.contains('away'), x = (innerWidth - w) / 2, t = pill ? 8 : 0, r = [away ? [x, 0, w, 5] : [x - 4, 0, w + 8, h + t + (open ? 10 : 2)]]; if (hot !== (hot = r.join())) sill.send('hot', r);
  const g = away ? 0 : swell, ww = w + g * 10, hh = h + g * 3, bounce = open ? .76 : note ? .68 : .74, up = (s, to) => to > s.x;
  if (g) { aim(W, ww, .3, .72); aim(H, hh, .3, .72); } else { aim(W, ww, up(W, ww) ? .42 : .34, up(W, ww) ? bounce : .94); aim(H, hh, up(H, hh) ? .46 : .36, up(H, hh) ? bounce + .02 : .94); }
  aim(R, open ? 30 + 2 * pill : note ? 26 + 2 * pill : 17, .36, 1); aim(P, +pill, .4, 1); const y = away ? (pill ? -h - 4 : 4 - h) : t; aim(Y, y, up(Y, y) ? .42 : .34, up(Y, y) ? .8 : 1);
  if (calm.matches) { cancelAnimationFrame(raf); raf = 0; paint(); } isle.style.visibility = 'visible';
}
// Things that are in both states travel between them: the cover, and the faces in a call. They hang on a spring too, so closing halfway brings them back
const spot = (n, top) => { const o = { x: 0, y: 0, w: n.offsetWidth }; for (; n && n !== top; n = n.offsetParent) { o.x += n.offsetLeft; o.y += n.offsetTop; } return o; };
function launch(to) {
  if (F.length && F.tab === tab) return F.forEach(f => aim(f.p, to, to ? .44 : .36, to ? .8 : .94)); land(); if (calm.matches || note) return;
  const pairs = [], page = body._v; if (tab === 'music') pairs.push([$('.v:not(.gh) .ma', ml), $('.v:not(.gh)>img.art', page)]); else if (tab === 'call') for (const a of $$('.v:not(.gh) .f:not(.gh)', ml)) pairs.push([a, $$('.ppl>div:not(.gh)', page).find(p => p.dataset.k === a.dataset.k)?.firstElementChild]);
  for (const [a, b] of pairs) { if (!a || !b) continue; const e = (b.matches('img') ? b : b.firstElementChild).cloneNode(true), p = spring(.002), cover = tab === 'music'; e.className = 'fly'; F.push({ e, a: spot(a, ml), b: spot(b, skin), in: spot(b, skin).x - 340 + SIZE[tab][0] / 2, p, r: cover, o: b.closest('.quiet') ? .72 : 1, hide: [a, b] }); e.style.width = e.style.height = b.offsetWidth + 'px'; a.dataset.jh = b.dataset.jh = ''; air.append(e); }
  F.tab = tab; F.forEach((f, i) => { aim(f.p, 1 - to, 1, 1); aim(f.p, to, (to ? .42 : .34) + i * .03, to ? .8 : .94); }); if (F.length) paint();
}
function land() { for (const f of F) { f.e.remove(); for (const n of f.hide) delete n.dataset.jh; } F.length = 0; }
// What leaves blurs, shrinks and fades quickly; what comes in does the reverse a moment later
const ease = z => { const o = 6.2 / z, d = o * Math.sqrt(1 - z * z); return `linear(${Array.from({ length: 41 }, (_, i) => i === 40 ? 1 : +(1 - Math.exp(-6.2 * i / 40) * (Math.cos(d * i / 40) + z * o / d * Math.sin(d * i / 40))).toFixed(4)).join()})`; }, SOFT = ease(.85), BOUNCY = ease(.55);
document.documentElement.style.setProperty('--soft', SOFT); document.documentElement.style.setProperty('--bouncy', BOUNCY);
let still = false; const quiet = (q, f) => { const was = still; still = still || q; try { return f(); } finally { still = was; } };
const gone = (n, to = 'scale(.92)') => { if (still) return n.remove(); n.classList.add('gh'); n.inert = true; const end = () => n.remove(); n.animate(calm.matches ? { opacity: 0 } : { opacity: 0, filter: 'blur(8px)', transform: to }, { duration: calm.matches ? 90 : 160, easing: 'ease-in', fill: 'forwards' }).onfinish = end; setTimeout(end, 500); };
const come = (n, delay = 15, from = 'scale(.88)') => { if (!still) n.animate(calm.matches ? [{ opacity: 0 }, { opacity: 1 }] : [{ opacity: 0, filter: 'blur(8px)', transform: from }, { opacity: 1, filter: 'blur(0)', transform: 'none' }], { duration: calm.matches ? 120 : 420, delay: calm.matches ? 0 : delay, easing: calm.matches ? 'ease' : SOFT, fill: 'backwards' }); };
const pop = (n, delay) => n && !calm.matches && n.animate([{ transform: 'scale(.4)' }, { transform: 'none' }], { duration: 560, delay, easing: BOUNCY, fill: 'backwards' });
const cross = (box, old, n) => { box.prepend(n); if (old) { gone(old); come(n); } };
// Each box holds one thing (.v). The same key means the same thing, which is only brought up to date; another key swaps it
function swap(box, k, html, c = '') {
  let v = box._v; if (v && box._k === k) { if (v._h !== html) { v._h = html; morph(v, html); } return v; }
  v = document.createElement('div'); v.className = 'v ' + c; v.innerHTML = v._h = html; cross(box, box._v, v); box._k = k; return box._v = v;
}
// Change what is there into the new html without rebuilding it, so focus, typed text, scrolling and running animations survive. data-k names an item in a list, data-i a thing that swaps, data-own is left alone
function morph(a, html) { const t = document.createElement('template'); t.innerHTML = html; kids(a, t.content); }
function patch(a, b) {
  if (a.nodeName !== b.nodeName) return a.replaceWith(b); if (a.nodeType !== 1) { if (a.data !== b.data) a.data = b.data; return; } if ('own' in a.dataset) return;
  const other = a.dataset.i !== b.dataset.i; for (const { name } of [...a.attributes]) if (name !== 'data-jh' && !b.hasAttribute(name)) a.removeAttribute(name); for (const { name, value } of [...b.attributes]) if (a.getAttribute(name) !== value) a.setAttribute(name, value);
  if (other) cross(a, a.querySelector(':scope>.v:not(.gh)'), b.firstElementChild); else kids(a, b);
}
function kids(a, b) {
  const old = [...a.childNodes].filter(n => !n.classList?.contains('gh')), fresh = [...b.childNodes], k = n => n.dataset?.k;
  if (![...old, ...fresh].some(k) || old.length === fresh.length && old.every((n, i) => k(n) === k(fresh[i]))) { fresh.forEach((n, i) => old[i] ? patch(old[i], n) : a.append(n)); old.slice(fresh.length).forEach(n => n.remove()); return; }
  // Something joined, left or moved: the others slide to their new place
  const was = still ? null : new Map(old.map(n => [n, [n.offsetLeft, n.offsetTop, n.offsetWidth, n.offsetHeight]])), by = new Map(old.map(n => [k(n) || n.nodeName, n])), kept = new Set(), added = []; let prev = null;
  for (const n of fresh) { let e = by.get(k(n) || n.nodeName); if (e && !kept.has(e)) patch(e, n); else added.push(e = n); kept.add(e); const next = prev ? prev.nextSibling : a.firstChild; if (next !== e) a.insertBefore(e, next); prev = e; }
  for (const n of old) if (!kept.has(n)) { if (was && n.nodeType === 1) { const [x, y, w, h] = was.get(n); n.style.cssText += `;position:absolute;margin:0;left:${x}px;top:${y}px;width:${w}px;height:${h}px`; } gone(n, 'scale(.7)'); }
  if (!was) return; added.forEach(n => n.nodeType === 1 && come(n, 40, 'scale(.7)')); if (!calm.matches) for (const n of old) if (kept.has(n) && n.nodeName !== 'U') { const [x, y] = was.get(n), dx = x - n.offsetLeft, dy = y - n.offsetTop; if (dx || dy) n.animate([{ transform: `translate(${dx}px,${dy}px)` }, { transform: 'translate(0,0)' }], { duration: 460, easing: SOFT, composite: 'add' }); }
}
// Digits that change roll over, the others stay where they are
function roll(e, text) {
  if (!e || e._t === text) return; const old = e._t; e._t = text; e.setAttribute('aria-label', text); const cell = c => { const v = document.createElement('span'); v.className = 'v'; v.textContent = c; return v; };
  if (!old || old.length !== text.length) return e.replaceChildren(...[...text].map(c => { const d = document.createElement('span'); d.className = 'd'; d.append(cell(c)); return d; }));
  [...text].forEach((c, i) => { if (c === old[i]) return; const d = e.children[i], v = cell(c); gone(d.querySelector('.v:not(.gh)'), 'translateY(-.3em) scale(.9)'); d.prepend(v); come(v, 0, 'translateY(.35em) scale(.9)'); });
}
// ---------- what it shows ----------
const ic = (n, f, c = '', text = '') => `<span class="ic ${c}" data-i="${n}"><span class="v">${icon(n, f)}${text}</span></span>`, cover = () => song.title + '|' + (song.art ? song.art.length + song.art.slice(-24) : '');
let seats = []; // up to three faces, which keep their seat; someone who talks gets one when there are more
function seated() {
  const o = call.people.filter(p => !p.me); if (!o.length) return call.people.slice(0, 1); seats = seats.filter(k => o.some(p => key(p) === k)); for (const p of o) if (seats.length < 3 && !seats.includes(key(p))) seats.push(key(p));
  const get = k => o.find(p => key(p) === k); for (const p of o) if (p.talking && !seats.includes(key(p))) { const i = seats.findLastIndex(k => !get(k).talking); if (i >= 0) seats[i] = key(p); } return seats.map(get);
}
function mini() {
  if (!S) return; const on = song && song.playing, eq = on ? '<span class="eq"><i></i><i></i><i></i><i></i></span>' : '', art = on ? (song.art ? `<img class="ma" src="${song.art}" alt="" decoding="sync">` : icon('music')) : '', a = art ? ['art' + cover(), art] : ['timer', icon('timer')];
  const put = (l, m, r) => { swap(ml, ...l); swap(mr, ...r); const v = swap(mt, ...m); v.style.width = (peek ? 250 : 102) + 'px'; if (m[0] === 'clock') roll(v, clock()); }, no = ['', ''], mid = S.island.time === false ? no : ['clock', ''];
  quiet(open || !!note, () => {
    if (call && !peek) put(['call', `<span class="stack">${seated().map(p => `<span class="f${p.talking ? ' talk' : ''}" data-k="${esc(key(p))}">${head(p)}</span>`).join('')}</span>`], mid, ['live', `<span class="off ${call.mute || call.deaf ? 'yes' : ''}">${ic(call.deaf ? 'headphone-off' : 'mic-off')}</span><span class="live">${len()}</span>`]);
    else if (peek) put(a, ['peek' + peek, `<span class="cut">${esc(peek)}</span>`], eq ? ['eq', eq] : no);
    else if (T.on) put(a, mid, ['left', `<span class="tl">${left()}</span>`]);
    else if (eq) put(a, mid, ['eq', eq]);
    else put(no, S.island.time === false ? no : ['clock', ''], no);
  });
  pulse(); if (open) return; if (note) return size(440, 78); size(peek ? 330 : call ? (mid === no ? 224 : 284) : T.on ? (mid === no ? 196 : 226) : art ? 196 : mid === no ? 96 : 124, 34);
}
const off = p => p.muted || p.deaf, KIND = { sound: () => '', call: () => '', notes: () => !!recent.length, music: () => !!song, timer: () => '', todo: () => '', shelf: () => !!shelf.length };
let mixer = null, turning = null;
const PAGE = {
  sound: () => { const row = (id, name, v, mute, pic) => `<li data-k="${esc(id)}" class="${mute ? 'hush' : ''}"><button data-mute="${esc(id)}" aria-pressed="${mute}" aria-label="${mute ? 'Unmute' : 'Mute'} ${esc(name)}">${pic}</button><div class="vol" data-vol="${esc(id)}" role="slider" aria-label="${esc(name)}" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${v}" style="--v:${v / 100}"><span class="cut">${esc(name)}</span><b>${mute ? 'Muted' : v}</b></div></li>`;
    return mixer?.all ? `<div class="snd"><ul>${row('*', 'Everything', mixer.all.v, mixer.all.mute, icon(mixer.all.mute ? 'volume-x' : 'volume-2'))}${mixer.apps.map(a => row(a.id, a.name, a.v, a.mute, a.icon ? `<img src="${a.icon}" alt="">` : icon('music'))).join('')}</ul></div>` : `<div class="empty">${icon('volume-2')}${mixer ? 'No speakers or headphones found' : 'Looking for your sound'}</div>`; },
  call: () => call ? `<div class="cal"><div class="ppl">${call.people.slice(0, call.people.length > 6 ? 5 : 6).map(p => `<div data-k="${esc(key(p))}" class="${p.talking ? 'talk' : ''} ${off(p) ? 'quiet' : ''}"><span>${head(p)}<i class="${off(p) ? 'yes' : ''}">${ic(p.deaf ? 'headphone-off' : 'mic-off')}</i></span><div class="cut">${esc(p.me ? 'You' : p.name)}</div></div>`).join('')}${call.people.length > 6 ? `<div data-k="+"><span><b>+${call.people.length - 5}</b></span><div>more</div></div>` : ''}</div><div class="act"><button data-c="mute" class="${call.mute ? 'on' : ''}" aria-pressed="${call.mute}">${ic(call.mute ? 'mic-off' : 'mic', 0, 'lb', call.mute ? 'Unmute' : 'Mute')}</button><button data-c="deaf" class="${call.deaf ? 'on' : ''}" aria-pressed="${call.deaf}">${ic(call.deaf ? 'headphone-off' : 'headphones', 0, 'lb', call.deaf ? 'Undeafen' : 'Deafen')}</button><button data-c="leave" class="bye">${ic('phone-off', 0, 'lb', 'Leave')}</button></div></div>` : '',
  notes: () => recent.length ? `<div class="nol"><ul>${recent.map(n => `<li data-k="${n.n}" data-n="${n.n}">${badge(n)}<div><div class="cut"><b>${esc(n.title)}</b></div><div class="cut dim">${esc(n.body || n.app)}</div></div><small>${ago(n.time)}</small></li>`).join('')}</ul><button data-clear>Clear all</button></div>` : `<div class="empty">${icon('bell')}No new notifications<small>${S.notes.on ? 'Messages from your apps show up here' : 'Turn them on in the settings'}</small></div>`,
  music: () => song ? `<div class="mus"><div class="cov" data-i="${esc(cover())}"><span class="v">${song.art ? `<img class="art" src="${song.art}" alt="" decoding="sync">` : `<div class="art">${icon('music')}</div>`}</span></div><div class="r"><div class="ti" data-i="${esc(song.title)}"><span class="v cut">${esc(song.title)}</span></div><div class="ar dim" data-i="${esc(song.title + song.artist)}"><span class="v cut">${esc(song.artist)}</span></div><div class="ln" data-own></div><div class="bar" data-own><i></i></div><div class="ctl"><button class="ib" data-m="down" aria-label="Quieter">${icon('volume-1')}</button><button class="ib" data-m="prev" aria-label="Previous">${icon('skip-back', 1)}</button><button class="ib" data-m="play" aria-label="Play or pause" style="font-size:22px">${ic(song.playing ? 'pause' : 'play', 1)}</button><button class="ib" data-m="next" aria-label="Next">${icon('skip-forward', 1)}</button><button class="ib" data-m="up" aria-label="Louder">${icon('volume-2')}</button></div></div></div>` : `<div class="empty">${icon('music')}Nothing playing<small>Start a song and it shows up here</small></div>`,
  timer: () => `<div class="tim"><div class="n" role="timer" data-own></div><div class="b"><button data-t="reset" aria-label="Reset">${icon('rotate-ccw')}</button><button class="go" data-t="go" aria-label="${T.on ? 'Pause' : 'Start'}">${ic(T.on ? 'pause' : 'play', 1)}</button></div></div>`,
  todo: () => `<div class="tod"><ul>${S.todos.map(t => `<li data-k="${esc(t.id)}" class="${t.done ? 'done' : ''}"><button class="bx" data-do="${t.id}" aria-label="Done">${icon('check')}</button><span class="cut">${esc(t.text)}</span></li>`).join('')}</ul><form><input data-own placeholder="Add something" maxlength="120" aria-label="Add a to-do"></form></div>`,
  shelf: () => shelf.length ? `<div class="she">${shelf.map((f, i) => `<div class="fi ${f.gone ? 'gone' : ''}" draggable="true" data-k="${esc(f.path)}" data-f="${i}" title="${esc(f.name)}">${f.icon ? `<img src="${f.icon}" alt="">` : `<div style="font-size:44px;display:grid;place-items:center;height:63px">${icon('file')}</div>`}<div class="cut">${esc(f.name)}</div><button data-x="${i}" aria-label="Take off">${icon('x')}</button></div>`).join('')}</div>` : `<div class="empty">${icon('inbox')}Drop files or pictures here<small>Keep them close, then drag them out where you need them</small></div>`,
};
const badge = n => `<span class="fc">${n.ic ? `<b>${icon(n.ic)}</b>` : n.face ? `<img src="${n.face}" alt="">` : n.icon ? `<img class="sq" src="${n.icon}" alt="">` : `<b>${esc((n.app || n.title || '?')[0])}</b>`}${n.face ? `<i>${icon('message-circle', 1)}</i>` : ''}</span>`;
// One message at a time; hovering keeps it there, clicking opens the app
function nextNote() {
  const had = !!note && !open; clearTimeout(noteT); note = queue.shift() || null; if (!note) swell = 0; document.body.classList.toggle('toast', !!note); if (!note) { document.body.classList.toggle('away', tucked && !open); return mini(); }
  document.body.classList.remove('away'); quiet(!had, () => swap($('#toast'), note.n, `${badge(note)}<div class="tx"><div class="cut"><b>${esc(note.title)}</b></div><div class="cl">${esc(note.body)}</div></div><small>${esc(note.app)}</small><button aria-label="Dismiss">${icon('x')}</button>`, 'tp'));
  if (!open) { pop($('#toast .tp .fc'), had ? 90 : 70); pop($('#toast .tp .fc i'), 230); } mini(); hold();
}
const hold = () => { clearTimeout(noteT); noteT = setTimeout(() => held ? hold() : nextNote(), queue.length ? 2800 : 5200); };
sill.on('note', n => { recent = [n, ...recent].slice(0, 20); unread++; if (open) return draw(); queue.push(n); if (queue.length > 4) queue.shift(); if (!note) nextNote(); });
sill.on('recent', r => { recent = r; unread = Math.min(unread, r.length); draw(); });
sill.on('call', c => { const started = c && !call; call = c; if (started) tab = 'call'; else if (!c && tab === 'call') tab = 'music'; glow(); draw(); mini(); if (started && !open && !note) flash(c.name ? 'In call: ' + c.name : 'In a call', 3000); });
$('#toast').addEventListener('click', e => { if (!note) return; if (!e.target.closest('button')) { sill.send('note', note.n); unread = Math.max(0, unread - 1); } held = false; nextNote(); });
let glowPic = ''; async function glow() { const p = call && (call.people.find(p => p.talking && !p.me) || call.people.find(p => !p.me) || call.people[0]); if (!p || p.pic === glowPic) return; glowPic = p.pic; const i = p.pic ? await img(p.pic) : null; document.documentElement.style.setProperty('--g', i ? fromPicture(i).accent : '#5b6cff'); }
let listening = false; const listen = () => { const v = open && tab === 'sound'; if (v !== listening) sill.send('soundtab', listening = v); }; // volumes are only looked up while you can see them
function draw() { if (!S) return; listen(); if (turning && tab === 'sound') return; if (tab === 'notes' && open) unread = 0; document.body.dataset.tab = tab; if (F.length && F.tab !== tab) land();
  const list = TABS.filter(t => t[0] !== 'call' || call);
  quiet(!open, () => {
    clocks(); morph(tabs, `<u style="transform:translateX(${list.findIndex(t => t[0] === tab) * 40}px)"></u>` + list.map(([id, i, l]) => `<button data-k="${id}" data-tab="${id}" class="${id === tab ? 'on' : ''}" aria-label="${l}">${icon(i)}${id === 'notes' && unread ? `<em>${unread}</em>` : ''}</button>`).join(''));
    const v = swap(body, tab + KIND[tab](), PAGE[tab](), 'pg'); v.style.width = SIZE[tab][0] - 36 + 'px'; v.style.marginLeft = 18 - SIZE[tab][0] / 2 + 'px'; v.style.height = SIZE[tab][1] - 68 + 'px';
  });
  if (open) size(...SIZE[tab]); beat(); pulse();
}
const clocks = () => { const c = tab === 'call' && call; swap(now, c ? 'len' : 'clock', c ? len() : clock()); };
function beat() { quiet(!open, () => {
  if (tab === 'timer') return roll($('.pg:not(.gh) .n', body), left());
  const bar = tab === 'music' && song && $('.pg:not(.gh) .bar', body); if (!bar) return; const pos = song.pos + (song.playing ? (Date.now() - song.at) / 1000 : 0); bar.style.visibility = song.dur ? '' : 'hidden'; const i = bar.firstElementChild, x = song.dur ? Math.min(1, pos / song.dur) : 0, n = Date.now(); if (Math.abs(x - (i._x ?? 9)) * song.dur > 1.5) { i._at = n; i.style.transition = ''; } else if (!(n - i._at < 520)) i.style.transition = 'none'; i._x = x; i.style.transform = `scaleX(${x})`; // glides when it jumps, otherwise it moves a pixel at a time
  let t = ''; for (const l of lyr) { if (l[0] <= pos + .25) t = l[1]; else break; } if (!t && lyr.length) t = '\u266a'; swap($('.pg:not(.gh) .ln', body), t, esc(t), 'cut');
}); }
const show = t => { clearTimeout(closeT); clearTimeout(openT); if (open) return; if (t || call) tab = t || 'call'; draw(); mini(); launch(1); open = true; swell = 0; document.body.classList.remove('away'); document.body.classList.add('open'); draw(); };
const hide = () => { clearTimeout(closeT); closeT = setTimeout(() => { if (!open || document.activeElement?.tagName === 'INPUT') return; mini(); launch(0); open = false; listen(); swell = 0; document.body.classList.remove('open', 'over'); mini(); }, 280); };
const flash = (t, ms) => { clearTimeout(peekT); peek = t; mini(); peekT = setTimeout(() => { peek = ''; mini(); }, ms); };
let tucked = false; const tuck = v => { tucked = v; document.body.classList.toggle('away', v && !open && !peek && !note); open || mini(); };
// A small swell first, which also means that a mouse just passing by does not open it. Coming back while it closes turns it round at once
sill.on('enter', () => { if (note && !open) { held = true; swell = 1; return mini(); } if (open || H.x > 60) return show(); swell = 1; mini(); clearTimeout(openT); openT = setTimeout(show, 100, ''); });
sill.on('leave', () => { held = false; clearTimeout(openT); if (swell) { swell = 0; if (!open) mini(); } if (!dragging && open) hide(); }); sill.on('tucked', tuck);
async function tint() { // the glow and the bars take their colour from the cover
  let c = '#fff'; if (song?.art) { const i = await img(song.art); if (i) c = fromPicture(i).accent; } document.documentElement.style.setProperty('--c', c);
}
sill.on('song', s => { const k = s && s.title + '|' + s.artist, art = s?.art !== song?.art; song = s; if (art) { land(); tint(); } if (k && k !== last && s.playing && last && !open && !note && !call && !tucked) flash(`${s.title}, ${s.artist || ''}`.replace(/, $/, ''), 3500); last = k || last || '-'; draw(); mini(); });
sill.on('lyrics', l => { lyr = l; beat(); pulse(); }); sill.on('timer', t => { T = t; draw(); mini(); }); sill.on('shelf', s => { shelf = s; draw(); });
sill.on('done', () => { document.body.classList.remove('away'); flash("Time's up", 6000); setTimeout(() => tuck(tucked), 6100); });
// Call, music and timer buttons react when pressed, not when let go, so a press never gets lost while the island is moving
isle.addEventListener('pointerdown', e => { const d = e.target.closest('button')?.dataset; if (!d || e.button || !open) return; if (d.c) sill.send('call', d.c); else if (d.m) sill.send('media', d.m); else if (d.t) sill.send('timer', d.t); }, true);
// Sliding a volume: the bar follows right away, Windows a few times a second
isle.addEventListener('pointerdown', e => {
  const b = e.target.closest('.vol'); if (!b || e.button) return; const id = b.dataset.vol; let last = null, sent = 0, t; turning = id; sill.send('grab', true); b.setPointerCapture(e.pointerId); const tell = () => { clearTimeout(t); t = 0; sent = Date.now(); sill.send('vol', id, { v: last, mute: false }); };
  const mv = ev => { const r = b.getBoundingClientRect(), v = Math.round(Math.max(0, Math.min(1, (ev.clientX - r.left) / r.width)) * 100); if (v === last) return; last = v; b.style.setProperty('--v', v / 100); $('b', b).textContent = v; b.parentNode.classList.remove('hush'); if (Date.now() - sent > 60) tell(); else t ||= setTimeout(tell, 60); }; mv(e);
  const up = () => { b.removeEventListener('pointermove', mv); b.removeEventListener('pointerup', up); b.removeEventListener('pointercancel', up); tell(); sill.send('grab', false); const a = id === '*' ? mixer?.all : mixer?.apps.find(x => x.id === id); if (a) { a.v = last; a.mute = false; } setTimeout(() => { if (turning === id) { turning = null; draw(); } }, 1400); };
  b.addEventListener('pointermove', mv); b.addEventListener('pointerup', up); b.addEventListener('pointercancel', up);
});
sill.on('mixer', m => { mixer = m; if (open && tab === 'sound') draw(); });
isle.addEventListener('click', e => {
  if (e.detail && open && e.target.closest('[data-c],[data-m],[data-t]')) return;
  const b = e.target.closest('button'), d = b?.dataset || {};
  if (d.tab) { turning = null; tab = d.tab; draw(); } else if (d.mute) { const a = d.mute === '*' ? mixer.all : mixer.apps.find(x => x.id === d.mute); if (a) { a.mute = !a.mute; sill.send('vol', d.mute, { mute: a.mute }); turning = null; draw(); } } else if (d.c) sill.send('call', d.c); else if ('clear' in d) sill.send('clearnotes'); else if (e.target.closest('[data-n]')) sill.send('note', +e.target.closest('[data-n]').dataset.n); else if (d.m) sill.send('media', d.m); else if (d.t) sill.send('timer', d.t); else if (d.x) sill.send('shelfdel', shelf[d.x].path); else if (d.do) set({ todos: S.todos.map(t => t.id === d.do ? { ...t, done: !t.done } : t) });
});
isle.addEventListener('dblclick', e => { const f = e.target.closest('.fi'); if (f && !e.target.closest('button')) sill.send('shelfopen', shelf[f.dataset.f].path); });
isle.addEventListener('contextmenu', e => { e.preventDefault(); sill.send('settings', 'island'); });
let wheelAt = 0; isle.addEventListener('wheel', e => { if (e.target.closest('.tod ul,.she,.nol ul,.snd ul')) return; const n = Date.now(); if (n - wheelAt < 45) return; wheelAt = n; sill.send('media', e.deltaY < 0 ? 'up' : 'down'); }, { passive: true });
isle.addEventListener('pointerdown', e => { if (e.target.tagName === 'INPUT') { sill.send('type', true); setTimeout(() => $('.tod input')?.focus(), 60); } });
isle.addEventListener('submit', e => { e.preventDefault(); const i = $('.tod input'), v = i.value.trim(); if (v) { i.value = ''; set({ todos: [...S.todos, { id: Date.now().toString(36), text: v, done: false }] }); } });
// Pressing the closed island or a message squeezes it a little
isle.addEventListener('pointerdown', e => { if (open || e.button || e.target.closest('button')) return; swell = -1; mini(); });
addEventListener('pointerup', () => { if (swell < 0) { swell = held ? 1 : 0; if (S && !open) mini(); } });
addEventListener('keydown', e => { if (e.key === 'Escape') { document.activeElement.blur(); sill.send('type', false); hide(); } });
addEventListener('blur', () => { if (document.activeElement?.tagName === 'INPUT') { document.activeElement.blur(); hide(); } });
isle.addEventListener('dragstart', e => { const f = e.target.closest('.fi'); if (!f) return; e.preventDefault(); sill.send('shelfdrag', shelf[f.dataset.f].path); });
// Files from outside, dragged over the island
sill.on('drag', ({ type, paths }) => {
  if (type === 'enter') { if (!paths?.length) return; dragging = true; show('shelf'); tab = 'shelf'; draw(); document.body.classList.add('over'); return; }
  dragging = false; document.body.classList.remove('over'); if (type === 'leave') hide(); else if (paths?.length) sill.shelve(paths);
});
const apply = s => { S = s; document.body.classList.toggle('pill', s.island.style === 'pill'); draw(); mini(); };
sill.on('state', apply); addEventListener('resize', () => S && (open ? draw() : mini()));
// Wakes up only when something in sight is about to look different: a new minute, a second of a call or the timer, the song moving on
let pulseT = 0; const dance = film(12);
function pulse() {
  clearTimeout(pulseT); const away = document.body.classList.contains('away'); if (!S || (away && !open)) return dance(null); const n = Date.now(), plain = !open && !note && !peek; let d = toMinute(n);
  if (call && (open ? tab === 'call' : plain)) d = Math.min(d, 1000 - (n - call.since) % 1000 + 15);
  if (T.on && T.end > n && (open ? tab === 'timer' : plain && !call)) d = Math.min(d, (T.end - n) % 1000 + 15);
  if (open && tab === 'music' && song?.playing) d = Math.min(d, toBeat(song, lyr, 300));
  pulseT = setTimeout(() => { if (!open) return mini(); clocks(); beat(); pulse(); }, d); dance(!open && !note && !calm.matches && $('.v:not(.gh) .eq', mr));
}
sill.init().then(d => { song = d.song; lyr = d.lyrics; T = d.timer; shelf = d.shelf; recent = d.recent; call = d.call; mixer = d.mixer; glow(); last = song ? song.title + '|' + song.artist : '-'; tint(); apply(d.state); tuck(d.tucked); window.up = 1; sill.send('up'); });
