# Build helper: shared nav/footer injected into pages. Run: python3 partials.py
import re, pathlib
LOGO = '''<img src="/icon.svg" width="28" height="28" alt="" />'''
NAV = f'''<a class="skip" href="#main">Skip to content</a>
<header class="nav" id="nav"><div class="wrap">
  <a class="logo" href="/" aria-label="NEXORA home">{LOGO}NEXORA</a>
  <nav class="nav-links" aria-label="Main">
    <a href="/#how">Smart Care</a><a href="/#features">Features</a><a href="/#game-mode">Game Mode</a><a href="/#safety">Safety</a><a href="/#faq">FAQ</a><a href="https://github.com/ossamamehmood/NEXORA" rel="noopener">GitHub</a>
  </nav>
  <a class="btn btn-brand" href="/download">Download free</a>
  <button class="menu-btn" id="menu" aria-label="Open menu" aria-expanded="false">☰</button>
</div></header>'''
FOOT = f'''<footer><div class="wrap">
  <div><a class="logo" href="/">{LOGO}NEXORA</a><p style="margin-top:14px;max-width:36ch">Smart Care, safe cleaning and a reversible Game Mode for Windows 10 and 11. Free and open source under the MIT license.</p></div>
  <div><h4>Product</h4><a href="/download">Download</a><a href="/#how">Smart Care</a><a href="/#features">Features</a><a href="/#game-mode">Game Mode</a><a href="https://github.com/ossamamehmood/NEXORA/releases" rel="noopener">Release notes</a></div>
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
