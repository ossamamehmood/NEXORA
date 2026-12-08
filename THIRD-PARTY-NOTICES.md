# Third-party notices

NEXORA is MIT licensed. It includes or builds on the following work.

## Winapp2

- Project: https://github.com/MoscaDotTo/Winapp2
- License: Creative Commons Attribution-ShareAlike 4.0 International (CC BY-SA 4.0)
- Used for: optional community cleaning rules. The database is shipped unmodified at
  `src-tauri/core/data/winapp2.ini`, with its license at
  `src-tauri/core/data/WINAPP2-LICENSE.md`. NEXORA reads it at runtime and applies
  its own safety filters. The database itself stays under CC BY-SA 4.0; that license
  does not extend to NEXORA's code.

## FluentCleaner

- Project: https://github.com/builtbybel/fluentcleaner
- License: MIT
- Used for: design reference. Its approach of parsing Winapp2 in a shared core and
  expanding path variables informed NEXORA's Rust implementation. No code was copied.

## Kokoro (launch film voice)

- Project: https://github.com/hexgrad/kokoro (ONNX build: https://github.com/thewh1teagle/kokoro-onnx)
- License: Apache License 2.0
- Used for: the narration in the launch film. Only the generated audio ships, inside the film.
  The app itself doesn't include or use it.

## Fonts

Bricolage Grotesque, Onest and JetBrains Mono are bundled through Fontsource under the
SIL Open Font License 1.1.

## Rust and npm dependencies

Each dependency keeps its own license, listed in `src-tauri/Cargo.lock` and
`package-lock.json`. CI audits them for known vulnerabilities on every change.
