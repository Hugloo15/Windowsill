const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
const el = (h) => { const t = document.createElement('template'); t.innerHTML = h.trim(); return t.content.firstElementChild; };
const esc = s => String(s ?? '').replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
let S, LOOK, wallKey = '';
const img = u => new Promise(r => { const i = new Image(); i.onload = () => r(i); i.onerror = () => r(null); i.src = u; });
// Colours for the user's own picture, taken from the picture itself
function fromPicture(i) {
  const c = document.createElement('canvas'); c.width = c.height = 24; const x = c.getContext('2d'); x.drawImage(i, 0, 0, 24, 24); const d = x.getImageData(0, 0, 24, 24).data;
  let r = 0, g = 0, b = 0, best = [255, 190, 140], bs = -1;
  for (let k = 0; k < d.length; k += 4) { r += d[k]; g += d[k + 1]; b += d[k + 2]; const mx = Math.max(d[k], d[k + 1], d[k + 2]), mn = Math.min(d[k], d[k + 1], d[k + 2]), s = (mx - mn) * (mx / 255); if (s > bs) { bs = s; best = [d[k], d[k + 1], d[k + 2]]; } }
  const n = d.length / 4, m = [r / n, g / n, b / n], avg = (m[0] + m[1] + m[2]) / 3 || 1, f = Math.min(1, 52 / avg);
  const t = m.map(v => Math.max(0, Math.min(255, Math.round((avg + (v - avg) * 1.5) * f)))), l = Math.max(...best) || 1;
  return { tint: t.join(','), glass: .55, ink: '#fff', accent: `rgb(${best.map(v => Math.round(150 + (v / l) * 105)).join(',')})`, clock: 'bold' };
}
const family = f => !f || f === 'figtree' ? 'Figtree' : JSON.stringify(f.replace(/^pc:/, ''));
async function dress() { // glass and letters
  const d = document.documentElement, c = (S.clear ?? 70) / 100, set = (k, v) => d.style.setProperty(k, v); d.classList.toggle('liquid', S.glass !== 'frosted');
  set('--clear', c); set('--tintA', (.1 + (1 - c) * .32).toFixed(3));
  // How strongly each spot shows the bent wallpaper: fully at the rim, fading inwards like a thick lens
  // Drawn once as a small picture: a blurred drawing would be worked out again each time a card changes
  if (c !== dress.c) { dress.c = c; const i = await img(`data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><filter id="b" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="4.6"/></filter><mask id="m"><rect width="100" height="100" fill="#ddd"/><rect x="8.500" y="8.500" width="83" height="83" rx="23" fill="#000" fill-opacity="${(1 - (1 - c) * .95).toFixed(3)}" filter="url(#b)"/></mask><rect width="100" height="100" fill="#fff" mask="url(#m)"/></svg>`)}`), k = document.createElement('canvas'); k.width = k.height = 300; if (i) k.getContext('2d').drawImage(i, 0, 0, 300, 300); if (dress.c === c) set('--lens', `url("${k.toDataURL()}")`); }
  set('--halo', LOOK.light ? '255,255,255' : '0,0,0'); const f = family(S.font); set('--font', f);
  if (f !== dress.last) { dress.last = f; try { await Promise.race([Promise.all(['300', '600', '800'].map(w => document.fonts.load(`${w} 16px ${f}`))), new Promise(r => setTimeout(r, 1200))]); } catch {} } // sizes depend on the letters, so wait for them
}
async function paint(state) {
  S = state; const i = S.thumb ? await img(S.thumb) : null;
  LOOK = S.looks.find(l => l.id === S.look) || (i ? fromPicture(i) : { tint: '30,32,48', glass: .8, ink: '#fff', accent: '#9fc0ff', clock: 'bold' });
  const r = document.documentElement.style, t = LOOK.tint.split(',').map(Number);
  r.setProperty('--tint', LOOK.tint); r.setProperty('--tint2', t.map(v => Math.min(255, v + (LOOK.light ? 6 : 34))).join(','));
  r.setProperty('--glass', LOOK.glass); r.setProperty('--ink', LOOK.ink); r.setProperty('--accent', LOOK.accent); r.setProperty('--lift', LOOK.light ? '92,47,64' : '255,255,255'); r.setProperty('--edge', LOOK.light ? .55 : .15);
  // Only the settings page may follow dark mode as a whole: on a see-through window it can paint the entire window dark
  r.setProperty(/settings/.test(location.pathname) ? 'color-scheme' : '--scheme', LOOK.light ? 'light' : 'dark');
  r.setProperty('--on', LOOK.light ? '#fff' : `rgb(${t.map(v => v * .6 | 0).join(',')})`);
  await dress();
  const W = screen.width, H = screen.height, key = S.wallpaper + W + 'x' + H; if (key === wallKey) return; wallKey = key;
  if (!i) return r.setProperty('--wall', 'none');
  const c = document.createElement('canvas'); c.width = 640; c.height = Math.round(640 * H / W); const x = c.getContext('2d'), s = Math.max(c.width / i.width, c.height / i.height) * 1.02;
  x.filter = 'blur(9px) saturate(1.25)'; x.drawImage(i, (c.width - i.width * s) / 2, (c.height - i.height * s) / 2, i.width * s, i.height * s);
  r.setProperty('--wall', `url(${c.toDataURL('image/jpeg', .92)})`);
}
// Line the blurred wallpaper up with the real one behind it
function align(e, x, y) { const s = `${screen.width}px ${screen.height}px`; e.style.backgroundSize = `auto, ${s}`; e.style.backgroundPosition = `0 0, ${-x}px ${-y}px`; const p = e.style; p.setProperty('--bs', s); p.setProperty('--bx', -x + 'px'); p.setProperty('--by', -y + 'px'); }
const DOTS = { 0: '0e11131519110e', 1: '040c040404040e', 2: '0e11010204081f', 3: '1f02040201110e', 4: '02060a121f0202', 5: '1f101e0101110e', 6: '0608101e11110e', 7: '1f010204080808', 8: '0e11110e11110e', 9: '0e11110f01020c' };
function dots(text) {
  let x = 0, o = '';
  for (const ch of text) {
    if (ch === ':') { o += `<circle cx="${x + .5}" cy="2.5" r=".42"/><circle cx="${x + .5}" cy="4.5" r=".42"/>`; x += 2; continue; }
    const m = DOTS[ch]; if (!m) continue;
    for (let r = 0; r < 7; r++) { const b = parseInt(m.substr(r * 2, 2), 16); for (let c = 0; c < 5; c++) { const on = b >> (4 - c) & 1; o += `<circle cx="${x + c + .5}" cy="${r + .5}" r="${on ? .42 : .2}"${on ? '' : ' opacity=".16"'}/>`; } }
    x += 6;
  }
  return `<svg class="dots" viewBox="0 0 ${x - 1} 7" fill="currentColor" role="img" aria-label="${text}">${o}</svg>`;
}
const degrees = n => face() === 'dots' && n >= 0 ? `<span style="display:flex;gap:.12em">${dots(String(n))}<svg viewBox="0 0 3 7" style="height:.72em;width:auto;margin-top:.1em" fill="none" stroke="currentColor" stroke-width=".7"><circle cx="1.4" cy="1.3" r=".95"/></svg></span>` : `<span class="num ${face() === 'light' ? 'light' : 'bold'}">${n}°</span>`;
const face = () => S.clock === 'auto' ? LOOK.clock : S.clock;
const digits = t => face() === 'dots' ? dots(t) : `<span class="num ${face()}">${t}</span>`;
// Endless animations, drawn a few times a second instead of at every refresh of the screen: css keeps them paused, and this moves them along. Give it what is in sight, or null
function film(fps) {
  let t = 0, e = null; return on => {
    on ||= null; if (on === e) return; e = on; clearInterval(t); if (!e) return; const l = e.getAnimations({ subtree: true }).filter(a => a.animationName), t0 = performance.now() - (l[0]?.currentTime || 0);
    t = setInterval(() => { const n = performance.now() - t0; for (const a of l) a.currentTime = n; }, 1000 / fps);
  };
}
const calmly = matchMedia('(prefers-reduced-motion:reduce)');
// Milliseconds until a clock shows something else. Never more than 20 seconds, so it is also right again soon after sleep or a changed time
const toMinute = n => Math.min(20000, 60000 - n % 60000 + 15);
// Milliseconds until the song's bar has moved by one pixel of the screen or the next lyric line starts
function toBeat(song, lyr, width) {
  const pos = song.pos + (Date.now() - song.at) / 1000, px = song.dur && pos < song.dur ? song.dur * 1000 / (width * devicePixelRatio) : Infinity, l = lyr.find(l => l[0] > pos + .25), line = l ? (l[0] - .25 - pos) * 1000 + 15 : Infinity, d = Math.max(500, px);
  return line < d + 500 ? Math.max(200, line) : d;
}
const two = n => String(n).padStart(2, '0'), dayKey = (d = new Date()) => `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
