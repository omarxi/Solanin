<p align="center">
  <img src="assets/icon.png" width="96" alt="Solanin Logo" />
</p>

<h1 align="center">Solanin v2.1.0</h1>

<p align="center">
  A lightweight, cross-platform plugin launcher for <strong>Ages of Conflict: World War Simulator</strong>, built in Rust (Linux AppImage, Windows <code>.exe</code> &amp; macOS <code>.app</code> — Experimental).
</p>

<p align="center">
  <a href="https://omarxi.github.io/Solanin/"><strong>Website &amp; Mod Browser</strong></a> ·
  <a href="https://github.com/omarxi/Solanin/releases/latest"><strong>Latest Release</strong></a>
</p>

---

## Preview

![Browse Plugins](assets/preview-browse.webp)

![Installed Plugins](assets/preview-installed.webp)

## Features
- **Automatic BepInEx 5 Setup**: Checks for `BepInEx` on startup and automatically installs the right build for Windows, Linux, or macOS (`5.4.23.6`) into your Steam game folder (with Unity 6 `HideManagerGameObject = true` pre-configured).
- **Steam Auto-Detection & Folder Picker**: Reads Steam's `libraryfolders.vdf` and `appmanifest_2186320.acf` to locate *Ages of Conflict: World War Simulator* automatically, or pick your folder manually in Settings.
- **Official & Community Catalog**: Fetches `catalog.json` plus VirusTotal-scanned community plugins from Supabase (including GitHub-repo-linked mods that auto-sync `.dll`/`.zip` releases and changelogs with ETag caching), caches the merged catalog for offline use, and verifies SHA-256 checksums before touching installed files.
- **One-Click Updates & Rollback Safety**: Update individual plugins or click **Update All**; downloads and checksum checks complete before replacing any active files.
- **Enable / Disable Anytime**: Toggling a plugin off removes its files from `BepInEx/plugins` while keeping them staged locally for instant re-enabling.
- **Mod Profiles & Shareable Modpacks**: Create switchable mod profiles and export/import `SOLANIN1:...` share codes so friends can install the exact same mod list in one click.
- **Built-in BepInEx Config Editor & Log Viewer**: Edit `BepInEx/config/*.cfg` settings visually inside Solanin, view color-coded `LogOutput.log` diagnostics, and copy a 1-click Support Bundle for bug reports.
- **Play Modded or Vanilla**: Split **▶ Play ▾** button lets you launch Vanilla (temporarily without BepInEx) anytime without uninstalling mods.
- **Drag-and-Drop, Deep Links & Version Rollback**: Drop `.dll`/`.zip` files straight onto Solanin to install, open `solanin://install/<mod-id>` links directly from the website, sort/filter by tags or popularity, roll back GitHub-linked mods to older releases, and watch real-time download progress bars.
- **8 Built-In Themes**: Switch live in **Settings → Appearance & Theme** between **Original**, **Dark Midnight** (OLED), **White (Light)**, **Warm Sand (Light)**, **Nordic Frost**, **Crimson Command**, **Emerald**, and **Amethyst**.
- **Built-in Auto-Updater**: Checks GitHub Releases, verifies `SHA256SUMS.txt` when available, and seamlessly updates and restarts Solanin on Windows and Linux AppImage.

## Download
Visit the **[Solanin Website](https://omarxi.github.io/Solanin/)** or grab the latest **`solanin-setup.exe`** / **`solanin-portable.exe`** (Windows), **`solanin-x86_64.AppImage`** (Linux), or **`Solanin-macos.zip`** (macOS, Apple Silicon & Intel — **Experimental**) from [Releases](https://github.com/omarxi/Solanin/releases).

> **macOS note (Experimental):** The macOS version is still experimental. Solanin isn't notarized by Apple, so the first time you open it, right-click `Solanin.app` → **Open** (or run `xattr -cr Solanin.app`). Launch the game with Solanin's **Play** button, or set the game's Steam Launch Options to `"./run_bepinex.sh" %command%` so BepInEx loads.

## Building from Source
Requires [Rust](https://rustup.rs/):
```bash
cargo run --release
```

Run tests and linter:
```bash
cargo clippy --all-targets -- -D warnings
cargo test
```

### Linux AppImage
```bash
chmod +x scripts/build-appimage.sh
./scripts/build-appimage.sh
```

### Windows `.exe` (cross-compile from Linux)
Requires `mingw-w64` (`x86_64-w64-mingw32-gcc`):
```bash
chmod +x scripts/build-windows.sh
./scripts/build-windows.sh
```

### macOS `.app` (on a Mac)
Requires Xcode Command Line Tools (`xcode-select --install`):
```bash
bash scripts/build-macos.sh          # Universal (Apple Silicon + Intel)
bash scripts/build-macos.sh --arm64  # Apple Silicon only
```
