// Shared by all directions: content, a small ERD parser, line routing and rendering. No looks here.
(() => {
const CRAFTING = `entity-relationship-diagram

games [icon: gamepad-2, color: purple] {
    id uuid pk
    title String
    thumbnail String
}

items [icon: package, color: blue] {
    id uuid pk
    name String
    icon String
    game_id uuid fk
}
items.game_id > games.id

// one item can have several recipes
recipes [icon: hammer, color: orange] {
    id uuid pk
    output decimal
    is_default boolean
    item_id uuid fk
}
recipes.item_id > items.id [color: orange]

recipe_details [color: yellow] {
    id uuid pk
    input decimal
    item_id uuid fk
    recipe_id uuid fk
}
recipe_details.item_id > items.id
recipe_details.recipe_id > recipes.id

inventories [icon: backpack, color: green] {
    id uuid pk
    amount decimal
    item_id uuid fk
}
inventories.item_id > items.id

plans [icon: target, color: red] {
    id uuid pk
    target decimal
    note String
    created_at timestamp
    item_id uuid fk
}
plans.item_id > items.id
`;
const BILLING = `entity-relationship-diagram

customers [icon: user, color: teal] {
    id uuid pk
    email text
    country char(2)
}

subscriptions [icon: repeat, color: pink] {
    id uuid pk
    customer_id uuid fk
    renews_on date
}
subscriptions.customer_id > customers.id

invoices [icon: receipt, color: gray] {
    id uuid pk
    subscription_id uuid fk
    issued_on date
    paid boolean
}
invoices.subscription_id > subscriptions.id

invoice_lines {
    id uuid pk
    invoice_id uuid fk
    amount decimal
}
invoice_lines.invoice_id > invoices.id

payments {
    id uuid pk
    invoice_id uuid fk
    received_at timestamp
}
payments.invoice_id - invoices.id
`;
const NAMED = ['red','orange','yellow','green','teal','blue','purple','pink','gray'];
const THEMES = ['Keikaku','Ayu','Catppuccin','Dracula','Duskfox','Everforest','Flexoki','GitHub','Gruvbox','Iceberg','Kanagawa','Material','Melange','Modus','Night Owl','Nightfox','One','PaperColor','Rosé Pine','Selenized','Solarized','Tokyo Night','Tomorrow','Vitesse'];
const esc = s => s.replace(/[&<>]/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;'}[c]));

function parse(code) {
  const entities = [], rels = [], problems = [], tokens = [];
  const find = n => { let e = entities.find(e => e.name === n); if (!e) { e = {name:n, attrs:[], line:-1}; entities.push(e); } return e; };
  let cur = null;
  code.split('\n').forEach((raw, line) => {
    const t = []; tokens.push(t);
    const c = raw.indexOf('//'); const text = c >= 0 ? raw.slice(0, c) : raw;
    let m;
    if (/^\s*$/.test(text)) {}
    else if (/^\s*entity-relationship-diagram/.test(text)) t.push([0, text.length, 'kw']);
    else if (!cur && (m = text.match(/^\s*(title|notation|colorMode|textSize)\b/i))) t.push([0, m[0].length, 'kw']);
    else if (cur && /^\s*}/.test(text)) cur = null;
    else if (cur && (m = text.match(/^(\s*)(\S+)(?:(\s+)(\S+))?(?:(\s+)(.+?))?\s*$/))) {
      let at = m[1].length; t.push([at, at + m[2].length, 'attr']); at += m[2].length;
      if (m[4]) { at += m[3].length; t.push([at, at + m[4].length, 'type']); at += m[4].length; }
      if (m[6]) { at += m[5].length; t.push([at, at + m[6].length, 'note']); }
      cur.attrs.push({name:m[2], type:m[4] || '', notes:m[6] || ''});
    } else if ((m = text.match(/^(\s*)([\w]+)(?:\.(\w+))?(\s*)(<>|<|>|-)(\s*)([\w]+)(?:\.(\w+))?\s*(:?)\s*(\[.*\])?/))) {
      const a = m[1].length, al = m[2].length + (m[3] ? m[3].length + 1 : 0);
      t.push([a, a + m[2].length, 'ent', m[2]]); if (m[3]) t.push([a + m[2].length + 1, a + al, 'attr']);
      const o = a + al + m[4].length; t.push([o, o + m[5].length, 'op']);
      const b = o + m[5].length + m[6].length; t.push([b, b + m[7].length, 'ent', m[7]]);
      if (m[8]) t.push([b + m[7].length + 1, b + m[7].length + 1 + m[8].length, 'attr']);
      const rel = {from:[m[2], m[3]], to:[m[7], m[8]], op:m[5], line};
      if (m[10]) { const s = text.indexOf('['); const col = m[10].match(/color:\s*([#\w]+)/);
        if (m[9]) { rel.color = col && col[1]; t.push([s, s + m[10].length, 'set']); }
        else { t.push([s, s + m[10].length, 'set err']); problems.push({line, start:s, end:s + m[10].length, msg:'Add a colon before the brackets.'}); } }
      find(m[2]); find(m[7]); rels.push(rel);
    } else if ((m = text.match(/^(\s*)(\w+)(\s*)(\[.*?\])?(\s*)(\{)?/)) && m[2]) {
      const e = find(m[2]); e.line = line; const a = m[1].length; t.push([a, a + m[2].length, 'ent', m[2]]);
      if (m[4]) { const s = a + m[2].length + m[3].length; t.push([s, s + m[4].length, 'set']);
        const g = k => { const x = m[4].match(new RegExp('\\b' + k + ':\\s*([^,\\]]+)')); return x && x[1].trim(); }; e.icon = g('icon'); e.color = g('color'); }
      if (m[6]) cur = e;
    }
    if (c >= 0) t.push([c, raw.length, 'com']);
  });
  return {entities, rels, problems, tokens};
}

// Lines of code as HTML. `wear` gives entity names the colour of their entity.
function codeHTML(code, erd, wear) {
  return code.replace(/\n$/, '').split('\n').map((raw, i) => {
    let at = 0, out = '';
    for (const [s, e, k, name] of erd.tokens[i]) {
      out += esc(raw.slice(at, s));
      const ent = name && erd.entities.find(x => x.name === name);
      const style = wear && ent && ent.color ? ` style="--c:${css(ent.color)}"` : '';
      const msg = k.includes('err') ? ` title="${erd.problems.find(p => p.line === i).msg}"` : '';
      out += `<span class="t-${k.replace(' ', ' t-')}${style ? ' worn' : ''}"${style}${msg}>${esc(raw.slice(s, e))}</span>`; at = e;
    }
    return `<div class="ln" data-line="${i}"><i>${i + 1}</i><code>${out + esc(raw.slice(at)) || ' '}</code></div>`;
  }).join('');
}
const css = c => c && c[0] === '#' ? c : `var(--${c})`;

// Writes a colour into the code the way step 14 of the plan does.
function setColour(code, name, colour) {
  return code.split('\n').map(l => {
    const m = l.match(new RegExp('^(' + name + ')(\\s*)(\\[(.*?)\\])?(\\s*\\{)')); if (!m) return l;
    let items = (m[4] || '').split(',').map(s => s.trim()).filter(Boolean); const i = items.findIndex(s => /^color:/.test(s));
    if (colour) { i >= 0 ? items[i] = 'color: ' + colour : items.push('color: ' + colour); } else if (i >= 0) items.splice(i, 1);
    return m[1] + (items.length ? ` [${items.join(', ')}]` : '') + ' {';
  }).join('\n');
}

let ctx; const width = (s, font) => { ctx = ctx || document.createElement('canvas').getContext('2d'); ctx.font = font; return ctx.measureText(s).width; };

// Sizes and positions. `cols` lists entity names per column; each column is centred vertically.
function place(erd, cols, m) {
  const box = {}, known = cols.flat(); cols = cols.map(c => c.filter(n => erd.entities.some(e => e.name === n))).filter(c => c.length);
  const extra = erd.entities.map(e => e.name).filter(n => !known.includes(n)); if (extra.length) cols = [...cols, extra];
  for (const e of erd.entities) {
    const w1 = Math.max(0, ...e.attrs.map(a => width(a.name, m.attrFont))), w2 = Math.max(0, ...e.attrs.map(a => width(a.type, m.typeFont))), w3 = Math.max(0, ...e.attrs.map(a => width(a.notes, m.noteFont)));
    const head = width(e.name, m.nameFont) + (e.icon ? m.icon + 6 : 0) + 2 * m.pad;
    box[e.name] = {w:Math.ceil(Math.max(head, w1 + w2 + (w3 ? w3 + m.gap : 0) + m.gap + 2 * m.pad, m.min || 0)), h:m.head + e.attrs.length * m.row + (m.foot || 0), w1, w2};
  }
  if (!cols.length) return {box, w:240, h:90};
  const hs = cols.map(c => c.reduce((h, n) => h + box[n].h, 0) + (c.length - 1) * m.gy), H = Math.max(...hs); let x = 0;
  cols.forEach((c, i) => { let y = Math.round((H - hs[i]) / 2); const w = Math.max(...c.map(n => box[n].w)); for (const n of c) { Object.assign(box[n], {x, y}); y += box[n].h + m.gy; } x += w + m.gx; });
  const d = box.recipe_details, i = box.inventories, q = box.plans;
  if (d && i && q) d.y = Math.round((i.y + i.h + q.y) / 2 - m.head - 2.5 * m.row); // its line to items runs between two entities
  return {box, w:x - m.gx, h:H};
}
function route(a, ay, b, by, oneIsB = true) {
  const S = 24, T = 26;
  if (a.x + a.w + 2 * S <= b.x) { const k = oneIsB ? b.x - T : a.x + a.w + T; return [[a.x + a.w, ay], [k, ay], [k, by], [b.x, by]]; }
  if (b.x + b.w + 2 * S <= a.x) { const k = oneIsB ? b.x + b.w + T : a.x - T; return [[a.x, ay], [k, ay], [k, by], [b.x + b.w, by]]; }
  const k = Math.max(a.x + a.w, b.x + b.w) + S; return [[a.x + a.w, ay], [k, ay], [k, by], [b.x + b.w, by]];
}
function pathD(p, r) {
  const [a, b, c, d] = p; if (Math.abs(a[1] - d[1]) < 1) return `M${a}L${d}`;
  r = Math.min(r, Math.abs(b[1] - c[1]) / 2); const sy = Math.sign(c[1] - b[1]), s1 = Math.sign(b[0] - a[0]) || 1, s2 = Math.sign(d[0] - c[0]) || 1;
  return r ? `M${a}L${b[0] - s1 * r},${b[1]}Q${b} ${b[0]},${b[1] + sy * r}L${c[0]},${c[1] - sy * r}Q${c} ${c[0] + s2 * r},${c[1]}L${d}` : `M${a}L${b}L${c}L${d}`;
}
function foot(end, next, many, o) {
  const s = Math.sign(next[0] - end[0]) || 1, [x, y] = end;
  return many ? `M${x + s * o.long},${y}L${x},${y - o.open}M${x + s * o.long},${y}L${x},${y + o.open}` : `M${x + s * (o.bar || 7)},${y - o.open}V${y + o.open}`;
}
function linesSVG(erd, box, m) {
  return erd.rels.map(r => {
    const a = box[r.from[0]], b = box[r.to[0]]; if (!a || !b) return '';
    const ya = rowY(erd, r.from, a, m), yb = rowY(erd, r.to, b, m), p = route(a, ya, b, yb, r.op !== '<'), o = m.feet;
    const many = {'>':[1, 0], '<':[0, 1], '-':[0, 0], '<>':[1, 1]}[r.op];
    return `<g class="rel" data-from="${r.from[0]}" data-to="${r.to[0]}"${r.color ? ` style="--c:${css(r.color)}"` : ''}><path d="${pathD(p, m.bend)}"/><path class="end" d="${foot(p[0], p[1], many[0], o)}${foot(p[3], p[2], many[1], o)}"/></g>`;
  }).join('');
}
function rowY(erd, [n, attr], b, m) { const i = erd.entities.find(e => e.name === n).attrs.findIndex(a => a.name === attr); return b.y + (i < 0 ? m.head / 2 : m.head + (i + .5) * m.row); }

const icon = (n, size = 16) => `<svg class="ic" width="${size}" height="${size}" viewBox="0 0 24 24">${ICONS[n] || ''}</svg>`;
const ICONS = window.KEIKAKU_ICONS || {};

window.K = {CRAFTING, BILLING, NAMED, THEMES, parse, codeHTML, setColour, place, linesSVG, route, icon, css, esc,
  FILES: [{name:'game-planner.kei', unsaved:true}, {name:'agent-auth.kei'}, {name:'treasury.kei'}],
  COLS: {Crafting: [['games'], ['items'], ['recipes', 'inventories', 'plans'], ['recipe_details']], Billing: [['customers'], ['subscriptions'], ['invoices'], ['invoice_lines', 'payments']]}};
})();
