# Contributing to zrop

A cross-platform screenshot tool for Windows, macOS and Linux, built with Rust and Tauri 2. The front end is Vite + TypeScript in `src/`. The Rust app is in `src-tauri/`.

## Commands

- `npm install`: install front-end dependencies
- `npm run tauri dev`: run the app
- `npm run build`: type-check and build the front end
- `cd src-tauri && cargo check` / `cargo clippy` / `cargo test`: check the Rust side

## Where the code goes

- Anything that touches the OS goes in Rust: screen capture, hotkeys, tray, clipboard, file output, permissions. The front end only draws the UI and calls Rust through Tauri commands.
- Each platform captures the screen differently: Windows Graphics Capture / DXGI, macOS ScreenCaptureKit, Linux X11 or the xdg-desktop-portal on Wayland. Keep OS-specific code in a per-OS submodule (`capture/macos.rs`, `region/macos.rs`) behind a platform-neutral interface, and keep `#[cfg(target_os = ...)]` at those module boundaries.
- Windows to pick: the app windows on screen are listed when the frames are taken (`capture::app_windows`; on macOS straight from CoreGraphics, keeping only layer-0 windows of other apps), sent to each overlay as fractions of its screen, and outlined under the pointer. A press that moves less than 3 px is a click and picks that window; more is a drag that selects an area. Rust polls the cursor and reports it to the overlay under it (`region-pointer`) so the outline works before that overlay gets mouse events. A picked window is drawn into the frozen frame without the windows above it (`region_window`, on macOS `CGWindowListCreateImage` with that window and those below it); the page fetches the frame again, and picking something else puts the frozen pixels back.
- There is one capture action (截屏, ⌘1). On the overlays a click picks the whole screen over its menu bar (the layer-24 menu bar windows, or a 24 pt strip when none is found), otherwise the window under the pointer; a drag selects an area. Either way the user then chooses 保存 or 复制.
- Region capture freezes every monitor and opens one overlay per monitor (`overlay-0`, `overlay-1`, …), each served its raw RGBA frame at `zrop://localhost/frame/<index>`. A selection lives on one monitor at a time: starting one calls `region_claim`, which clears the others. Only the overlay under the cursor takes keyboard focus. Selections come back in CSS pixels together with the overlay's CSS size, and Rust maps them to physical pixels (`region::to_pixels`).
- After a region is selected it stays on screen with a toolbar. Until annotating starts, dragging near its edges or corners resizes it (a resized window becomes a plain area). 保存 opens the system save panel, starting in the folder used last time (`settings.rs`, Downloads the first time). 复制 only copies. While the panel is open zrop stays in front; afterwards focus goes back to the previous app.
- While choosing what to capture (nothing selected yet, dragging, or resizing the selection), a magnifier (`src/loupe.ts`) beside the cursor shows the frozen screen's physical pixels around it (17 across, 8 px each), unsmoothed, on a pixel grid. It follows both DOM pointer moves and the `region-pointer` reports, so it works on every screen.
- Annotations (`src/annotate.ts`) are kept as shapes in the overlay's CSS pixels and drawn on the `#marks` canvas, clipped to the selection. On save or copy they are drawn again at the capture's physical resolution, using the exact pixel rect from `region_pixel_rect`, and sent as raw RGBA to `region_set_layer`. Rust alpha-blends that layer onto the crop. Pressing an annotation picks it and drags it; a picked line or arrow has a control point at each end, a rectangle, ellipse or blur at each corner, and dragging one resizes it. Text has a font and a size (`FONTS`, `SIZES`) instead of a width; the toolbar shows them in place of the width while the text tool is on or a text is being typed. Starting to annotate calls `region_lock`, which pins the selection: screen mode stops following the cursor and other overlays cannot claim.
- After every capture a toast (`toast/`, `toast.html`) says what happened. It is a borderless window that never takes focus. Write failures caused by macOS privacy settings get a button that opens System Settings › Files and Folders; the folder descriptions macOS shows live in `src-tauri/Info.plist`.
- On macOS the clipboard gets both PNG and TIFF (`output/macos.rs`), because browsers and many chat apps only read PNG.
- Global shortcuts live in `src-tauri/src/shortcut.rs`: ⌘1 (Ctrl+1 elsewhere) starts a region capture. They are system-wide, so the combination stops reaching other apps while zrop runs. A shortcut that fails to register is reported in a toast; it does not stop zrop from starting.
- Tray menu clicks wait `MENU_CLOSE_DELAY` before capturing, so the closing menu stays out of the shot.
- Monitor bounds from xcap are logical points on macOS but physical pixels on Windows and X11 (`capture::BOUNDS_ARE_PHYSICAL`). Windows placed from them (overlays, the toast) must use Tauri's physical or logical position/size accordingly; set the position first, then the size.
- Wayland does not allow silent full-screen capture. The portal may show a system prompt. Design flows that work with that prompt; don't try to get around it.

## Task tracking

Tasks are tracked in the Mini Projects project `ZROP`. Mini Projects is only the tracker and is separate from this codebase. Put the task key in commit messages and PR titles: `feat[ZROP-n] summary`, `fix[ZROP-n] summary`, `docs[ZROP-n] summary`.

## Menu bar icon

The tray icon is `src-tauri/icons/tray-template.png`: the approved 36 × 36 px template (18 pt at 2x), a black image with the shape in the alpha channel so macOS tints it for light and dark menu bars. It is embedded as supplied; the full-size artwork is `src-tauri/icons/source/tray-camera-master.png`. When the design changes, replace both with the approved files rather than redrawing; the tests in `tray_icon.rs` check the template is a real alpha mask with the viewfinder and lens ring see-through.

## App icon

The app icon (Dock, Finder, the .dmg) is full-bleed: recent macOS rounds every app icon itself, and artwork with its own rounded corners leaves the system's backing showing at the corners. `python3 scripts/make-app-icon.py` turns the artwork (`src-tauri/icons/source/app-icon-art.png`, from ZROP-37) into `app-icon.png`; then `npx tauri icon src-tauri/icons/source/app-icon.png` writes every size. Delete the `android/` and `ios/` folders it also writes.

## Before a PR

Run `npm run build`, and in `src-tauri/` run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test`. Fix any warnings before opening the PR.

There is no CI: these local checks are the only gate, so run them before every PR. Only macOS is built and tested for now; keep the Windows and Linux code compiling anyway (`#[cfg]` guards, nothing left unused on other targets), so those platforms can be picked up again.

## Pull requests

- Open one PR per ticket, from a branch named `feat/ZROP-n-short-name` (or `fix/`, `docs/`). PR titles follow the commit format above, with the key in the title.
- When one ticket builds on another that hasn't merged yet, stack its PR on the earlier ticket's branch.
- Once the local checks pass, the author merges the PR. Use a merge commit, not squash, so a PR stacked on top can be retargeted to `main` cleanly. With stacked PRs, merge the bottom one first. Never push to `main` directly.
- Things that can only be checked by hand (tray clicks, the overlay, permission prompts) go in the PR description as a test checklist.
