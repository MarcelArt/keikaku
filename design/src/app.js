// The working window, shared by the full designs. Each design sets window.DIR (shell, metrics, list) and its own CSS.
(() => {
const $ = id => document.getElementById(id), flags = new URLSearchParams(location.hash.slice(1)), M = DIR.m;
const S = window.STATE = {mode: flags.get('mode') || DIR.mode || 'light', file: 0, sel: 'Crafting', ent: flags.get('ent') ?? 'recipes', menu: flags.get('menu'), dialog: flags.has('dialog') ? flags.get('dialog') || 'save' : null, clear: false,
  side: flags.get('side') || 'left', codeWidth: 412, sheet: flags.has('sheet'), bar: flags.has('bar') ? +flags.get('bar') : null, sub: flags.has('sub') ? +flags.get('sub') : null, typing: false, dragged: false, fitted: true,
  names: ['Crafting', 'Billing'], code: {Crafting: K.CRAFTING, Billing: K.BILLING}, at: {}, moved: {Crafting: {}, Billing: {}}, cam: {x: 0, y: 0, z: 1}, unsaved: true};
let D = {};
const compute = n => { const erd = K.parse(S.code[n]), p = K.place(erd, K.COLS[n] || [], M);
  for (const [e, [x, y]] of Object.entries(S.moved[n])) if (p.box[e]) Object.assign(p.box[e], {x, y});
  const b = Object.values(p.box); p.x0 = Math.min(0, ...b.map(b => b.x)); p.y0 = Math.min(0, ...b.map(b => b.y)); p.w = Math.max(...b.map(b => b.x + b.w), 120) - p.x0; p.h = Math.max(...b.map(b => b.y + b.h), 60) - p.y0; D[n] = {erd, p}; };

const system = matchMedia('(prefers-color-scheme: dark)'), variant = () => S.mode === 'system' ? system.matches ? 'dark' : 'light' : S.mode;
function vars() { const p = PALETTES[DIR.key][variant()]; for (const k in p) document.documentElement.style.setProperty('--' + k, p[k]); document.documentElement.dataset.mode = variant(); }
// Draws `html` into an element, and keeps the focus on the same button.
function draw(id, html) { const el = $(id), a = document.activeElement, at = el.contains(a) && a.dataset.act; const v = a?.dataset.v; el.innerHTML = html; if (at) [...el.querySelectorAll(`[data-act="${at}"]`)].find(b => b.dataset.v === v)?.focus(); }
function bar() { draw('bar', DIR.bar(DIR.menus({...S, moved: S.dragged, manual: Object.keys(S.moved[S.sel]).length}), S.bar, S.sub)); }
function tabs() { $('tabs').innerHTML = K.FILES.map((f, i) => `<div class="tab${i === S.file ? ' on' : ''}" data-act="file" data-v="${i}">${DIR.tabName ? DIR.tabName(f.name) : f.name}${f.unsaved && S.unsaved ? '<span class="dot" title="Unsaved changes"></span>' : ''}<button class="x" data-act="close" data-v="${i}" title="Close">${K.icon('x', 12)}</button></div>`).join('') + `<button class="add" data-act="none" title="New file">${K.icon('plus', 16)}</button>`; }
function tools() { $('tools').innerHTML = [['theme', 'palette', 'Theme'], ['mode', variant() === 'dark' ? 'moon' : 'sun', 'Mode'], ['export', 'download', 'Export']].map(([m, i, t]) => `<button class="tool${S.menu === m ? ' on' : ''}" data-act="menu" data-v="${m}" title="${t}">${K.icon(i, 16)}<span>${t}</span></button>`).join(''); }
function list() { $('list').innerHTML = DIR.list(S.names.map(n => ({name: n, on: n === S.sel, d: D[n], problems: D[n].erd.problems.length}))) }
function hl() { const {erd} = D[S.sel]; $('hl').innerHTML = K.codeHTML(S.code[S.sel], erd, DIR.wear); mark(); }
function mark() { const e = D[S.sel].erd.entities.find(e => e.name === S.ent); $('hl').querySelectorAll('.ln').forEach(l => l.classList.toggle('cur', !!e && +l.dataset.line === e.line)); }
function status() { draw('status', DIR.status(D[S.sel].erd.problems[0], S.sheet)); }
function zoom() { $('zoom').innerHTML = `<button data-act="zoom" data-v="0.8" title="Zoom out">${K.icon('minus', 14)}</button><button data-act="zoom" data-v="0" title="Back to 100%">${Math.round(S.cam.z * 100)}%</button><button data-act="zoom" data-v="1.25" title="Zoom in">${K.icon('plus', 14)}</button>`; }

function canvas() {
  $('world').style.transform = `translate(${S.cam.x}px,${S.cam.y}px) scale(${S.cam.z})`;
  $('world').innerHTML = S.names.map(n => { const {erd, p} = D[n], [X, Y] = S.at[n];
    const en = erd.entities.map(e => { const b = p.box[e.name]; return `<div class="en${n === S.sel && e.name === S.ent ? ' picked' : ''}${e.color ? ' coloured' : ''}" data-e="${e.name}" style="left:${b.x}px;top:${b.y}px;width:${b.w}px;height:${b.h}px${e.color ? `;--c:${K.css(e.color)}` : ''}"><header>${e.icon ? K.icon(e.icon, M.icon) : ''}<strong>${e.name}</strong></header>${e.attrs.map(a => `<div class="at${/pk/.test(a.notes) ? ' pk' : ''}"><b style="width:${b.w1 + M.gap}px">${a.name}</b><span>${a.type}</span><em>${a.notes}</em></div>`).join('')}</div>`; }).join('');
    const g = DIR.margin; return `<div class="dg${n === S.sel ? ' on' : ''}" data-n="${n}" style="left:${X}px;top:${Y}px"><div class="fr" style="left:${p.x0 - g}px;top:${p.y0 - g}px;width:${p.w + 2 * g}px;height:${p.h + 2 * g}px"><i></i></div><div class="nm" style="left:${p.x0 - g}px;top:${p.y0 - g}px">${n}</div><svg class="rels" width="1" height="1">${K.linesSVG(erd, p.box, M)}</svg>${en}</div>`; }).join('');
  picker(); zoom();
}
function picker() {
  const d = D[S.sel], b = S.ent && d.p.box[S.ent], el = $('pick'); el.hidden = !b || !!S.dialog || !!S.menu || S.bar !== null; if (el.hidden) return;
  const cur = d.erd.entities.find(e => e.name === S.ent).color, z = S.cam.z, [X, Y] = S.at[S.sel];
  el.innerHTML = `<div class="dots">${K.NAMED.map(c => `<button class="c${cur === c ? ' on' : ''}" style="--c:var(--${c})" data-act="colour" data-v="${c}" title="${c}">${cur === c ? K.icon('check', 14) : ''}</button>`).join('')}</div><div class="hex"><label>Hex<input id="hex" value="${cur && cur[0] === '#' ? cur : ''}" placeholder="#1e66f5" spellcheck="false"></label><button data-act="colour" data-v="" class="none">No colour</button></div>`;
  const v = view(), inside = (at, from, to) => Math.max(from, Math.min(at, to)), w = el.offsetWidth, W = $('cv').clientWidth, right = S.cam.x + (X + b.x + b.w) * z + 14, left = S.cam.x + (X + b.x) * z - w - 14;
  el.style.left = inside(right + w <= W - v.r ? right : left, v.l, W - v.r - w) + 'px'; el.style.top = inside(S.cam.y + (Y + b.y) * z, v.t, $('cv').clientHeight - v.b - el.offsetHeight) + 'px';
}
function menus() {
  picker(); const el = $('menu'); el.hidden = !S.menu; if (!S.menu) return;
  const row = (act, v, text, on, more = '') => `<button class="mi${on ? ' on' : ''}" data-act="${act}" data-v="${v}">${on ? K.icon('check', 14) : '<svg width="14" height="14"></svg>'}<span>${text}</span>${more}</button>`;
  const sw = ['background', 'text', 'accent', 'red', 'blue'].map(c => `<u style="background:var(--${c})"></u>`).join('');
  el.dataset.menu = S.menu;
  el.innerHTML = {
    theme: () => `<div class="scroll">${K.THEMES.map((t, i) => i ? `<button class="mi" title="Not part of this mock-up"><svg width="14" height="14"></svg><span>${t}</span></button>` : row('none', '', t, true, `<span class="sw">${sw}</span>`)).join('')}</div><hr>${row('none', '', 'Duplicate this theme')}${row('none', '', 'Open themes folder')}`,
    mode: () => DIR.modes.map(([v, t]) => row('mode', v, t, S.mode === v)).join(''),
    export: () => `<h6>${K.esc(S.sel)}</h6>${row('export', K.esc(S.sel) + '.svg', 'Save as SVG')}${row('export', K.esc(S.sel) + '.png', 'Save as PNG')}${row('none', '', 'Copy as PNG')}<h6>Whole canvas</h6>${row('export', DIR.tabName(K.FILES[S.file].name) + '.svg', 'Save as SVG')}${row('export', DIR.tabName(K.FILES[S.file].name) + '.png', 'Save as PNG')}${row('none', '', 'Copy as PNG')}<hr>${row('clear', '', 'Transparent background', S.clear)}`}[S.menu]();
}
const question = () => `<div class="dlg"><h5>Save changes to ${K.FILES[S.file].name}?</h5><p>Your changes are lost if you don't save them.</p><div class="row"><button class="btn" data-act="answer" data-v="no">Don't save</button><span></span><button class="btn" data-act="answer" data-v="cancel">Cancel</button><button class="btn main" data-act="answer" data-v="save">Save</button></div></div>`;
// While a dialog is open, nothing behind it can be used.
function dialog() { const el = $('dialog'); el.hidden = !S.dialog; for (const other of document.body.children) if (other !== el) other.inert = !!S.dialog; draw('dialog', S.dialog ? S.dialog === 'preferences' ? DIR.preferences(S) : question() : ''); picker(); }
function code() { $('ta').value = S.code[S.sel]; hl(); }
// What the panels leave, measured from each edge of the window. The cheat sheet covers the drawing if too little would be left.
const sheetFits = () => innerWidth - (12 + S.codeWidth + 12) - 12 - (DIR.sheetWidth + 12) >= DIR.leastFree;
function view() { const side = 12 + S.codeWidth + 12 + (S.sheet && sheetFits() ? DIR.sheetWidth + 12 : 0); return {...DIR.view, l: S.side === 'left' ? side : 12, r: S.side === 'left' ? 12 : side}; }
function panels() { const el = document.documentElement, v = view(); el.dataset.side = S.side; el.style.setProperty('--code', S.codeWidth + 'px'); el.style.setProperty('--l', v.l + 'px'); el.style.setProperty('--r', v.r + 'px');
  $('sheet').hidden = !S.sheet; $('sheet').classList.toggle('over', !sheetFits()); }
// Changes what the panels cover. The drawing moves along with the free area.
function change(act) { const middle = () => { const v = view(); return [(v.l + innerWidth - v.r) / 2, (v.t + innerHeight - v.b) / 2]; }, [x, y] = middle(); act(); panels();
  if (S.fitted) fit(); else { const [X, Y] = middle(); S.cam.x += X - x; S.cam.y += Y - y; } canvas(); }
// On opening, everything is in view: diagrams stand below each other, centred in the free part of the canvas.
function open() { const v = view(), g = DIR.margin; let y = 0; for (const n of S.names) { S.at[n] = [g, y + v.label + g]; y += D[n].p.h + 2 * g + v.label + v.between; } fit(); }
function fit() { const v = view(), g = DIR.margin, W = $('cv').clientWidth - v.l - v.r, H = $('cv').clientHeight - v.t - v.b, b = S.names.map(n => { const {p} = D[n], [x, y] = S.at[n]; return [x + p.x0 - g, y + p.y0 - g - v.label, x + p.x0 + p.w + g, y + p.y0 + p.h + g]; });
  const x = Math.min(...b.map(b => b[0])), y = Math.min(...b.map(b => b[1])), w = Math.max(...b.map(b => b[2])) - x, h = Math.max(...b.map(b => b[3])) - y, z = Math.max(.1, Math.min(1, (W - 24) / w, (H - 12) / h));
  S.cam = {z, x: Math.round(v.l + (W - w * z) / 2 - x * z), y: Math.round(v.t + (H - h * z) / 2 - y * z)}; S.fitted = true; }
function all() { S.names.forEach(compute); vars(); $('sheet').innerHTML = DIR.sheet(); panels(); open(); bar(); tabs(); tools(); list(); code(); status(); canvas(); menus(); dialog(); }
function select(n, e, jump) { const other = n !== S.sel; S.sel = n; S.ent = e; if (other) code(); else mark(); list(); status(); canvas(); if (S.menu) menus(); if (jump && e) go(D[n].erd.entities.find(x => x.name === e).line); }
function go(line) { if (line < 0) return; const h = $('hl').firstElementChild.offsetHeight, ta = $('ta'); ta.scrollTop = Math.max(0, (line - 5) * h); $('hl').style.transform = `translateY(${-ta.scrollTop}px)`; }
function edit(text) { S.code[S.sel] = text; S.unsaved = true; compute(S.sel); hl(); status(); list(); canvas(); tabs(); }

let timer, back;
// Shows a check on the example that was just copied, and on no other.
const copied = n => $('sheet').querySelectorAll('.eg button').forEach((b, i) => { b.lastElementChild.outerHTML = DIR.copyIcon(i === n); });
function shutMenus() { S.menu = S.bar = S.sub = null; bar(); tools(); menus(); }
const acts = {
  file: v => { S.file = +v; tabs(); }, close: v => { S.file = +v; tabs(); if (K.FILES[v].unsaved && S.unsaved) { S.dialog = 'save'; dialog(); } },
  menu: v => { S.menu = S.menu === v ? null : v; S.bar = S.sub = null; bar(); tools(); menus(); },
  bar: v => { S.bar = S.bar === +v ? null : +v; S.sub = S.menu = null; bar(); tools(); menus(); }, sub: v => { S.sub = +v; bar(); },
  side: v => { change(() => S.side = v); if (S.dialog) dialog(); }, sheet: () => { change(() => S.sheet = !S.sheet); status(); },
  preferences: () => { back = S.typing ? $('ta') : document.activeElement; S.dialog = 'preferences'; dialog(); $('dialog').firstChild.focus(); }, shut: () => { S.dialog = null; dialog(); back?.focus(); },
  background: v => { S.clear = v === 'transparent'; dialog(); },
  copy: v => { navigator.clipboard?.writeText(DIR.topics.flatMap(t => t[1])[v][1]).catch(() => {}); copied(+v); clearTimeout(timer); timer = setTimeout(copied, 2000); },
  export: v => { S.menu = null; tools(); menus(); $('toasts').insertAdjacentHTML('beforeend', DIR.toast('Exported ' + v, 'To Documents', 'Show in folder')); const el = $('toasts').lastChild; setTimeout(() => el.remove(), 10000); },
  mode: v => { S.mode = v; S.menu = null; vars(); tools(); menus(); if (S.dialog) dialog(); },
  clear: () => { S.clear = !S.clear; menus(); }, none: () => {},
  answer: v => { S.dialog = null; if (v === 'save') S.unsaved = false; dialog(); tabs(); },
  pick: v => { select(v, null); const {p} = D[v], W = $('cv').clientWidth, H = $('cv').clientHeight, o = view(); S.fitted = false; S.cam.z = 1; S.cam.x = o.l + (W - o.l - o.r - p.w) / 2 - S.at[v][0] - p.x0; S.cam.y = o.t + (H - o.t - o.b - p.h) / 2 - S.at[v][1] - p.y0; canvas(); },
  add: () => { let i = 1; while (S.names.includes('Diagram ' + i)) i++; const n = 'Diagram ' + i, last = S.names[S.names.length - 1]; S.names.push(n); S.code[n] = 'entity-relationship-diagram\n\n'; S.moved[n] = {}; S.at[n] = last ? [S.at[last][0], S.at[last][1] + D[last].p.h + 110] : [60, 60]; compute(n); acts.pick(n); $('ta').focus(); },
  colour: v => { edit(K.setColour(S.code[S.sel], S.ent, v || null)); $('ta').value = S.code[S.sel]; },
  problem: () => go(D[S.sel].erd.problems[0].line),
  zoom: v => { const W = $('cv').clientWidth / 2, H = $('cv').clientHeight / 2; zoomAt(W, H, +v ? +v : 1 / S.cam.z); }
};
function zoomAt(x, y, f) { const z = Math.min(4, Math.max(.1, S.cam.z * f)), k = z / S.cam.z; S.fitted = false; S.cam = {z, x: x - (x - S.cam.x) * k, y: y - (y - S.cam.y) * k}; canvas(); }

document.body.insertAdjacentHTML('afterbegin', DIR.shell);
document.addEventListener('click', e => { const t = e.target.closest('[data-act]'), act = t && t.dataset.act;
  // A click beside an open menu closes it, and so does choosing a row in the menu bar.
  if ((S.menu || S.bar !== null) && (t || !e.target.closest('.pop')) && !e.target.closest('#menu') && !['menu', 'bar', 'sub'].includes(act)) shutMenus();
  if (t) acts[act](t.dataset.v); });
// With a menu open, the next title opens its own by hovering. A submenu stays open until another row is hovered.
$('bar').addEventListener('mouseover', e => { if (S.bar === null) return; const title = e.target.closest('.title'), row = e.target.closest('.title>.pop>.rw'); let {bar: at, sub} = S;
  if (row) { const b = row.firstElementChild; sub = b.dataset.act === 'sub' ? +b.dataset.v : null; } else if (title && +title.dataset.title !== at) { at = +title.dataset.title; sub = null; }
  if (at !== S.bar || sub !== S.sub) { S.bar = at; S.sub = sub; bar(); } });
// The menu bar leaves the focus where the user was working.
$('bar').addEventListener('mousedown', e => e.preventDefault());
document.addEventListener('focusin', e => { if (!e.target.closest('#bar,#dialog')) S.typing = e.target.id === 'ta'; });
$('edge').addEventListener('pointerdown', e => { e.preventDefault(); const x0 = e.clientX, from = S.codeWidth, by = S.side === 'left' ? 1 : -1, [least, most] = DIR.codeWidths;
  const move = v => { S.codeWidth = Math.max(least, Math.min(most, from + by * (v.clientX - x0))); panels(); canvas(); }, up = () => { removeEventListener('pointermove', move); removeEventListener('pointerup', up); };
  addEventListener('pointermove', move); addEventListener('pointerup', up); });
document.addEventListener('change', e => { if (e.target.id === 'hex' && /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.test(e.target.value)) acts.colour(e.target.value); });
document.addEventListener('keydown', e => { if (e.key === 'Escape') { if (S.dialog) acts.shut(); else if (S.menu || S.bar !== null) shutMenus(); else if (S.sheet) acts.sheet(); }
  if (e.key === 'F1') { e.preventDefault(); if (!S.dialog) { shutMenus(); acts.sheet(); } } if (e.key === ',' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); if (!S.dialog) { shutMenus(); acts.preferences(); } } if (e.key === 'Enter' && e.target.id === 'hex') e.target.blur(); });
$('ta').addEventListener('input', e => edit(e.target.value)); $('ta').addEventListener('scroll', e => { $('hl').style.transform = `translateY(${-e.target.scrollTop}px)`; });
$('cv').addEventListener('wheel', e => { e.preventDefault(); const r = $('cv').getBoundingClientRect(); if (e.ctrlKey || e.metaKey) zoomAt(e.clientX - r.left, e.clientY - r.top, Math.exp(-e.deltaY / 300)); else { S.fitted = false; S.cam.x -= e.shiftKey ? e.deltaY : e.deltaX; S.cam.y -= e.shiftKey ? 0 : e.deltaY; canvas(); } }, {passive: false});
$('cv').addEventListener('pointerdown', e => {
  if (e.target.closest('#pick,[data-act]')) return; S.typing = false; const dg = e.target.closest('.dg'), en = e.target.closest('.en'), n = dg && dg.dataset.n, x0 = e.clientX, y0 = e.clientY; let far = false;
  const from = en ? {...D[n].p.box[en.dataset.e]} : dg ? [...S.at[n]] : {...S.cam};
  const move = v => { const dx = v.clientX - x0, dy = v.clientY - y0; if (!far && Math.hypot(dx, dy) < 4) return; if (!far) { far = true; if (en) for (const [k, b] of Object.entries(D[n].p.box)) S.moved[n][k] = [b.x, b.y]; if (dg) { S.sel !== n && select(n, en ? en.dataset.e : null); } }
    if (en) { S.ent = en.dataset.e; S.moved[n][S.ent] = [Math.round(from.x + dx / S.cam.z), Math.round(from.y + dy / S.cam.z)]; compute(n); } else if (dg) S.at[n] = [from[0] + dx / S.cam.z, from[1] + dy / S.cam.z]; else { S.fitted = false; S.cam.x = from.x + dx; S.cam.y = from.y + dy; } canvas(); };
  const up = () => { removeEventListener('pointermove', move); removeEventListener('pointerup', up); if (far) { S.dragged ||= !!dg; list(); return; } if (en) select(n, en.dataset.e, true); else if (dg) select(n, null); else { S.ent = null; mark(); canvas(); } };
  addEventListener('pointermove', move); addEventListener('pointerup', up);
});
addEventListener('resize', () => { panels(); if (S.fitted) fit(); canvas(); }); system.addEventListener('change', () => { vars(); tools(); });
Promise.all([...document.fonts].map(f => f.load())).then(() => { all(); document.documentElement.dataset.ready = 1; });
})();
