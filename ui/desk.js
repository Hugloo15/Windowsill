const root = $('#desk'); let weather = null, song = null, lyr = [], cards = {}, menu = null, T = { left: 0, end: 0, on: false };
const set = p => sill.send('set', p), em = () => 16 * (S.size || 1), GAP = () => em() * .8, EDGE = 28;
let asleep = false, late = null, recent = [], minute = -1, stats = null, mixer = null, agenda = [], clips = [], turning = null;
const SMALL = new Set(['moon', 'countdown', 'water', 'timer']), LEFT = ['clock', 'music', 'habits', 'todo', 'agenda', 'sticky'], RIGHT = ['photos', 'weather', 'messages', 'moon', 'countdown', 'water', 'timer', 'stats', 'mixer', 'clip'], TITLES = { clock: 'Clock', music: 'Music', habits: 'Habits', todo: 'To-do', messages: 'Messages', photos: 'Photos', weather: 'Weather', moon: 'Moon', countdown: 'Countdown', water: 'Water', timer: 'Focus timer', stats: 'PC stats', mixer: 'Sound mixer', agenda: 'Agenda', clip: 'Clipboard', sticky: 'Quick notes' };
const HEART = '<svg viewBox="0 0 24 24"><path d="M12 21C5 15.4 2 12 2 8.200A5.200 5.200 0 0 1 12 6a5.200 5.200 0 0 1 10 2.200C22 12 19 15.400 12 21z"/></svg>', HC = ['#ff7f96', '#ffb45e', '#a99bff', '#62d3b4', '#6fb8ff', '#f58ad6'];
const upd = (e, h) => { if (e && e._h !== h) { e._h = h; e.innerHTML = h; } };
const FIELD = e => /^(INPUT|TEXTAREA)$/.test(e?.tagName || ''), typing = c => c.contains(document.activeElement) && FIELD(document.activeElement);
const sticky = c => { const l = S.stickies.length ? S.stickies : [{ id: 'first', text: '' }]; let i = l.findIndex(n => n.id === c._id); if (i < 0) i = 0; c._id = l[i].id; return [l, i]; };
let stickT; const saveSticky = c => { clearTimeout(stickT); stickT = 0; const t = $('textarea', c); if (!t || !S) return; const [l, i] = sticky(c); if (l[i].text !== t.value) { S.stickies = l.map((n, k) => k === i ? { ...n, text: t.value } : n); set({ stickies: S.stickies }); } };
const grow = t => { const h = Math.max(4.2 * em(), Math.min(15 * em(), (t.style.height = 'auto', t.scrollHeight))) + 'px'; t.style.height = h; };

const DRAW = {
  clock(c) { const d = new Date(); upd(c, `<div class="big">${digits(two(d.getHours()) + ':' + two(d.getMinutes()))}</div><div class="date">${d.toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long' }).replace(',', '')}</div>`); },
  music(c) {
    if (!song) return upd(c, `<div class="top"><div class="art">${icon('music')}</div><div class="meta"><div class="b">Nothing playing</div><div class="s dim">Start a song and it shows up here</div></div></div>`);
    if (!c.querySelector('.ctl')) { c._h = ''; upd(c, `<div class="top"><div class="art"></div><div class="meta"><div class="b cut ti"></div><div class="s dim cut ar"></div></div></div><div class="line"></div><div class="bar"><i></i></div><div class="ctl"><button class="ib" data-m="prev" aria-label="Previous">${icon('skip-back', 1)}</button><button class="ib pp" data-m="play" aria-label="Play or pause"></button><button class="ib" data-m="next" aria-label="Next">${icon('skip-forward', 1)}</button></div>`); }
    upd($('.art', c), song.art ? `<img class="art" src="${song.art}" alt="">` : icon('music')); $('.ti', c).textContent = song.title; $('.ar', c).textContent = song.artist || ''; upd($('.pp', c), icon(song.playing ? 'pause' : 'play', 1)); beat();
  },
  messages(c) { // the newest per person, so a chatty friend takes one line
    const by = new Map(); for (const n of recent) if (n.chat) { const k = n.chat + '|' + n.title; by.has(k) ? by.get(k).count++ : by.set(k, { ...n, count: 1 }); } const l = [...by.values()].slice(0, 4), ago = t => { const m = Math.round((Date.now() - t) / 6e4); return m < 1 ? 'now' : m < 60 ? m + 'm' : Math.round(m / 60) + 'h'; };
    upd(c, `<div class="head"><span class="b">Messages</span>${l.length ? `<button class="s dim" data-clr>Clear</button>` : ''}</div>${l.length ? l.map(n => `<button class="msg" data-n="${n.n}"><span class="pf">${n.face || n.icon ? `<img class="${n.face ? '' : 'sq'}" src="${n.face || n.icon}" alt="">` : `<b>${esc(n.app[0])}</b>`}</span><span class="tx"><span class="b cut">${esc(n.title)}</span><span class="s dim cut">${esc(n.body || n.app)}</span></span><span class="rt s dim">${ago(n.time)}${n.count > 1 ? `<em>${n.count}</em>` : ''}</span></button>`).join('') : `<div class="s dim">${S.notes.on ? 'New messages from WhatsApp, Discord and other apps land here' : 'Turn on notifications in the settings to see messages here'}</div>`}`);
  },
  habits(c) {
    if (typing(c)) return; const now = new Date(), mon = new Date(now); mon.setDate(now.getDate() - (now.getDay() + 6) % 7); const ds = [...Array(7)].map((_, i) => { const d = new Date(mon); d.setDate(mon.getDate() + i); return dayKey(d); }), t = dayKey();
    upd(c, `<div class="head"><span class="b">This week</span><button class="ib" data-add aria-label="Add a habit">${icon('plus')}</button></div><div class="grid"><span></span>${'MTWTFSS'.split('').map((l, i) => `<span class="d ${ds[i] === t ? 'now' : ''}">${l}</span>`).join('')}${S.habits.map((h, k) => `<input value="${esc(h.name)}" data-h="${h.id}" maxlength="24" placeholder="Name it" aria-label="Habit name">${ds.map(d => `<button class="h ${h.days.includes(d) ? 'on' : ''}" style="--c:${HC[k % HC.length]}" data-k="${h.id}|${d}" aria-label="${esc(h.name)} ${d}" aria-pressed="${h.days.includes(d)}">${HEART}</button>`).join('')}`).join('')}</div>`);
  },
  todo(c) {
    if (typing(c) && c._h) { const v = $('form input', c).value; c._h = ''; const h = this.todoHtml(); upd(c, h); const i = $('form input', c); i.value = v; i.focus(); return; }
    upd(c, this.todoHtml());
  },
  todoHtml() { return `<div class="head"><span class="b">To-do</span><span class="s dim">${S.todos.filter(t => !t.done).length || (S.todos.length ? 'all done' : '')}</span></div><ul>${S.todos.map(t => `<li class="${t.done ? 'done' : ''}"><button class="box" data-t="${t.id}" aria-label="Done">${icon('check')}</button><span class="t">${esc(t.text)}</span><button class="x" data-del="${t.id}" aria-label="Remove">${icon('x')}</button></li>`).join('')}</ul><form>${icon('plus')}<input placeholder="Add something" maxlength="120" aria-label="Add a to-do"></form>`; },
  weather(c) {
    const w = weather; if (!w) return upd(c, `<div class="s dim">Checking the weather…</div>`); if (w.error) return upd(c, `<div class="b">Weather</div><div class="s dim">${esc(w.error)}</div>`);
    const [n, i] = sky(w.code, w.day);
    upd(c, `<div class="now"><div><div class="deg">${degrees(Math.round(w.temp))}</div><div class="s b">${n}</div><div class="s dim">${esc(w.city)}, ${Math.round(w.lo)}° to ${Math.round(w.hi)}°</div></div>${icon(i)}</div><div class="hrs">${w.hours.map(h => `<div><div class="dim">${h.t}</div>${icon(sky(h.code, h.day)[1])}<div>${Math.round(h.temp)}°</div></div>`).join('')}</div>`);
  },
  moon(c) {
    const P = 29.530588853, a = (((Date.now() - Date.UTC(2000, 0, 6, 18, 14)) / 864e5) % P + P) % P, p = a / P, names = ['New moon', 'Waxing crescent', 'First quarter', 'Waxing gibbous', 'Full moon', 'Waning gibbous', 'Last quarter', 'Waning crescent'];
    const near = (x) => Math.min(Math.abs(p - x), 1 - Math.abs(p - x)) * P < 1, n = near(0) ? 0 : near(.25) ? 2 : near(.5) ? 4 : near(.75) ? 6 : p < .25 ? 1 : p < .5 ? 3 : p < .75 ? 5 : 7, full = Math.round(((.5 - p + 1) % 1) * P);
    const k = Math.cos(2 * Math.PI * p), rx = Math.abs(k) * 46, wax = p < .5, sw = wax ? (k > 0 ? 0 : 1) : (k > 0 ? 1 : 0), lit = `M50 4A46 46 0 0 ${wax ? 1 : 0} 50 96A${rx} 46 0 0 ${sw} 50 4Z`;
    upd(c, `<svg class="m" viewBox="0 0 100 100" aria-hidden="true"><defs><radialGradient id="mg" cx=".4" cy=".35"><stop offset="0" stop-color="#fffdf4"/><stop offset="1" stop-color="#d5d2cf"/></radialGradient><clipPath id="mc"><path d="${lit}"/></clipPath></defs><circle cx="50" cy="50" r="46" fill="rgba(0,0,0,.28)"/><g clip-path="url(#mc)"><circle cx="50" cy="50" r="46" fill="url(#mg)"/><g fill="#a9a5ab" opacity=".45"><circle cx="36" cy="34" r="11"/><circle cx="58" cy="28" r="7"/><circle cx="66" cy="50" r="13"/><circle cx="40" cy="62" r="8"/><circle cx="56" cy="76" r="6"/><circle cx="24" cy="52" r="5"/></g></g></svg><div class="n">${names[n]}</div><div class="s dim">${n === 4 ? 'tonight' : `full in ${full} day${full === 1 ? '' : 's'}`}</div>`);
  },
  countdown(c) {
    if (c.dataset.edit) return; const { name, date } = S.countdown;
    if (!date) return upd(c, `<button data-edit style="display:grid;place-items:center;gap:.4em"><span style="font-size:1.7em;opacity:.8">${icon('plus')}</span><span class="n">Count down to something</span></button>`);
    const n = Math.round((new Date(date + 'T00:00') - new Date(dayKey() + 'T00:00')) / 864e5);
    upd(c, `<button data-edit style="width:100%"><div class="big">${n === 0 ? '<span class="num bold" style="font-size:.6em;line-height:1.5">Today</span>' : digits(String(Math.abs(n)))}</div>${n ? `<div class="s dim">day${Math.abs(n) === 1 ? '' : 's'} ${n < 0 ? 'since' : 'until'}</div>` : ''}<div class="n">${esc(name || 'the day')}</div></button>`);
  },
  water(c) {
    const w = S.water.day === dayKey() ? S.water : { n: 0, goal: S.water.goal }, y = 100 - Math.min(1, w.n / w.goal) * 88;
    if (!c.querySelector('.lvl')) { c._h = ''; upd(c, `<button class="ib less" data-less aria-label="One less">${icon('minus')}</button><svg class="g" viewBox="0 0 80 100" aria-hidden="true"><defs><clipPath id="wc"><path d="M8 4H72L65 90Q64 97 57 97H23Q16 97 15 90Z"/></clipPath><linearGradient id="wg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#8fdcff"/><stop offset="1" stop-color="#4a9fe8"/></linearGradient></defs><g clip-path="url(#wc)"><rect width="80" height="100" fill="rgba(var(--lift),.13)"/><g class="lvl"><path class="wave" d="M-10 4Q0 -2 10 4T30 4T50 4T70 4T90 4T110 4V120H-10Z" fill="url(#wg)"/></g></g><path d="M8 4H72L65 90Q64 97 57 97H23Q16 97 15 90Z" fill="none" stroke="currentColor" stroke-opacity=".5" stroke-width="3"/></svg><div class="n"></div>`); }
    $('.lvl', c).style.transform = `translateY(${y}px)`; $('.n', c).textContent = w.n >= w.goal ? `${w.n} glasses, done` : `${w.n} of ${w.goal} glasses`;
  },
  timer(c) { const l = Math.max(0, T.on ? Math.round((T.end - Date.now()) / 1000) : T.left || S.timer * 60); c.classList.toggle('go', T.on); upd(c, `<div class="big">${digits(two(l / 60 | 0) + ':' + two(l % 60))}</div><div class="row"><button class="ib play" data-go aria-label="${T.on ? 'Pause' : 'Start'}">${icon(T.on ? 'pause' : 'play', 1)}</button><button class="ib" data-reset aria-label="Reset">${icon('rotate-ccw')}</button></div>`); },
  stats(c) {
    const g = stats?.gpu, ring = (n, v, s) => { const p = Math.max(0, Math.min(100, v)); return `<div class="ring ${p >= 90 ? 'hot' : ''}"><svg class="g" viewBox="0 0 64 64" aria-hidden="true"><circle cx="32" cy="32" r="27"/><circle class="on" cx="32" cy="32" r="27" pathLength="100" stroke-dasharray="${p} 100"/></svg><span class="v">${Math.round(p)}<i>%</i></span><span class="b">${n}</span><span class="s dim">${s}</span></div>`; };
    if (!stats) return upd(c, `<div class="s dim">Measuring your PC…</div>`); const gb = v => v >= 10 ? Math.round(v) : v.toFixed(1);
    upd(c, `<div class="rings">${ring('Processor', stats.cpu, 'load')}${g ? ring('Graphics', g.load, g.temp ? g.temp + '°C' : 'load') : ''}${ring('Memory', stats.used / stats.all * 100, `${gb(stats.used)} of ${stats.all} GB`)}</div>${g?.all ? `<div class="vr s"><span class="dim">Graphics memory</span><span>${gb(g.used)} of ${g.all} GB</span></div>` : ''}`);
  },
  mixer(c) {
    if (turning) return; const row = (id, name, v, mute, pic) => `<div class="mx ${mute ? 'off' : ''}"><button class="ib" data-mute="${esc(id)}" aria-pressed="${mute}" aria-label="${mute ? 'Unmute' : 'Mute'} ${esc(name)}">${pic}${mute ? `<em>${icon('volume-x')}</em>` : ''}</button><div class="vol" data-vol="${esc(id)}" role="slider" aria-label="${esc(name)}" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${v}" style="--v:${v / 100}"><span class="cut">${esc(name)}</span><b>${v}</b></div></div>`;
    if (!mixer?.all) return upd(c, `<div class="head"><span class="b">Sound</span></div><div class="s dim">${mixer ? 'No speakers or headphones found' : 'Looking for your sound…'}</div>`);
    upd(c, `<div class="head"><span class="b">Sound</span></div>${row('*', 'Everything', mixer.all.v, mixer.all.mute, icon('volume-2'))}${mixer.apps.slice(0, 7).map(a => row(a.id, a.name, a.v, a.mute, a.icon ? `<img src="${a.icon}" alt="">` : icon('music'))).join('')}${mixer.apps.length ? '' : '<div class="s dim">Apps show up here once they make sound</div>'}`);
  },
  agenda(c) {
    if (c.dataset.edit) return; const now = Date.now(), day = t => { const n = Math.round((new Date(t).setHours(0, 0, 0, 0) - new Date().setHours(0, 0, 0, 0)) / 864e5); return n <= 0 ? 'Today' : n === 1 ? 'Tomorrow' : new Date(t).toLocaleDateString('en-GB', { weekday: n < 7 ? 'long' : 'short', ...(n < 7 ? {} : { day: 'numeric', month: 'short' }) }).replace(',', ''); }, hm = t => { const d = new Date(t); return two(d.getHours()) + ':' + two(d.getMinutes()); };
    let last = ''; const l = agenda.filter(e => e.day || Math.max(e.end, e.at + 3e5) > now).slice(0, 6);
    upd(c, `<div class="head"><span class="b">Agenda</span><button class="ib" data-newev aria-label="Add an appointment">${icon('plus')}</button></div>${l.length ? l.map(e => { const d = day(e.at), h = d === last ? '' : `<div class="dy s ${d === 'Today' ? 'now' : ''}">${d}</div>`, m = Math.ceil((e.at - now) / 6e4); last = d; return `${h}<div class="ev ${!e.day && e.at <= now ? 'live' : ''}"><span class="tm s">${e.day ? 'All day' : hm(e.at)}</span><span class="b cut">${esc(e.title)}</span>${e.id ? `<button class="x" data-delev="${esc(e.id)}" aria-label="Remove">${icon('x')}</button>` : ''}${!e.day && m > 0 && m <= 90 ? `<span class="s in">in ${m} min</span>` : ''}</div>`; }).join('') : `<div class="s dim">${S.cals.some(c => c.wait) ? 'Reading your calendar…' : 'Nothing coming up. Add something with the plus, or connect your calendar in the widget settings.'}</div>`}`);
  },
  clip(c) {
    const l = clips.slice(0, 20); upd(c, `<div class="head"><span class="b">Clipboard</span>${c._said ? '<span class="s ok">Copied, paste with Ctrl+V</span>' : l.length ? '<button class="s dim" data-clip="clear">Clear</button>' : ''}</div>${l.length ? `<ul>${l.map(x => `<li><button class="cp" data-use="${x.id}">${x.img ? `<img src="${x.img}" alt="Picture"><span class="s dim">${x.size}</span>` : x.dots ? `${icon('lock')}<span class="dim">••••••••••</span>` : `<span class="tx">${esc(x.text)}</span>`}</button><button class="x" data-drop="${x.id}" aria-label="Remove">${icon('x')}</button></li>`).join('')}</ul>` : '<div class="s dim">What you copy shows up here, until you quit Windowsill. Passwords from a password manager are skipped.</div>'}`);
  },
  sticky(c) {
    const [l, i] = sticky(c), dots = `${l.length > 1 ? l.map((n, k) => `<button class="dt ${k === i ? 'on' : ''}" data-note="${esc(n.id)}" aria-label="Note ${k + 1}"></button>`).join('') : ''}`;
    if (!$('textarea', c)) { c._h = ''; upd(c, `<div class="head"><span class="b">Notes</span><span class="dts"></span><button class="ib" data-newnote aria-label="New note">${icon('plus')}</button></div><textarea placeholder="Write something down" maxlength="6000" spellcheck="false" aria-label="Note"></textarea>`); }
    upd($('.dts', c), dots); const t = $('textarea', c); if (t._id !== l[i].id || (!typing(c) && !stickT && t.value !== l[i].text)) { t._id = l[i].id; t.value = l[i].text; } if (t._w !== c.offsetWidth + em() + (S.font || '') || t._v !== t.value) { t._w = c.offsetWidth + em() + (S.font || ''); t._v = t.value; grow(t); }
  },
  photos(c) {
    const l = S.photoUrls.length ? S.photoUrls : S.looks.filter(x => x.id !== S.look).map(x => x.url), i = c._i || 0;
    upd(c, [0, 1].slice(0, Math.max(1, Math.min(2, l.length))).map(k => `<div class="pol" data-pol="${k}"><img src="${l[(i + k) % l.length]}" alt="" draggable="false"></div>`).join(''));
  },
};
const sky = (c, d) => c === 0 ? [d ? 'Sunny' : 'Clear', d ? 'sun' : 'moon'] : c <= 2 ? [c === 1 ? 'Mostly clear' : 'Partly cloudy', d ? 'cloud-sun' : 'cloud-moon'] : c === 3 ? ['Cloudy', 'cloud'] : c <= 48 ? ['Fog', 'cloud-fog'] : c <= 57 ? ['Drizzle', 'cloud-drizzle'] : c <= 67 || (c >= 80 && c <= 82) ? [c >= 80 ? 'Showers' : 'Rain', 'cloud-rain'] : c <= 86 ? ['Snow', 'cloud-snow'] : ['Thunderstorm', 'cloud-lightning'];

// ---------- where things go ----------
// Saved positions are homes. When a card grows, solve() moves the ones below out of the way, and they go home again once there is room.
let at = {}, held = null, busy = false, ready = false, frame = '';
const watch = new ResizeObserver(() => S && !asleep && lay()), LOW = () => innerHeight - (S.dock.on ? S.dock.size * 1.35 + 26 : EDGE);
const over = (a, b) => !!a.p?.over?.includes(b.t) && a.p.n > (b.p?.n || 0), near = (a, b) => !!a.p?.near?.includes(b.t) && a.p.n > (b.p?.n || 0);
const cross = (a, b, k) => a.x < b.x + b.w - 2 && b.x < a.x + a.w - 2 && a.y < b.y + b.h + k && b.y < a.y + a.h + k;
const hit = (a, b, g) => cross(a, b, near(a, b) || near(b, a) ? -1 : g - 1);
function place() {
  root.style.fontSize = em() + 'px'; const on = [...LEFT, ...RIGHT].filter(t => S.widgets[t]); busy = true;
  try {
    for (const t in cards) if (!on.includes(t)) { watch.unobserve(cards[t]); cards[t].remove(); delete cards[t]; delete at[t]; }
    for (const t of on) { let c = cards[t]; if (!c) { c = cards[t] = el(`<section class="w glass ${t === 'countdown' ? 'count' : t} ${SMALL.has(t) ? 'sm' : ''} ${t === 'photos' ? 'bare' : ''}" aria-label="${TITLES[t]}"></section>`); c.dataset.t = t; root.append(c); watch.observe(c, { box: 'border-box' }); } DRAW[t](c); }
  } finally { busy = false; }
  lay(); pulse();
}
const boxes = (pos = S.pos) => [...LEFT, ...RIGHT].filter(t => cards[t]).map(t => ({ t, p: pos[t], w: cards[t].offsetWidth, h: cards[t].offsetHeight }));
function lay() {
  if (busy || held) return; const f = [innerWidth, innerHeight, screen.width, screen.height, em()].join(), still = !ready || f !== frame; frame = f;
  for (const i of solve(boxes(), innerWidth, innerHeight, GAP(), LOW())) {
    const c = cards[i.t], o = at[i.t]; at[i.t] = [i.x, i.y, i.w, i.h]; if (o && !still && o[0] === i.x && o[1] === i.y) continue;
    c.classList.toggle('glide', !!o && !still); c.style.left = i.x + 'px'; c.style.top = i.y + 'px'; if (i.t !== 'photos') align(c, i.x, i.y);
  }
  hot();
}
// The nearest free spot to a card's home; tighter margins only when nothing else is left
function spot(i, taken, W, H, g, low) {
  for (const [k, m, end] of [[g, EDGE, low], [g, 4, H - 4], [0, 4, H - 4]]) {
    const xs = [i.X, m, W - m - i.w], ys = [i.Y, m, end - i.h]; let best = null, bd = 1e9; for (const o of taken) { xs.push(o.x, o.x + o.w - i.w, Math.ceil(o.x + o.w + k), Math.floor(o.x - k - i.w)); ys.push(o.y, Math.ceil(o.y + o.h + k), Math.floor(o.y - k - i.h)); }
    for (const y of new Set(ys)) if (y >= m && y + i.h <= end) for (const x of new Set(xs)) { if (x < m || x + i.w > W - m) continue; const d = Math.hypot(x - i.X, y - i.Y); if (d < bd && !taken.some(o => x < o.x + o.w + k && o.x < x + i.w + k && y < o.y + o.h + k && o.y < y + i.h + k)) { bd = d; best = [x, y]; } }
    if (best) return best;
  }
  return null;
}
function solve(all, W, H, g, low) {
  const done = [], fit = (v, max) => Math.max(4, Math.min(max, v)), top = d => Math.min(EDGE, d.Y), hits = i => done.filter(d => d !== i && hit(i, d, g)); let full = false;
  const go = (i, avoid) => { const s = spot(i, [...done, ...avoid.map(o => ({ ...o, x: o.X, y: o.Y }))], W, H, g, low) || spot(i, done, W, H, g, low); if (s) [i.x, i.y] = s; else { full = true; i.x = i.X; i.y = i.Y; } };
  // Push a card up to its lowest allowed place, and what is above it too, if there is room
  const lift = i => {
    const was = new Map([...done, i].map(d => [d, d.y])), q = [i]; i.y = i.max - i.h; let ok = i.y >= top(i);
    for (let n = 0; ok && n < q.length; n++) for (const d of hits(q[n])) { d.y = Math.floor(q[n].y - g - d.h); if (over(d, q[n]) || d.y < top(d) || q.length > 60) { ok = false; break; } q.push(d); }
    if (ok && !q.some(d => (d !== i && hit(d, i, g)) || hits(d).length)) return true; for (const [d, y] of was) d.y = y; return false;
  };
  const kept = all.filter(i => i.p), wait = kept.map((i, n) => {
    const p = i.p; i.X = fit(p.r ? W - p.x - i.w : p.x, W - i.w - 4); i.Y = fit(p.b ? H - p.y - i.h : p.y, H - i.h - 4); i.max = Math.min(H - 4, Math.max(low, 4 + i.h, p.b ? i.Y + i.h : 0)); return [i, +!!p.b, p.b ? H - p.y : p.y, n];
  }).sort((a, b) => a[1] - b[1] || a[2] - b[2] || a[3] - b[3]).map(a => a[0]);
  while (wait.length) {
    const i = wait.splice(Math.max(0, wait.findIndex(a => !wait.some(b => b !== a && over(b, a)))), 1)[0]; i.x = i.X; i.y = i.Y; let up = null, h = hits(i);
    if (h.some(d => over(d, i))) { while (h.length) { i.y = Math.floor(Math.min(...h.map(d => d.y)) - g - i.h); h = hits(i); } if (i.y >= top(i)) up = i.y; i.y = i.Y; h = hits(i); }
    while (h.length) { i.y = Math.ceil(Math.max(...h.map(d => d.y + d.h)) + g); h = hits(i); }
    if (up !== null && (i.Y - up < i.y - i.Y || i.y + i.h > i.max)) i.y = up; else if (i.y + i.h > i.max && !lift(i)) go(i, wait);
    done.push(i);
  }
  for (const i of all) {
    if (i.p) continue; const col = em() * 17, r = RIGHT.includes(i.t), ys = [EDGE, ...done.map(d => Math.ceil(d.y + d.h + g))].filter(y => y >= EDGE && y + i.h <= low).sort((a, b) => a - b); i.x = null; i.X = r ? W - EDGE - i.w : EDGE; i.Y = EDGE;
    find: for (let n = 0; n < 8; n++) { const x0 = Math.round(r ? W - EDGE - col - n * (col + g) : EDGE + n * (col + g)); for (const y of ys) for (const x of SMALL.has(i.t) ? [x0, x0 + col - i.w] : [x0]) if (x >= 0 && x + i.w <= W && !done.some(d => x < d.x + d.w + g - 1 && d.x < x + i.w + g - 1 && y < d.y + d.h + g - 1 && d.y < y + i.h + g - 1)) { i.x = x; i.y = y; break find; } }
    if (i.x === null) go(i, []); done.push(i);
  }
  // Too crowded for that: pack everything again, the last one moved first and then the big ones
  if (full) {
    const was = done.map(d => [d, d.x, d.y]), newest = kept.reduce((a, i) => (i.p.n || 0) > (a?.p.n || 0) ? i : a, null);
    for (const last of newest ? [newest, null] : [null]) for (const corner of [false, true]) for (const size of [i => i.w * i.h, i => i.h, i => i.w]) {
      const l = [...all].sort((a, b) => (b === last) - (a === last) || size(b) - size(a)); full = false; done.length = 0;
      for (const i of l) { if (i === last) { i.x = i.X; i.y = i.Y; } else if (corner) { const { X, Y } = i; i.X = i.Y = 0; go(i, []); i.X = X; i.Y = Y; } else go(i, []); if (full) break; done.push(i); }
      if (!full) return all;
    }
    for (const [d, x, y] of was) { d.x = x; d.y = y; }
  }
  return all;
}
function hot() { const rs = Object.values(at); if (menu) rs.push([menu.offsetLeft - 8, menu.offsetTop - 8, menu.offsetWidth + 16, menu.offsetHeight + 16]); const k = rs.join('|'); if (k === hot.last) return; hot.last = k; sill.send('hot', rs); }
// After a drag only the dropped card gets a new home. Cards that never had one keep the place they were given, measured with the music card at its smallest.
function drop(t, x, y) {
  const W = innerWidth, H = innerHeight, g = GAP(), low = LOW(), pos = {}, home = i => { const r = i.x + i.w / 2 > W / 2, b = i.y + i.h / 2 > H / 2 || i.y + i.h > low; return { r, b, x: r ? W - i.x - i.w : i.x, y: b ? H - i.y - i.h : i.y }; };
  const rest = solve(boxes().map(i => i.t === 'music' ? { ...i, h: Math.min(i.h, Math.round(em() * 6 + 2)) } : i), W, H, g, low);
  for (const i of rest) if (!i.p && i.t !== t && at[i.t]) { const a = at[i.t]; pos[i.t] = home({ x: a[0], y: a[0] === i.x ? Math.min(i.y, a[1]) : a[1], w: a[2], h: a[3] }); }
  const c = cards[t], me = { t, x, y, w: c.offsetWidth, h: c.offsetHeight }, others = Object.keys(cards).filter(o => o !== t), box = o => ({ t: o, x: at[o][0], y: at[o][1], w: at[o][2], h: at[o][3] }), on = new Set(others.filter(o => cross(me, box(o), -1)));
  const mine = pos[t] = { ...home(me), n: Math.max(Date.now(), ...Object.values(S.pos).map(p => (p.n || 0) + 1)), over: [...on], near: others.filter(o => !on.has(o) && cross(me, box(o), g - 1)) };
  for (let k = 0; k < 12; k++) {
    const l = solve(boxes({ ...S.pos, ...pos }), W, H, g, low), m = l.find(i => i.t === t); if (Math.abs(m.x - x) < 1 && Math.abs(m.y - y) < 1) break;
    const blame = l.filter(i => i.t !== t && !on.has(i.t) && cross(me, i, g - 1)); for (const o of blame.length ? blame.map(i => i.t) : others) on.add(o); mine.over = [...on]; mine.near = mine.near.filter(o => !on.has(o));
  }
  at[t] = [x, y, me.w, me.h]; S = { ...S, pos: { ...S.pos, ...pos } }; lay(); set({ pos });
}

root.addEventListener('pointerdown', e => {
  shut(); const c = e.target.closest('.w'); if (!c || e.button) return;
  const field = e.target.closest('input,textarea'); if (field) { if (document.activeElement !== field || !document.hasFocus()) { sill.send('type', true); setTimeout(() => field.focus(), 60); } return; }
  if (FIELD(document.activeElement)) document.activeElement.blur();
  const vol = e.target.closest('.vol'); if (vol) return turn(vol, e);
  const t = held = c.dataset.t; if (c.classList.contains('glide')) { const x = c.offsetLeft, y = c.offsetTop; c.classList.remove('glide'); c.style.left = x + 'px'; c.style.top = y + 'px'; if (t !== 'photos') align(c, x, y); at[t] = [x, y, c.offsetWidth, c.offsetHeight]; }
  const x0 = e.clientX - c.offsetLeft, y0 = e.clientY - c.offsetTop, sx = e.clientX, sy = e.clientY; let moved = false; sill.send('grab', true);
  const others = Object.keys(at).filter(o => o !== t).map(o => at[o]), g = GAP(), xs = [EDGE, innerWidth - EDGE - c.offsetWidth], ys = [EDGE, innerHeight - EDGE - c.offsetHeight];
  for (const [x, y, w, h] of others) { xs.push(x, x + w - c.offsetWidth, Math.ceil(x + w + g), Math.floor(x - g - c.offsetWidth)); ys.push(y, y + h - c.offsetHeight, Math.ceil(y + h + g), Math.floor(y - g - c.offsetHeight)); }
  const snap = (v, l) => { const n = l.reduce((a, b) => Math.abs(b - v) < Math.abs(a - v) ? b : a); return Math.abs(n - v) < 9 ? n : v; };
  let X = 0, Y = 0; const mv = ev => {
    if (!moved && Math.hypot(ev.clientX - sx, ev.clientY - sy) < 5) return; if (!moved) { moved = true; root.setPointerCapture(e.pointerId); c.classList.add('moving'); }
    const x = Math.max(4, Math.min(innerWidth - c.offsetWidth - 4, snap(ev.clientX - x0, xs))), y = Math.max(4, Math.min(innerHeight - c.offsetHeight - 4, snap(ev.clientY - y0, ys))); X = Math.round(x); Y = Math.round(y); c.style.left = X + 'px'; c.style.top = Y + 'px'; if (t !== 'photos') align(c, X, Y);
  };
  const up = () => { removeEventListener('pointermove', mv); removeEventListener('pointerup', up); removeEventListener('pointercancel', up); c.classList.remove('moving'); held = null; if (moved) { root.dataset.moved = 1; setTimeout(() => delete root.dataset.moved, 30); } if (moved && cards[t] === c) drop(t, X, Y); else lay(); sill.send('grab', false); };
  addEventListener('pointermove', mv); addEventListener('pointerup', up); addEventListener('pointercancel', up);
});
// Sliding a volume: the bar follows right away, Windows a few times a second
function turn(b, e) {
  const id = b.dataset.vol; let last = null, sent = 0, t; turning = id; sill.send('grab', true); b.setPointerCapture(e.pointerId); const tell = () => { clearTimeout(t); t = 0; sent = Date.now(); sill.send('vol', id, { v: last, mute: false }); };
  const mv = ev => { const r = b.getBoundingClientRect(), v = Math.round(Math.max(0, Math.min(1, (ev.clientX - r.left) / r.width)) * 100); if (v === last) return; last = v; b.style.setProperty('--v', v / 100); $('b', b).textContent = v; b.parentNode.classList.remove('off'); if (Date.now() - sent > 60) tell(); else t ||= setTimeout(tell, 60); }; mv(e);
  const up = () => { b.removeEventListener('pointermove', mv); b.removeEventListener('pointerup', up); b.removeEventListener('pointercancel', up); tell(); sill.send('grab', false); const a = id === '*' ? mixer?.all : mixer?.apps.find(x => x.id === id); if (a) { a.v = last; a.mute = false; } setTimeout(() => { if (turning === id) { turning = null; cards.mixer && DRAW.mixer(cards.mixer); } }, 1400); };
  b.addEventListener('pointermove', mv); b.addEventListener('pointerup', up); b.addEventListener('pointercancel', up);
}
root.addEventListener('input', e => { if (e.target.tagName !== 'TEXTAREA') return; const c = e.target.closest('.w'); e.target._v = e.target.value; grow(e.target); clearTimeout(stickT); stickT = setTimeout(saveSticky, 500, c); });
root.addEventListener('focusout', e => { if (e.target.tagName === 'TEXTAREA') saveSticky(e.target.closest('.w')); });
root.addEventListener('click', e => {
  if (root.dataset.moved) return; const b = e.target.closest('button,.pol'), c = e.target.closest('.w'); if (!c) return; const d = b?.dataset || {};
  if (d.m) sill.send('media', d.m);
  else if (d.n) sill.send('note', +d.n);
  else if ('clr' in d) sill.send('clearnotes', 1);
  else if (d.mute) { const a = d.mute === '*' ? mixer.all : mixer.apps.find(x => x.id === d.mute); if (a) { a.mute = !a.mute; sill.send('vol', d.mute, { mute: a.mute }); turning = null; DRAW.mixer(c); } }
  else if (d.use) { sill.send('clip', 'use', +d.use); c._said = 1; clearTimeout(c._st); c._st = setTimeout(() => { c._said = 0; DRAW.clip(c); }, 2200); DRAW.clip(c); }
  else if (d.drop) sill.send('clip', 'drop', +d.drop);
  else if (d.clip) sill.send('clip', d.clip);
  else if ('newev' in d) editEvent(c);
  else if ('undo' in d) { delete c.dataset.edit; c._h = ''; DRAW.agenda(c); sill.send('type', false); }
  else if (d.delev) set({ events: S.events.filter(x => x.id !== d.delev) });
  else if (d.note) openNote(c, d.note);
  else if ('newnote' in d) { saveSticky(c); const id = Date.now().toString(36), l = S.stickies.filter(n => n.text.trim()); S.stickies = [...l, { id, text: '' }].slice(-12); set({ stickies: S.stickies }); openNote(c, id); sill.send('type', true); setTimeout(() => $('textarea', c).focus(), 80); }
  else if (d.k) { const [id, day] = d.k.split('|'); set({ habits: S.habits.map(h => h.id !== id ? h : { ...h, days: h.days.includes(day) ? h.days.filter(x => x !== day) : [...h.days, day].slice(-400) }) }); }
  else if ('add' in d) set({ habits: [...S.habits, { id: Date.now().toString(36), name: '', days: [] }] });
  else if (d.t) set({ todos: S.todos.map(t => t.id === d.t ? { ...t, done: !t.done } : t) });
  else if (d.del) set({ todos: S.todos.filter(t => t.id !== d.del) });
  else if ('edit' in d) editCount(c);
  else if ('go' in d) sill.send('timer', 'go');
  else if ('reset' in d) sill.send('timer', 'reset');
  else if (d.pol) { c._i = (c._i || 0) + 1; DRAW.photos(c); }
  else if (c.dataset.t === 'water') { const n = S.water.day === dayKey() ? S.water.n : 0; set({ water: { ...S.water, day: dayKey(), n: Math.max(0, n + ('less' in d ? -1 : 1)) } }); }
});
function openNote(c, id) { saveSticky(c); const l = S.stickies.filter(n => n.id === id || n.text.trim()); if (l.length !== S.stickies.length) { S.stickies = l; set({ stickies: l }); } c._id = id; DRAW.sticky(c); lay(); }
function editEvent(c) {
  c.dataset.edit = 1; c._h = ''; c.innerHTML = `<div class="head"><span class="b">New appointment</span></div><form><input name="n" placeholder="What is it?" maxlength="80" required aria-label="What is it?"><div><input name="d" type="date" required value="${dayKey()}" aria-label="Day"><input name="t" type="time" aria-label="Time, leave empty for all day"></div><div><button type="button" data-undo>Cancel</button><button class="go">Add</button></div></form>`; sill.send('type', true); setTimeout(() => c.querySelector('input')?.focus(), 80);
}
function editCount(c) {
  c.dataset.edit = 1; c._h = ''; c.innerHTML = `<form><input name="n" placeholder="What for?" maxlength="40" value="${esc(S.countdown.name)}"><input name="d" type="date" required value="${esc(S.countdown.date)}"><button>Save</button></form>`; sill.send('type', true); setTimeout(() => c.querySelector('input')?.focus(), 80);
}
root.addEventListener('submit', e => {
  e.preventDefault(); const c = e.target.closest('.w');
  if (c.dataset.t === 'countdown') { const f = e.target; delete c.dataset.edit; set({ countdown: { name: f.n.value.trim(), date: f.d.value } }); sill.send('type', false); }
  if (c.dataset.t === 'agenda') { const f = e.target, v = f.n.value.trim(); if (!v) return; delete c.dataset.edit; c._h = ''; set({ events: [...S.events, { id: Date.now().toString(36), title: v, date: f.d.value, time: f.t.value, at: whenAt(f.d.value, f.t.value) }] }); sill.send('type', false); }
  if (c.dataset.t === 'todo') { const i = $('form input', c), v = i.value.trim(); if (!v) return; i.value = ''; set({ todos: [...S.todos, { id: Date.now().toString(36), text: v, done: false }] }); }
});
root.addEventListener('change', e => { const id = e.target.dataset.h; if (id) { const v = e.target.value.trim(); set({ habits: v ? S.habits.map(h => h.id === id ? { ...h, name: v } : h) : S.habits.filter(h => h.id !== id) }); } });
addEventListener('keydown', e => { if (e.key === 'Escape' || (e.key === 'Enter' && e.target.dataset?.h)) { const c = cards.countdown; if (e.key === 'Escape' && c?.dataset.edit) { delete c.dataset.edit; c._h = ''; DRAW.countdown(c); } const a = cards.agenda; if (e.key === 'Escape' && a?.dataset.edit) { delete a.dataset.edit; a._h = ''; DRAW.agenda(a); } document.activeElement.blur(); sill.send('type', false); } });
addEventListener('blur', () => { if (FIELD(document.activeElement)) document.activeElement.blur(); });

// ---------- right-click ----------
function shut() { if (menu) { menu.remove(); menu = null; hot(); } }
root.addEventListener('contextmenu', e => {
  e.preventDefault(); shut(); const c = e.target.closest('.w'); if (!c) return; const t = c.dataset.t, m = [];
  if (t === 'photos') m.push(['image', 'Choose photos', () => sill.send('pickphotos')]);
  if (t === 'countdown') m.push(['settings', 'Change the date', () => editCount(c)]);
  if (t === 'clip' && clips.length) m.push(['x', 'Clear the clipboard list', () => sill.send('clip', 'clear')]);
  if (t === 'agenda') m.push(['plus', 'Add an appointment', () => editEvent(c)]);
  if (t === 'sticky' && S.stickies.length) m.push(['x', 'Delete this note', () => { const [l, i] = sticky(c); clearTimeout(stickT); stickT = 0; S.stickies = l.filter((n, k) => k !== i); set({ stickies: S.stickies }); $('textarea', c)._id = ''; DRAW.sticky(c); }]);
  if (t === 'todo' && S.todos.some(x => x.done)) m.push(['check', 'Clear finished', () => set({ todos: S.todos.filter(x => !x.done) })]);
  m.push(['eye-off', 'Hide ' + TITLES[t].toLowerCase(), () => set({ widgets: { [t]: false } })], ['settings', 'Widget settings', () => sill.send('settings', 'widgets')]);
  menu = el('<div class="menu glass" role="menu"></div>'); for (const [i, l, f] of m) { const b = el(`<button role="menuitem">${icon(i)}<span>${l}</span></button>`); b.onclick = () => { shut(); f(); }; menu.append(b); }
  root.append(menu); const x = Math.min(innerWidth - menu.offsetWidth - 8, e.clientX), y = Math.min(innerHeight - menu.offsetHeight - 8, e.clientY); menu.style.left = x + 'px'; menu.style.top = y + 'px'; align(menu, x, y); hot();
});
sill.on('leave', shut); sill.on('timer', t => { T = t; if (cards.timer && !asleep) { DRAW.timer(cards.timer); pulse(); } });

// ---------- ticking ----------
function beat() {
  const c = cards.music; if (!c || !song || !c.querySelector('.bar')) return; const pos = song.pos + (song.playing ? (Date.now() - song.at) / 1000 : 0);
  $('.bar', c).style.visibility = song.dur ? '' : 'hidden'; $('.bar i', c).style.transform = `scaleX(${song.dur ? Math.min(1, pos / song.dur) : 0})`;
  const l = $('.line', c); let t = ''; for (const x of lyr) { if (x[0] <= pos + .25) t = x[1]; else break; } const has = lyr.length > 0 || Date.now() < keep; if ((l.style.display === 'none') === has) { l.style.display = has ? '' : 'none'; lay(); } if (!t && lyr.length) t = '\u266a'; if (l.textContent !== t) l.textContent = t;
}
// Wakes up only when something on the desktop is about to look different: a new minute, a second of the focus timer, the song moving on
let pulseT = 0; const wave = film(6);
function pulse() {
  clearTimeout(pulseT); if (!S || asleep) return wave(null); const n = Date.now(); let d = toMinute(n);
  if (T.on && cards.timer && T.end > n) d = Math.min(d, ((T.end - n - 500) % 1000 + 1000) % 1000 + 15);
  if (song?.playing && cards.music) { d = Math.min(d, toBeat(song, lyr, em() * 14.4)); if (keep > n) d = Math.min(d, keep - n + 15); }
  pulseT = setTimeout(turnOver, d); wave(!calmly.matches && cards.water && S.water.day === dayKey() && S.water.n > 0 && $('.wave', cards.water));
}
function turnOver() {
  if (cards.clock) DRAW.clock(cards.clock); if (T.on && cards.timer) DRAW.timer(cards.timer); if (song?.playing) beat();
  if (new Date().getMinutes() !== minute) { minute = new Date().getMinutes(); if (cards.messages) DRAW.messages(cards.messages); if (cards.agenda) DRAW.agenda(cards.agenda); }
  if (dayKey() !== root.dataset.day) { root.dataset.day = dayKey(); return place(); }
  pulse();
}
for (const [k, f] of Object.entries({ stats: d => stats = d, mixer: d => mixer = d, agenda: d => agenda = d, clips: d => clips = d })) sill.on(k, d => { f(d); const t = k === 'clips' ? 'clip' : k; if (S && !asleep && cards[t]) DRAW[t](cards[t]); });
const draw = () => S && !asleep && place();
// While a fullscreen app covers the desktop nothing is drawn; what comes in is kept, and shown in one go afterwards
const whenAt = (d, t) => new Date(d + 'T' + (t || '00:00')).getTime(); // only the page knows the time zone, so it works out the moment
const apply = async s => { if (s.events.some(e => !e.at)) set({ events: s.events.map(e => ({ ...e, at: e.at || whenAt(e.date, e.time) })) }); if (asleep && S) { S = late = s; return; } await paint(s); place(); };
const hush = q => { if (!!q === asleep) return; asleep = !!q; if (q) return pulse(); const s = late; late = null; if (s) apply(s); else draw(); }; sill.on('quiet', hush);
sill.on('state', apply); sill.on('recent', r => { recent = r; draw(); }); sill.on('weather', w => { weather = w; draw(); }); sill.on('song', s => { song = s; draw(); }); let keep = 0; // between two songs the lyric line keeps its place for a moment, so the widgets below don't bounce
sill.on('lyrics', l => { keep = lyr.length && !l.length && song ? Date.now() + 6000 : l.length ? 0 : keep; lyr = l; if (S && cards.music && !asleep) { beat(); pulse(); } }); addEventListener('resize', draw);
// Calendar files are read here, one batch after the other
let reading = null, queue = Promise.resolve(); const script = f => new Promise((ok, no) => { const s = document.createElement('script'); s.src = f; s.onload = ok; s.onerror = () => { s.remove(); no(new Error(f + ' did not load')); }; document.head.append(s); });
sill.on('parse', ({ files }) => { queue = queue.then(async () => { try { await (reading ||= script('ical.js').then(() => script('agenda.js'))); sill.send('agenda', await readCalendars(files)); } catch (e) { reading = null; sill.send('pageerror', 'calendar ' + e.message); sill.send('agenda', { list: [], bad: files.map(f => f.id), names: {} }); } }); });
sill.init().then(async d => { weather = d.weather; song = d.song; lyr = d.lyrics; T = d.timer; recent = d.recent || []; stats = d.stats; mixer = d.mixer; agenda = d.agenda; clips = d.clips; root.dataset.day = dayKey(); await apply(d.state); window.up = 1; sill.send('up'); hush(d.quiet); document.fonts.ready.then(() => { place(); ready = true; }); });
