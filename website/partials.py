# Build helper: shared nav/footer injected into pages. Run: python3 partials.py
import re, pathlib
LOGO = '''<svg width="26" height="26" viewBox="0 0 32 32" aria-hidden="true"><defs><linearGradient id="lg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#02FEDC"/><stop offset=".52" stop-color="#5A5CFF"/><stop offset="1" stop-color="#F502FD"/></linearGradient></defs><rect x="1" y="1" width="30" height="30" rx="8" fill="#0f1119" stroke="url(#lg)" stroke-width="1.5"/><path d="M10 22V10l12 12V10" fill="none" stroke="url(#lg)" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/></svg>'''
NAV = f'''<a class="skip" href="#main">Skip to content</a>
<header class="nav" id="nav"><div class="wrap">
  <a class="logo" href="/" aria-label="NEXORA home">{LOGO}NEXORA</a>
  <nav class="nav-links" aria-label="Main">
    <a href="/#features">Features</a><a href="/#game-mode">Game Mode</a><a href="/#safety">Safety</a><a href="/#faq">FAQ</a><a href="https://github.com/ossamamehmood/NEXORA" rel="noopener">GitHub</a>
  </nav>
  <a class="btn btn-brand" href="/download">Download free</a>
  <button class="menu-btn" id="menu" aria-label="Open menu" aria-expanded="false">☰</button>
</div></header>'''
FOOT = f'''<footer><div class="wrap">
  <div><a class="logo" href="/">{LOGO}NEXORA</a><p style="margin-top:14px;max-width:36ch">Safe PC cleaning and reversible Game Mode for Windows 10 and 11. Free and open source under the MIT license.</p></div>
  <div><h4>Product</h4><a href="/download">Download</a><a href="/#features">Features</a><a href="/#game-mode">Game Mode</a><a href="https://github.com/ossamamehmood/NEXORA/releases" rel="noopener">Release notes</a></div>
  <div><h4>Trust</h4><a href="/security">Security</a><a href="/privacy">Privacy</a><a href="/terms">Terms</a></div>
  <div><h4>Project</h4><a href="https://github.com/ossamamehmood/NEXORA" rel="noopener">Source code</a><a href="https://github.com/ossamamehmood/NEXORA/issues" rel="noopener">Report a problem</a><a href="https://ossamamehmood.com" rel="noopener">Made by Ossama Mehmood</a></div>
</div></footer>
<script src="/site.js" defer></script>'''
for f in pathlib.Path('.').glob('*.html'):
    s = f.read_text()
    s = re.sub(r'<!--NAV-->.*?<!--/NAV-->', '<!--NAV-->' + NAV + '<!--/NAV-->', s, flags=re.S)
    s = re.sub(r'<!--FOOT-->.*?<!--/FOOT-->', '<!--FOOT-->' + FOOT + '<!--/FOOT-->', s, flags=re.S)
    f.write_text(s)
print('ok')
