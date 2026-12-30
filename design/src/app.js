// The working window, shared by the full designs. Each design sets window.DIR (shell, metrics, list) and its own CSS.
(() => {
const $ = id => document.getElementById(id), flags = new URLSearchParams(location.hash.slice(1)), M = DIR.m;
const S = window.STATE = {mode: flags.get('mode') || DIR.mode || 'light', file: 0, sel: 'Crafting', ent: flags.get('ent') ?? 'recipes', menu: flags.get('menu'), dialog: flags.has('dialog'), clear: false,
  names: ['Crafting', 'Billing'], code: {Crafting: K.CRAFTING, Billing: K.BILLING}, at: {}, moved: {Crafting: {}, Billing: {}}, cam: {x: 0, y: 0, z: 1}, unsaved: true, undo: []};
let D = {};
const compute = n => { const erd = K.parse(S.code[n]), p = K.place(erd, K.COLS[n] || [], M);
  for (const [e, [x, y]] of Object.entries(S.moved[n])) if (p.box[e]) Object.assign(p.box[e], {x, y});
  const b = Object.values(p.box); p.x0 = Math.min(0, ...b.map(b => b.x)); p.y0 = Math.min(0, ...b.map(b => b.y)); p.w = Math.max(...b.map(b => b.x + b.w), 120) - p.x0; p.h = Math.max(...b.map(b => b.y + b.h), 60) - p.y0; D[n] = {erd, p}; };

function vars() { const p = PALETTES[DIR.key][S.mode]; for (const k in p) document.documentElement.style.setProperty('--' + k, p[k]); document.documentElement.dataset.mode = S.mode; }
function tabs() { $('tabs').innerHTML = K.FILES.map((f, i) => `<div class="tab${i === S.file ? ' on' : ''}" data-act="file" data-v="${i}">${DIR.tabName ? DIR.tabName(f.name) : f.name}${f.unsaved && S.unsaved ? '<span class="dot" title="Unsaved changes"></span>' : ''}<button class="x" data-act="close" data-v="${i}" title="Close">${K.icon('x', 12)}</button></div>`).join('') + (DIR.fileMenu ? `<button class="add" data-act="none" title="New file">${K.icon('plus', 16)}</button><button class="add${S.menu === 'file' ? ' lit' : ''}" data-act="menu" data-v="file" title="Open and save">${K.icon('folder-open', 16)}</button>` : ''); }
function tools() { $('tools').innerHTML = [['theme', 'palette', 'Theme'], ['mode', S.mode === 'dark' ? 'moon' : 'sun', 'Mode'], ['export', 'download', 'Export']].map(([m, i, t]) => `<button class="tool${S.menu === m ? ' on' : ''}" data-act="menu" data-v="${m}" title="${t}">${K.icon(i, 16)}<span>${t}</span></button>`).join(''); }
function list() { $('list').innerHTML = DIR.list(S.names.map(n => ({name: n, on: n === S.sel, d: D[n], problems: D[n].erd.problems.length}))) }
function hl() { const {erd} = D[S.sel]; $('hl').innerHTML = K.codeHTML(S.code[S.sel], erd, DIR.wear); mark(); }
function mark() { const e = D[S.sel].erd.entities.find(e => e.name === S.ent); $('hl').querySelectorAll('.ln').forEach(l => l.classList.toggle('cur', !!e && +l.dataset.line === e.line)); }
function status() { const p = D[S.sel].erd.problems; $('status').innerHTML = p.length ? `<button data-act="problem">${K.icon('circle-alert', 14)}<span>Line ${p[0].line + 1}: ${p[0].msg}</span></button>` : '<span class="quiet">No problems</span>'; $('status').classList.toggle('bad', !!p.length); }
function zoom() { $('zoom').innerHTML = `<button data-act="zoom" data-v="0.8" title="Zoom out">${K.icon('minus', 14)}</button><button data-act="zoom" data-v="0" title="Back to 100%">${Math.round(S.cam.z * 100)}%</button><button data-act="zoom" data-v="1.25" title="Zoom in">${K.icon('plus', 14)}</button>`; }

function canvas() {
  $('world').style.transform = `translate(${S.cam.x}px,${S.cam.y}px) scale(${S.cam.z})`;
  $('world').innerHTML = S.names.map(n => { const {erd, p} = D[n], [X, Y] = S.at[n];
    const en = erd.entities.map(e => { const b = p.box[e.name]; return `<div class="en${n === S.sel && e.name === S.ent ? ' picked' : ''}${e.color ? ' coloured' : ''}" data-e="${e.name}" style="left:${b.x}px;top:${b.y}px;width:${b.w}px;height:${b.h}px${e.color ? `;--c:${K.css(e.color)}` : ''}"><header>${e.icon ? K.icon(e.icon, M.icon) : ''}<strong>${e.name}</strong></header>${e.attrs.map(a => `<div class="at${/pk/.test(a.notes) ? ' pk' : ''}"><b style="width:${b.w1 + M.gap}px">${a.name}</b><span>${a.type}</span><em>${a.notes}</em></div>`).join('')}</div>`; }).join('');
    const g = DIR.margin; return `<div class="dg${n === S.sel ? ' on' : ''}" data-n="${n}" style="left:${X}px;top:${Y}px"><div class="fr" style="left:${p.x0 - g}px;top:${p.y0 - g}px;width:${p.w + 2 * g}px;height:${p.h + 2 * g}px"><i></i></div><div class="nm" style="left:${p.x0 - g}px;top:${p.y0 - g}px">${n}</div><svg class="rels" width="1" height="1">${K.linesSVG(erd, p.box, M)}</svg>${en}</div>`; }).join('');
  picker(); zoom();
}
function picker() {
  const d = D[S.sel], b = S.ent && d.p.box[S.ent], el = $('pick'); el.hidden = !b || S.dialog || !!S.menu; if (el.hidden) return;
  const cur = d.erd.entities.find(e => e.name === S.ent).color, z = S.cam.z, [X, Y] = S.at[S.sel];
  el.innerHTML = `<div class="dots">${K.NAMED.map(c => `<button class="c${cur === c ? ' on' : ''}" style="--c:var(--${c})" data-act="colour" data-v="${c}" title="${c}">${cur === c ? K.icon('check', 14) : ''}</button>`).join('')}</div><div class="hex"><label>Hex<input id="hex" value="${cur && cur[0] === '#' ? cur : ''}" placeholder="#1e66f5" spellcheck="false"></label><button data-act="colour" data-v="" class="none">No colour</button></div>`;
  const w = el.offsetWidth, W = $('cv').clientWidth, right = S.cam.x + (X + b.x + b.w) * z + 14, left = S.cam.x + (X + b.x) * z - w - 14;
  el.style.left = (right + w < W - 8 ? right : left) + 'px'; el.style.top = Math.max(8, S.cam.y + (Y + b.y) * z) + 'px';
}
function menus() {
  picker(); const el = $('menu'); el.hidden = !S.menu; if (!S.menu) return;
  const row = (act, v, text, on, more = '') => `<button class="mi${on ? ' on' : ''}" data-act="${act}" data-v="${v}">${on ? K.icon('check', 14) : '<svg width="14" height="14"></svg>'}<span>${text}</span>${more}</button>`;
  const sw = ['background', 'text', 'accent', 'red', 'blue'].map(c => `<u style="background:var(--${c})"></u>`).join('');
  el.dataset.menu = S.menu;
  el.innerHTML = {
    theme: () => `<div class="scroll">${K.THEMES.map((t, i) => i ? `<button class="mi" title="Not part of this mock-up"><svg width="14" height="14"></svg><span>${t}</span></button>` : row('none', '', t, true, `<span class="sw">${sw}</span>`)).join('')}</div><hr>${row('none', '', 'Duplicate this theme')}${row('none', '', 'Open themes folder')}`,
    file: () => row('none', '', 'Open', false, '<kbd>Ctrl O</kbd>') + row('none', '', 'Save', false, '<kbd>Ctrl S</kbd>') + row('none', '', 'Save as', false, '<kbd>Ctrl Shift S</kbd>') + `<h6>Recent files</h6>${['game-planner', 'agent-auth', 'treasury'].map(f => row('none', '', f, false, '<kbd>~/Projects</kbd>')).join('')}<hr>${row('none', '', 'Clear list')}`,
    mode: () => row('mode', 'system', 'System') + row('mode', 'light', 'Light', S.mode === 'light') + row('mode', 'dark', 'Dark', S.mode === 'dark'),
    export: () => `<h6>${K.esc(S.sel)}</h6>${row('none', '', 'Save as SVG')}${row('none', '', 'Save as PNG')}${row('none', '', 'Copy as PNG')}<h6>Whole canvas</h6>${row('none', '', 'Save as SVG')}${row('none', '', 'Save as PNG')}${row('none', '', 'Copy as PNG')}<hr>${row('clear', '', 'Transparent background', S.clear)}`}[S.menu]();
}
function dialog() { $('dialog').hidden = !S.dialog; $('dialog').innerHTML = `<div class="dlg"><h5>Save changes to ${K.FILES[S.file].name}?</h5><p>Your changes are lost if you don't save them.</p><div class="row"><button class="btn" data-act="answer" data-v="no">Don't save</button><span></span><button class="btn" data-act="answer" data-v="cancel">Cancel</button><button class="btn main" data-act="answer" data-v="save">Save</button></div></div>`; picker(); }
function code() { $('ta').value = S.code[S.sel]; hl(); }
// On opening, everything is in view: diagrams stand below each other, centred in the free part of the canvas.
function open() { const v = DIR.view, g = DIR.margin, W = $('cv').clientWidth - v.l - v.r, H = $('cv').clientHeight - v.t - v.b, w = Math.max(...S.names.map(n => D[n].p.w)) + 2 * g; let y = 0;
  for (const n of S.names) { S.at[n] = [g, y + v.label + g]; y += D[n].p.h + 2 * g + v.label + v.between; } const h = y - v.between, z = Math.min(1, (W - 24) / w, (H - 12) / h);
  S.cam = {z, x: Math.round(v.l + (W - w * z) / 2), y: Math.round(v.t + (H - h * z) / 2)}; }
function all() { S.names.forEach(compute); open(); vars(); tabs(); tools(); list(); code(); status(); canvas(); menus(); dialog(); }
function select(n, e, jump) { const other = n !== S.sel; S.sel = n; S.ent = e; if (other) code(); else mark(); list(); status(); canvas(); if (S.menu) menus(); if (jump && e) go(D[n].erd.entities.find(x => x.name === e).line); }
function go(line) { if (line < 0) return; const h = $('hl').firstElementChild.offsetHeight, ta = $('ta'); ta.scrollTop = Math.max(0, (line - 5) * h); $('hl').style.transform = `translateY(${-ta.scrollTop}px)`; }
function edit(text) { S.code[S.sel] = text; S.unsaved = true; compute(S.sel); hl(); status(); list(); canvas(); tabs(); }

const acts = {
  file: v => { S.file = +v; tabs(); }, close: v => { S.file = +v; tabs(); if (K.FILES[v].unsaved && S.unsaved) { S.dialog = true; dialog(); } },
  menu: v => { S.menu = S.menu === v ? null : v; tabs(); tools(); menus(); },
  mode: v => { S.mode = v === 'system' ? (matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light') : v; S.menu = null; vars(); tools(); menus(); },
  clear: () => { S.clear = !S.clear; menus(); }, none: () => {},
  answer: v => { S.dialog = false; if (v === 'save') S.unsaved = false; dialog(); tabs(); },
  pick: v => { select(v, null); const {p} = D[v], W = $('cv').clientWidth, H = $('cv').clientHeight, o = DIR.view; S.cam.z = 1; S.cam.x = o.l + (W - o.l - o.r - p.w) / 2 - S.at[v][0] - p.x0; S.cam.y = o.t + (H - o.t - o.b - p.h) / 2 - S.at[v][1] - p.y0; canvas(); },
  add: () => { let i = 1; while (S.names.includes('Diagram ' + i)) i++; const n = 'Diagram ' + i, last = S.names[S.names.length - 1]; S.names.push(n); S.code[n] = 'entity-relationship-diagram\n\n'; S.moved[n] = {}; S.at[n] = last ? [S.at[last][0], S.at[last][1] + D[last].p.h + 110] : [60, 60]; compute(n); acts.pick(n); $('ta').focus(); },
  colour: v => { edit(K.setColour(S.code[S.sel], S.ent, v || null)); $('ta').value = S.code[S.sel]; },
  problem: () => go(D[S.sel].erd.problems[0].line),
  zoom: v => { const W = $('cv').clientWidth / 2, H = $('cv').clientHeight / 2; zoomAt(W, H, +v ? +v : 1 / S.cam.z); }
};
function zoomAt(x, y, f) { const z = Math.min(4, Math.max(.1, S.cam.z * f)), k = z / S.cam.z; S.cam = {z, x: x - (x - S.cam.x) * k, y: y - (y - S.cam.y) * k}; canvas(); }

document.body.insertAdjacentHTML('afterbegin', DIR.shell);
document.addEventListener('click', e => { const t = e.target.closest('[data-act]'); if (t) { e.stopPropagation(); return acts[t.dataset.act](t.dataset.v); } if (S.menu && !e.target.closest('#menu')) { S.menu = null; tabs(); tools(); menus(); } });
document.addEventListener('change', e => { if (e.target.id === 'hex' && /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.test(e.target.value)) acts.colour(e.target.value); });
document.addEventListener('keydown', e => { if (e.key === 'Escape') { S.menu = null; S.dialog = false; tools(); menus(); dialog(); } if (e.key === 'Enter' && e.target.id === 'hex') e.target.blur(); });
$('ta').addEventListener('input', e => edit(e.target.value)); $('ta').addEventListener('scroll', e => { $('hl').style.transform = `translateY(${-e.target.scrollTop}px)`; });
$('cv').addEventListener('wheel', e => { e.preventDefault(); const r = $('cv').getBoundingClientRect(); if (e.ctrlKey || e.metaKey) zoomAt(e.clientX - r.left, e.clientY - r.top, Math.exp(-e.deltaY / 300)); else { S.cam.x -= e.shiftKey ? e.deltaY : e.deltaX; S.cam.y -= e.shiftKey ? 0 : e.deltaY; canvas(); } }, {passive: false});
$('cv').addEventListener('pointerdown', e => {
  if (e.target.closest('#pick,[data-act]')) return; const dg = e.target.closest('.dg'), en = e.target.closest('.en'), n = dg && dg.dataset.n, x0 = e.clientX, y0 = e.clientY; let far = false;
  const from = en ? {...D[n].p.box[en.dataset.e]} : dg ? [...S.at[n]] : {...S.cam};
  const move = v => { const dx = v.clientX - x0, dy = v.clientY - y0; if (!far && Math.hypot(dx, dy) < 4) return; if (!far) { far = true; if (en) for (const [k, b] of Object.entries(D[n].p.box)) S.moved[n][k] = [b.x, b.y]; if (dg) { S.sel !== n && select(n, en ? en.dataset.e : null); } }
    if (en) { S.ent = en.dataset.e; S.moved[n][S.ent] = [Math.round(from.x + dx / S.cam.z), Math.round(from.y + dy / S.cam.z)]; compute(n); } else if (dg) S.at[n] = [from[0] + dx / S.cam.z, from[1] + dy / S.cam.z]; else { S.cam.x = from.x + dx; S.cam.y = from.y + dy; } canvas(); };
  const up = () => { removeEventListener('pointermove', move); removeEventListener('pointerup', up); if (far) { list(); return; } if (en) select(n, en.dataset.e, true); else if (dg) select(n, null); else { S.ent = null; mark(); canvas(); } };
  addEventListener('pointermove', move); addEventListener('pointerup', up);
});
addEventListener('resize', canvas);
Promise.all([...document.fonts].map(f => f.load())).then(() => { all(); document.documentElement.dataset.ready = 1; });
})();
