# Building, testing and releasing

## Requirements

- Windows 10 or 11, 64-bit, with WebView2
- Node.js 22+
- Rust stable with the MSVC toolchain (`rustup default stable-msvc`) and Visual Studio Build Tools (C++)

## Develop

```powershell
npm ci
npm run fetch:tools   # downloads PresentMon for the FPS meter and checks its SHA-256
npm run tauri dev      # desktop app with hot reload
npm run dev            # interface only, in a browser, with preview data
```

## Test

```powershell
npm run typecheck
npm test                                   # interface unit tests (Vitest)
cd src-tauri
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked            # engine and safety tests
```

The engine crate also builds and tests on Linux: `cargo test -p nexora-core`.

## Build installers

```powershell
npm run tauri build    # MSI and NSIS setup in src-tauri\target\release\bundle
```

Or run `scripts\build.ps1`, which does all of the above.

## Release

1. Bump the version in `package.json`, `src-tauri/Cargo.toml`, `src-tauri/core/Cargo.toml` and `src-tauri/tauri.conf.json`, and add a `CHANGELOG.md` entry.
2. Merge to `main`, then tag: `git tag v2.0.0 && git push origin v2.0.0`.
3. The **Release** workflow builds on `windows-latest`, runs the tests again, and publishes the setup `.exe`, `.msi`, a portable `.zip` and `SHA256SUMS.txt` to GitHub Releases.

## Website

The site in `website/` is static HTML and CSS with no build step. Vercel serves it
with `website` as the project root. The product film is rendered from code
(`website/media/nexora-film.*`).
