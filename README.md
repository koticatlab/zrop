# zrop

A cross-platform screenshot tool for Windows, macOS and Linux.

It is built with Rust and [Tauri 2](https://tauri.app). Rust handles screen capture, global hotkeys, the tray icon and the clipboard. A web front end (Vite + TypeScript) draws the region selector and the annotation tools.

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

## Layout

```
src/          front end (Vite + TypeScript)
src-tauri/    Rust app (Tauri): capture, hotkeys, tray, clipboard
```
