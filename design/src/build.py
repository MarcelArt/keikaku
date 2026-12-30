"""Builds keikaku.html and states.html, each with everything inside. Run: python3 design/src/build.py"""
import base64, json, pathlib
here = pathlib.Path(__file__).parent; root = here.parent.parent; out = here.parent
FONTS = [('Hanken Grotesk', 'HankenGrotesk', {400: 'Regular', 500: 'Medium', 600: 'SemiBold', 700: 'Bold'}), ('Geist Mono', 'GeistMono', {400: 'Regular', 500: 'Medium', 600: 'SemiBold'})]
b64 = lambda f: base64.b64encode((root / 'assets/fonts' / f).read_bytes()).decode()
face = ''.join(f"@font-face{{font-family:'{n}';font-weight:{w};src:url(data:font/ttf;base64,{b64(f'{f}-{s}.ttf')})}}" for n, f, ws in FONTS for w, s in ws.items())
theme = json.loads((root / 'themes/keikaku.json').read_text())
read = lambda f: (here / f).read_text()
data = f"{read('icons.js')}\nwindow.PALETTES={json.dumps({'mono': {m: theme[m] for m in ('light', 'dark')}})};\n{read('shared.js')}"
page = lambda title, css, js: f'<!doctype html><html lang="en"><head><meta charset="utf-8"><title>{title}</title><meta name="viewport" content="width=device-width"><style>{face}\n{css}</style></head><body>\n<script>{js}</script></body></html>'
css = read('base.css') + '\n' + read('design.css')
(out / 'keikaku.html').write_text(page('Keikaku: approved window', css, '\n'.join([data, read('design.js'), read('app.js')])))
(out / 'states.html').write_text(page('Keikaku: states', css + '\n' + read('states.css'), '\n'.join([data, read('design.js'), read('states.js')])))
print('built keikaku.html and states.html')
