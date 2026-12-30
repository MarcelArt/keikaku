window.DIR = {key: 'mono', margin: 21, wear: true, fileMenu: true, view: {l: 424, t: 54, r: 0, b: 58, label: 24, between: 10}, tabName: n => n.replace('.kei', ''),
  m: {nameFont: "700 14px 'Hanken Grotesk'", attrFont: "14px 'Hanken Grotesk'", typeFont: "12.5px 'Geist Mono'", noteFont: "12.5px 'Geist Mono'", head: 32, row: 21, foot: 8, pad: 13, gap: 13, gx: 52, gy: 18, icon: 15, bend: 9, feet: {long: 11, open: 5.5}},
  list: l => l.map(d => `<button class="li${d.on ? ' on' : ''}" data-act="pick" data-v="${d.name}">${d.name}${d.problems ? `<b title="${d.problems} problem"></b>` : ''}</button>`).join('') + `<button class="add" data-act="add" title="Add diagram">${K.icon('plus', 16)}</button>`,
  shell: `<main id="cv"><div id="world"></div><div id="pick" class="fl" hidden></div></main>
<div id="tabs" class="fl"></div><div id="tools" class="fl"></div>
<section class="fl" id="ed"><div id="code"><div id="hl"></div><textarea id="ta" spellcheck="false" aria-label="Code"></textarea></div><div id="status"></div></section>
<div id="dock"><div id="list" class="fl"></div><div id="zoom" class="fl"></div></div><div id="menu" class="fl" hidden></div><div id="dialog" hidden></div>`};
