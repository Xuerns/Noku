# Changelog

All notable changes to Noku are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0](https://github.com/Xuerns/Noku/compare/v0.1.3...v0.2.0) (2026-12-15)

### Features

* **pomodoro:** add a backend-owned focus timer with automatic focus, short break, and long break cycling, absolute deadline tracking, monotonic and wall clock reconciliation, generation-based transition deduplication, persisted restore, OS notifications, an audible alert, collapsed dock status, an expanded Pomodoro tab, and duration, session, sound, and volume settings
* **pomodoro:** add configurable reset, reset cycle, pause, resume, and status-preserving skip behavior with a separate daily completed-session counter and long-break streak
* **pomodoro:** move timer settings into the expanded Pomodoro tab and replace the native number spinners with segmented minus and plus steppers
* **pomodoro:** hide timer settings behind a gear button that swaps the timer view for a settings view with a `Back` button
* **pomodoro:** refine the expanded timer and settings UI with borderless icon and text actions (`Back`, `Skip`, `Reset`, and settings gear), phase-aware headings, a visual focus cycle progress bar, cleaner duration steppers, a grouped alert sound and volume bar, and a chronograph-style timer dial with precision ticks and a progress tip marker
* **pomodoro:** add built-in alert sound presets (`Chime`, `Bell`, `Marimba`, `Pulse`), validated custom audio upload (`MP3`, `WAV`, `OGG`, `M4A`, max 10 MB, max 5 min) with a waveform range trimmer (`2-15s` clip) and live preview, animated wave and ripple alert states, and instant cross-window alert stop controls
* **dock:** widen the expanded Media, Convert, Pomodoro, and Settings tabs to 816 px in capsule style and 800 px in notch style for more usable panel space

### Bug Fixes

* **pomodoro:** apply duration changes to the displayed timer immediately while idle and note that changes apply from the next phase while a timer is active
* **pomodoro:** play the alert sound for the first phase change after launch and preview the chime when sound or volume changes
* **pomodoro:** respect the Mascot visibility setting (`Panels` and `Off`) in the collapsed Pomodoro dock status and adjust dynamic width accordingly

## [0.1.3](https://github.com/Xuerns/Noku/compare/v0.1.2...v0.1.3) (2026-12-09)

### Features

* **display:** add 3-way `Display` mode segmented control (`Primary`, `Follow`, `All`) in Settings with 200ms debounced follow-cursor tracking, dynamic per-monitor dock windows, DPI-aware repositioning, per-window event scoping, and cross-window preference synchronization

### Refactoring

* **backend:** slim `src-tauri/src/lib.rs` to a pure Tauri bootstrap and split large Rust modules into cohesive single-responsibility submodules (`dock/{state,display,window}`, `clipboard/{history,watcher}`, `converter/pipeline`, `wallpaper/{library,platform}`)

## [0.1.2](https://github.com/Xuerns/Noku/compare/v0.1.1...v0.1.2) (2026-12-07)

### Features

* **settings:** add 3-way `Mascot` visibility segmented control (`All`, `Panels`, `Off`) to toggle mascot display in the collapsed clock and dock panels with clean fallback layouts
* **web:** add Open Graph and Twitter Card social share preview metadata for rich link previews on WhatsApp, Discord, Telegram, and X

### Bug Fixes

* **web:** optimize Open Graph preview image to JPEG under 300 KB (`og-image.jpg`) for reliable WhatsApp link preview rendering
* **ci:** split GitHub Pages workflow into separate `build` and `deploy` jobs with per-attempt artifact names and upgrade Pages actions to Node.js 24 releases to prevent duplicate artifact failures on re-runs
* **dock:** automatically reposition the dynamic island to the top center of an active monitor when its current monitor disconnects, turns off, or changes display topology or DPI scaling

## [0.1.1](https://github.com/Xuerns/Noku/compare/v0.1.0...v0.1.1) (2026-12-05)

### Features

* **clipboard:** redesign clipboard tab with expanded layout, full-width 3-line text rows, wide aspect-preserving image thumbnails, toggleable edge-to-edge image preview pane via `get_clipboard_item_detail`, and a toggleable full-height `Scratchpad` side pane
* **web:** link landing page download buttons directly to the Windows installer release asset

### Bug Fixes

* **clipboard:** capture single local image files copied from Windows File Explorer via `CF_HDROP` while ignoring multi-file selections, folders, network paths, and Cut operations
* **clipboard:** rename clipboard item `Plain` action button to `Copy` for all item types and show accented `Copied` checkmark feedback with accessible status announcements
* **settings:** hide `Replay welcome` button in production builds while keeping it available during development

## [0.1.0](https://github.com/Xuerns/Noku/releases/tag/v0.1.0) (2026-12-03)

### Features

* **dock:** add top-screen utility dock with flush notch and floating capsule styles, adaptive collapsed width, segmented hover layout, menu bar, and Light, Dark, and System themes
* **media:** add Windows SMTC media playback controls, timeline scrubbing, spinning vinyl artwork, and synced LRC and plain lyrics via LRCLIB
* **converter:** add local parallel image converter with drag-and-drop, file picker, resize presets, clipboard image copy, toast-synced queue auto-clear, and support for PNG, JPG, WebP, AVIF, ICO, SVG, TIFF, GIF, BMP, and QOI
* **clipboard:** add in-memory clipboard history with filtering by text, rich text, URLs, and images, capture pause control, and quick scratchpad
* **wallpaper:** add local folder wallpaper library with paginated thumbnails, `Fill`, `Fit`, `Stretch`, and `Center` previews, and Windows Shell wallpaper application
* **tray:** add Windows System Tray integration, single-instance guard, optional launch at Windows sign-in, and brand assets
* **onboarding:** add first-run mascot welcome flow with animated greeting, live dock style, theme, and startup controls, plus Settings replay
* **ui:** add flat purple brand accent across dock controls, hide visual scrollbars while keeping scroll active, and integrate mascot expressions across Media, Convert, Clipboard, Wallpaper, Settings About/GitHub footer, drag overlay, saved toast, and idle clock states
* **power:** add Windows low-battery detection via `GetSystemPowerStatus` to show the tired mascot and battery percentage in the collapsed dock when unplugged at or below 20%
* **installer:** add branded Windows NSIS installer and crying-mascot uninstaller graphics and icon
* **web:** add standalone static landing page in `web/` with animated hero mascot, faithful interactive Notch and Capsule dock preview (concave shoulders, segmented capsule bar, vinyl media player, and 5-row Settings panel), GitHub Releases API sync, live Light/Dark/System color-scheme syncing, responsive popover navigation, mascot state showcase, subtle custom scrollbar, and accessible FAQ accordion
* **ci:** add GitHub Pages deployment workflow for `web/` via GitHub Actions

### Bug Fixes

* **ui:** prevent text overflow inside dock tab panels and adjust Settings dock height to fit all rows without clipping
