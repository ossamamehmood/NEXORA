# Build helper: shared nav/footer injected into pages. Run: python3 partials.py
import re, pathlib
LOGO = '''<img src="/icon.svg" width="28" height="28" alt="" />'''
NAV = f'''<a class="skip" href="#main">Skip to content</a>
<div class="progress" aria-hidden="true"></div><div class="sky" aria-hidden="true"><i></i><i></i><i></i></div><div class="grain" aria-hidden="true"></div>
<header class="nav" id="nav"><div class="wrap">
  <a class="logo" href="/" aria-label="NEXORA home">{LOGO}NEXORA</a>
  <nav class="nav-links" aria-label="Main">
    <a href="/#how">Smart Care</a><a href="/#features">Features</a><a href="/#game-mode">Game Mode</a><a href="/#safety">Safety</a><a href="/#faq">FAQ</a><a href="https://github.com/ossamamehmood/NEXORA" rel="noopener">GitHub</a>
  </nav>
  <button class="theme-btn" id="theme" type="button" aria-label="Switch theme"><svg class="moon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z"/></svg><svg class="sun" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/></svg></button>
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
