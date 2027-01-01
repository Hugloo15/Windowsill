// Reads calendar files (iCal) and lists what's coming up, repeats included. Only loaded once there is a calendar to read, after ical.js
function upcoming(text, from, to) {
  const root = new ICAL.Component(ICAL.parse(text)); upcoming.name_ = String(root.getFirstPropertyValue('x-wr-calname') || ''); for (const z of root.getAllSubcomponents('vtimezone')) { const t = new ICAL.Timezone(z); if (!ICAL.TimezoneService.has(t.tzid)) ICAL.TimezoneService.register(t.tzid, t); }
  const all = root.getAllSubcomponents('vevent'), out = [], extra = new Map(), masters = []; for (const c of all) { const uid = c.getFirstPropertyValue('uid'); if (c.hasProperty('recurrence-id')) (extra.get(uid) || extra.set(uid, []).get(uid)).push(c); else masters.push(c); }
  const add = (e, s, f) => { const a = s.toJSDate().getTime(), b = f ? f.toJSDate().getTime() : a; if (b >= from && a <= to && !/^cancelled$/i.test(e.component.getFirstPropertyValue('status') || '')) out.push({ title: String(e.summary || 'Busy').slice(0, 120), at: a, end: b, day: !!s.isDate, hm: s.isDate ? '' : `${two(new Date(a).getHours())}:${two(new Date(a).getMinutes())}`, where: String(e.location || '').slice(0, 120) }); };
  for (const c of masters) try {
    const e = new ICAL.Event(c); if (!e.isRecurring()) { add(e, e.startDate, e.endDate); continue; } for (const x of extra.get(e.uid) || []) e.relateException(x);
    const it = e.iterator(); for (let n = 0, t; n < 20000 && (t = it.next()); n++) { const ms = t.toJSDate().getTime(); if (ms > to) break; if (ms < from - 32 * 864e5) continue; const d = e.getOccurrenceDetails(t); add(d.item, d.startDate, d.endDate); }
  } catch {} // one odd appointment shouldn't hide the rest
  return out;
}
async function readCalendars(files) {
  const now = Date.now(), list = [], bad = [], names = {};
  for (const { id, text } of files) { try { list.push(...upcoming(text, now - 3600e3, now + 14 * 864e5)); names[id] = upcoming.name_; } catch (e) { bad.push(id); sill.send('pageerror', 'calendar ' + String(e).replace(/".*/s, '').slice(0, 100)); } await new Promise(r => setTimeout(r)); } // a breath in between, for the widgets
  return { list: list.sort((a, b) => a.at - b.at).slice(0, 80), bad, names };
}
