# zrop

A cross-platform screenshot tool for Windows, macOS and Linux, built with Rust and Tauri 2. The front end is Vite + TypeScript in `src/`. The Rust app is in `src-tauri/`.

## Commands

- `npm install`: install front-end dependencies
- `npm run tauri dev`: run the app
- `npm run build`: type-check and build the front end
- `cd src-tauri && cargo check` / `cargo clippy` / `cargo test`: check the Rust side

## Where the code goes

- Anything that touches the OS goes in Rust: screen capture, hotkeys, tray, clipboard, file output, permissions. The front end only draws the UI and calls Rust through Tauri commands.
- Each platform captures the screen differently: Windows Graphics Capture / DXGI, macOS ScreenCaptureKit, Linux X11 or the xdg-desktop-portal on Wayland. Keep that code behind a single interface in Rust, and put `#[cfg(target_os = ...)]` only inside that module.
- Wayland does not allow silent full-screen capture. The portal may show a system prompt. Design flows that work with that prompt; don't try to get around it.

## Task tracking

Tasks are tracked in the Mini Projects project `ZROP`. Mini Projects is only the tracker and is separate from this codebase. Put the task key in commit messages and PR titles: `feat[ZROP-n] summary`, `fix[ZROP-n] summary`, `docs[ZROP-n] summary`.

## Before a PR

Run `npm run build` and `cargo check`; once there is Rust code, also `cargo clippy` and `cargo test`. Review and merge rules are not defined yet. Ask before opening the first PR.
