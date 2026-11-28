# zrop

A cross-platform screenshot tool for Windows, macOS and Linux.

It is built with Rust and [Tauri 2](https://tauri.app). Rust handles screen capture, global hotkeys, the tray icon and the clipboard. A web front end (Vite + TypeScript) draws the region selector and the annotation tools.

## Usage

zrop lives in the menu bar.

- **截屏** (screenshot), or press **⌘1** anywhere. Every screen freezes; then:
  - point at a screen's menu bar and click to capture that whole screen,
  - point at a window and click to capture that window,
  - or drag to capture an area.

Then choose **保存** (save, ⌘S) or **复制** (copy, ⌘C or Enter). Press Esc to cancel.

## Requirements

- Rust (stable)
- Node.js 20+ and npm
- The [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your platform

## Development

```sh
npm install
npm run tauri dev      # run the app with hot reload
npm run tauri build    # build a release bundle for this platform
```

## Release (macOS)

```sh
scripts/release-macos.sh
```

Runs the checks, builds `zrop.app` and a `.dmg`, signs them with the Developer ID Application certificate in the keychain (hardened runtime), then notarizes and staples the `.dmg`. Notarization needs credentials saved once in the keychain; see the top of the script. Nothing secret is stored in the repository.

## Layout

```
src/          front end (Vite + TypeScript)
src-tauri/    Rust app (Tauri): capture, hotkeys, tray, clipboard
```

## License

Copyright © 2026 Zhou Yang. Released under the [MIT License](LICENSE).
