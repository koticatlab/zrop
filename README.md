# zrop

A cross-platform screenshot tool for Windows, macOS and Linux.

It is built with Rust and [Tauri 2](https://tauri.app). Rust handles screen capture, global hotkeys, the tray icon and the clipboard. A web front end (Vite + TypeScript) draws the region selector and the annotation tools.

## Usage

zrop lives in the menu bar.

- **截取全屏** (full screen): the screen under the cursor is selected; move the cursor to choose another screen.
- **框选截屏** (region), or press **⌘1** anywhere: drag a rectangle on any screen.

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

## Layout

```
src/          front end (Vite + TypeScript)
src-tauri/    Rust app (Tauri): capture, hotkeys, tray, clipboard
```
