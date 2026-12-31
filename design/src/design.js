window.DIR = {key: 'mono', margin: 21, wear: true, view: {t: 30 + 54, b: 58, label: 24, between: 10}, codeWidths: [300, 720], sheetWidth: 340, leastFree: 320, tabName: n => n.replace('.kei', ''),
  m: {nameFont: "700 14px 'Hanken Grotesk'", attrFont: "14px 'Hanken Grotesk'", typeFont: "12.5px 'Geist Mono'", noteFont: "12.5px 'Geist Mono'", head: 32, row: 21, foot: 8, pad: 13, gap: 13, gx: 52, gy: 18, icon: 15, bend: 9, feet: {long: 11, open: 5.5}},
  list: l => l.map(d => `<button class="li${d.on ? ' on' : ''}" data-act="pick" data-v="${d.name}">${d.name}${d.problems ? `<b title="${d.problems} problem"></b>` : ''}</button>`).join('') + `<button class="add" data-act="add" title="Add diagram">${K.icon('plus', 16)}</button>`,

  // The menus of the menu bar, as step 21 to 24 describe them. A row is null for a line. `on` is a check, `off` a
  // command that is not possible, and `rows` a submenu. `s` is what they show: {side, mode, clear, typing, moved, manual}.
  menus: s => {
    const row = (text, keys = '', more = {}) => ({text, keys, ...more}), off = c => ({off: !c}), pictures = [['Diagram', 'diagram'], ['Whole canvas', 'whole canvas']];
    return [
      ['File', [row('New file', 'Ctrl+N'), row('Open', 'Ctrl+O'), row('Open recent', '', {rows: [...['game-planner', 'agent-auth', 'treasury'].map(f => row(`~/Projects/${f}.kei`)), null, row('Clear list')]}), null,
        row('Save', 'Ctrl+S'), row('Save as', 'Ctrl+Shift+S'), row('Export', '', {rows: pictures.flatMap(([a, b], i) => [...(i ? [null] : []), row(a + ' as SVG'), row(a + ' as PNG'), row(`Copy ${b} as PNG`)])}), null,
        row('Close tab', 'Ctrl+W'), null, row('Preferences', 'Ctrl+,', {act: 'preferences'}), null, row('Quit', 'Ctrl+Q')]],
      ['Edit', [row('Undo', 'Ctrl+Z', off(s.typing || s.moved)), row('Redo', 'Ctrl+Shift+Z', off(false)), null, row('Cut', 'Ctrl+X', off(s.typing)), row('Copy', 'Ctrl+C'), row('Paste', 'Ctrl+V', off(s.typing)), null, row('Select all', 'Ctrl+A', off(s.typing))]],
      ['View', [row('Zoom in', 'Ctrl+='), row('Zoom out', 'Ctrl+-'), row('100%', 'Ctrl+0'), row('Show all', 'Ctrl+1'), null,
        row('Code panel on the right', '', {act: 'side', v: s.side === 'left' ? 'right' : 'left', on: s.side === 'right'}), null,
        row('Mode', '', {rows: DIR.modes.map(([v, t]) => row(t, '', {act: 'mode', v, on: s.mode === v}))})]],
      ['Diagram', [row('Add diagram'), row('Rename', 'F2'), row('Delete'), null, row('Reset layout', '', off(s.manual))]],
      ['Help', [row('Cheat sheet', 'F1', {act: 'sheet'}), null, row('Report a problem'), row('About Keikaku')]]];
  },
  modes: [['system', 'System'], ['light', 'Light'], ['dark', 'Dark']],
  // The kit leaves room for checks only in a menu that has one.
  pop: (rows, sub = null) => { const checks = rows.some(r => r && r.on);
    return `<div class="pop" role="menu">${rows.map((r, i) => !r ? '<hr>' : `<div class="rw" data-row="${i}"><button class="${r.off ? 'off' : ''}${r.rows && i === sub ? ' lit' : ''}" role="${'on' in r ? `menuitemcheckbox" aria-checked="${r.on}` : 'menuitem'}" ${r.off ? 'aria-disabled="true" tabindex="-1"' : `data-act="${r.rows ? 'sub' : r.act || 'none'}" data-v="${r.rows ? i : r.v || ''}"`}${r.rows ? ` aria-haspopup="menu" aria-expanded="${i === sub}"` : ''}>${checks ? r.on ? K.icon('check', 12) : '<svg width="12" height="12"></svg>' : ''}<span>${r.text}</span>${r.keys ? `<kbd>${r.keys}</kbd>` : ''}${r.rows ? K.icon('chevron-right', 12) : ''}</button>${r.rows && i === sub ? DIR.pop(r.rows) : ''}</div>`).join('')}</div>`; },
  bar: (menus, open = null, sub = null) => menus.map(([title, rows], i) => `<div class="title" data-title="${i}"><button class="${i === open ? 'lit' : ''}" role="menuitem" aria-haspopup="menu" aria-expanded="${i === open}" data-act="bar" data-v="${i}">${title}</button>${i === open ? DIR.pop(rows, sub) : ''}</div>`).join(''),

  // The row below the code. `open` says whether the cheat sheet is.
  status: (p, open) => (p ? `<button class="first" data-act="problem">${K.icon('circle-alert', 14)}<span>Line ${p.line + 1}: ${p.msg}</span></button>` : '<span class="quiet">No problems</span>') + `<button class="add${open ? ' lit' : ''}" data-act="sheet" title="Cheat sheet (F1)" aria-label="Cheat sheet" aria-pressed="${!!open}">${K.icon('book-open', 16)}</button>`,

  preferences: s => { const row = (name, act, choices, now) => `<div class="pref" role="radiogroup" aria-label="${name}"><span>${name}</span><div class="seg">${choices.map(([v, t]) => `<button role="radio" aria-checked="${v === now}" aria-label="${name}: ${t}" data-act="${act}" data-v="${v}">${t}</button>`).join('')}</div></div>`;
    return `<div class="dlg prefs" role="dialog" aria-label="Preferences" tabindex="-1"><h5>Preferences</h5><div class="all">${row('Code panel', 'side', [['left', 'Left'], ['right', 'Right']], s.side)}${row('Mode', 'mode', DIR.modes, s.mode)}${row('Background of exports', 'background', [['filled', 'Filled'], ['transparent', 'Transparent']], s.clear ? 'transparent' : 'filled')}</div><div class="row"><span></span><button class="btn main" data-act="shut" data-v="">Close</button></div></div>`; },

  // The cheat sheet, word for word from step 24: a heading, then what each example does and its code.
  topics: [
    ['Make an entity', [['A name, and its attributes between braces. After an attribute\'s name come its type and its notes.', 'users {\n    id uuid pk\n    email text unique\n    team_id uuid fk\n}'], ['A name with spaces needs quotes.', '"order items" {\n    id uuid pk\n}']]],
    ['Connect two entities', [['Many to one: many orders belong to one customer.', 'orders > customers'], ['One to many: the same, the other way round.', 'customers < orders'], ['One to one, with a space on both sides.', 'users - profiles'], ['Many to many.', 'students <> courses'], ['From one attribute to another.', 'orders.customer_id > customers.id']]],
    ['Add a colour', [['One of the names below, or any code such as #1e66f5.', 'users [color: blue]'], ['A relationship needs a colon before the brackets.', 'orders > customers: [color: orange]']]],
    ['Add an icon', [['Type "icon: " and choose from the list. A comma goes between two settings.', 'users [icon: user, color: green]']]],
    ['Change the look', [['The colour mode is pastel, bold or outline.', 'users [colorMode: bold]'], ['The text size is small, medium or large.', 'users [textSize: large]'], ['On a line of its own, it holds for every entity below.', 'colorMode outline']]],
    ['Add a title', [['It stands above the diagram.', 'title Billing']]],
    ['Choose the notation', [['Chen writes 1, N and M at the ends. The other one is crows-foot.', 'notation chen']]],
    ['Leave a comment', [['The diagram does not show it.', '// ask Mia about this']]]],
  // Code in its colours. The small parser here does not know names in quotes, so it gets one word of the same length.
  coloured: code => K.codeHTML(code, K.parse(code.replace(/"[^"]*"/g, q => q.replace(/\W/g, '_'))), DIR.wear),
  example: ([says, code], n, copied) => `<div class="eg"><p>${says}</p><button data-act="copy" data-v="${n}" aria-label="Copy ${K.esc(code).replace(/"/g, '&quot;')}"><code>${DIR.coloured(code)}</code>${DIR.copyIcon(copied)}</button></div>`,
  copyIcon: copied => K.icon(copied ? 'check' : 'copy', 14),
  colours: () => `<div class="names">${K.NAMED.map(c => `<span><u style="background:var(--${c})"></u>${c}</span>`).join('')}</div>`,
  sheet: () => { let n = 0; return `<header><b>Cheat sheet</b><button class="add" data-act="sheet" title="Close" aria-label="Close the cheat sheet">${K.icon('x', 16)}</button></header><div class="topics">${DIR.topics.map(([heading, examples]) => `<section><h4>${heading}</h4>${examples.map(e => DIR.example(e, n++)).join('')}${heading === 'Add a colour' ? DIR.colours() : ''}</section>`).join('')}</div>`; },
  toast: (title, text, action) => `<div class="fl toast" role="status">${K.icon('check', 16)}<div><b>${title}</b><span>${text}</span></div>${action ? `<button data-act="none">${action}</button>` : ''}</div>`,

  // From the canvas up, and in the order of the Tab key.
  shell: `<main id="cv"><div id="world"></div><div id="pick" class="fl" hidden></div></main>
<nav id="bar" class="strip" role="menubar" aria-label="Menu bar"></nav>
<div id="tabs" class="fl"></div><div id="tools" class="fl"></div>
<div id="dock"><div id="list" class="fl"></div><div id="zoom" class="fl"></div></div>
<section class="fl sheet" id="sheet" aria-label="Cheat sheet" hidden></section>
<section class="fl" id="ed"><div id="code"><div id="hl"></div><textarea id="ta" spellcheck="false" aria-label="Code"></textarea></div><div id="status" class="status"></div></section><div id="edge"></div>
<div id="toasts"></div><div id="menu" class="fl" hidden></div><div id="dialog" hidden></div>`};
