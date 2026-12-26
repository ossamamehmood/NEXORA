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

## PresentMon (FPS meter)

- Project: https://github.com/GameTechDev/PresentMon (v2.6.0, `PresentMon-2.6.0-x64.exe`)
- License: MIT
- Used for: Game Mode's Measured FPS. The unmodified console program ships as
  `tools\PresentMon.exe`. NEXORA checks its SHA-256 before every run and refuses any other file.

```
Copyright (C) 2017-2024 Intel Corporation

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"),
to deal in the Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, sublicense,
and/or sell copies of the Software, and to permit persons to whom
the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included
in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS
OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.  IN NO EVENT SHALL
THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES
OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE,
ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE
OR OTHER DEALINGS IN THE SOFTWARE.
```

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

## hidapi (Rust crate)

- Project: https://github.com/ruabmbua/hidapi-rs
- License: MIT
- Used for: reading the battery of Logitech mice, keyboards and headsets over their own HID interface (read-only questions). The Logitech HID++ message format used is Logitech's publicly documented protocol; NEXORA's implementation is its own code.
