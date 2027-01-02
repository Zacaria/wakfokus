<div align="center">

<img src="docs/img/hero.png" alt="WakFocus settings window, a turn notification and the Kikimeter fight meter" width="100%">

# WakFocus

**Never miss your turn in Wakfu again.**

A desktop companion for Wakfu multi-accounting on macOS and Windows: it tells you which character has to play, brings that game window forward, and keeps a live fight meter beside the game.

[![version](https://img.shields.io/badge/version-0.1.0-35e3c3?labelColor=121212)](apps/desktop/package.json)
[![platforms](https://img.shields.io/badge/platforms-macOS%20·%20Windows-b67cff?labelColor=121212)](#install)
[![built with](https://img.shields.io/badge/built%20with-Rust%20·%20Tauri-69bcff?labelColor=121212)](docs/development.md)

[Install](#install) · [Features](#features) · [Feature details](docs/features.md) · [Development](docs/development.md)

</div>

## Install

**macOS on Apple silicon:** [download the latest release](https://github.com/Zacaria/wakfokus/releases/latest), unzip it and move WakFocus to Applications.

**Windows, or from source:** with Node.js 18+, pnpm and Rust 1.78+:

```bash
cd apps/desktop && pnpm install && pnpm tauri build
```

The bundles land in `target/release/bundle/` (`.app` and DMG on macOS, MSI and NSIS on Windows). WakFocus opens its settings window; turn notifications and the Kikimeter run in their own always-on-top windows, and your settings are saved in `~/.wakfocus/config.json` (or the macOS Application Support folder). `pnpm tauri dev` runs it with hot reload.

### First launch, step by step

WakFocus opens « Mise en route » the first time and ticks each step when it sees it done. You can close it with « Plus tard » and reopen it from the Diagnostic tab.

1. **Find Wakfu.** The usual install folder is detected. If the game is elsewhere, click « Choisir le dossier de Wakfu » and pick the `Wakfu` folder created by the Ankama Launcher.
2. **Allow Accessibility** (macOS only). WakFocus needs it to read window names and bring them forward.
3. **Add the Java option.** In the Ankama Launcher, open Wakfu's settings, tick « Afficher les paramètres utilisateurs avancés », go to the end of the « Options Java » field, type a space and paste the text WakFocus gives you. Close every game window and start the game again: the step ticks once your characters are on screen.
4. **Start a fight.** As soon as one of your characters has to play, its window comes forward.

<img src="docs/img/feature-setup.png" alt="The first-launch guide: game found, Accessibility allowed, and the Java option to copy into the Ankama Launcher" width="100%">

To undo it, remove that text from « Options Java » and restart the game. WakFocus never changes a game file ([where its setting lives](docs/features.md#first-launch)).

## Features

<p align="center"><img src="docs/img/demo.gif" alt="The Kikimeter during a replayed fight: bars filling, the ranking reordering and each character's head reacting to kills, hits and heals" width="520"></p>

### Know whose turn it is

WakFocus watches every Wakfu window, shows which character has to play and brings that window forward, with an optional sound. It reads the start of each turn in the game's own log, once you add the Java option WakFocus gives you to the Ankama Launcher. When a window title changes after the turn line, matching is retried for 3 seconds. Selecting an archived `wakfu.log.N` reads the `wakfu.log` family root. No game file is modified. If that signal ever stops working, switch the detection method to OCR, which reads the screen instead ([details](docs/features.md#detection-method)).

<img src="docs/img/feature-turn.png" alt="The settings window with the turn notification for Fae-Lin" width="100%">

### A fight meter beside the game

The Kikimeter shows damage dealt, damage received, healing and shields for every fighter, live. Each head reacts to the fight: a grin on a kill, sweat when hit, hearts when healed.

<img src="docs/img/feature-kikimeter.png" alt="The Kikimeter overlay next to its settings tab" width="100%">

### Every fight, remembered

Statistics keeps per-character totals across fights, and the meter steps back through recent fights.

<img src="docs/img/feature-statistics.png" alt="The Statistics tab with per-character totals" width="100%">

### See what WakFocus sees

Diagnostic shows which Wakfu windows WakFocus sees and whether the turn signal is received.

<img src="docs/img/feature-diagnostic.png" alt="The Diagnostic tab with the turn signal state" width="100%">

Your combat log stays on your machine: the Kikimeter reads it locally, and raw log lines are neither stored nor sent over the network. More in [docs/features.md](docs/features.md).

<sub>All visuals are captures of the real app with fictional characters and a fictional install; no real account or log.</sub>

## Contributors

<!-- contributors:start -->

<a href="https://github.com/Zacaria"><img src="https://avatars.githubusercontent.com/u/5860751?v=4&s=96" width="48" height="48" alt="Zacaria"></a>
<a href="https://github.com/aayushprsingh"><img src="https://avatars.githubusercontent.com/u/172073271?v=4&s=96" width="48" height="48" alt="aayushprsingh"></a>

<!-- contributors:end -->

## Releases

See [CHANGELOG.md](CHANGELOG.md) for published versions and [CONTRIBUTING.md](CONTRIBUTING.md#releases) for the release steps.
