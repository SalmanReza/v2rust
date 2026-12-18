# Prayer Times — Rust Edition (v2.0.0)

A complete Rust rewrite of Prayer Times 5.7.1. It keeps the prayer engine, 12
calculation methods, 5 Asr schools, high-latitude rules, Hijri crescent
prediction, weekly tracker, daily reflections, offline Qur'an translation,
astronomy, weather and reminders, and adds a sleeker live astrolabe fed by the
bundled JPL DE442S ephemeris.

The app runs in two forms from the same code base:

- **Web app**: Rust (Leptos 0.8) compiled to WebAssembly with Trunk.
- **Windows desktop app**: Tauri 2 shell with tray icon, close to tray, single
  instance, native notifications and autostart.

## Contents

| Path | What it is |
| --- | --- |
| `crates/core` | Pure Rust engine: prayer times, Hijri, ephemeris reader, astronomy, formatting. |
| `crates/ui` | Leptos web interface, styles, fonts, data and the astrolabe. |
| `src-tauri` | Tauri 2 desktop shell and configuration. |
| `kernel-part1/`, `kernel-part2/` | The two byte-exact halves of the JPL DE442S ephemeris (about 16 MB each). |
| `scripts/check-folder-limits.mjs` | Checks the 24 MB and 99-file folder limits. |
| `.github/workflows/build.yml` | Tests, builds the web app, deploys Pages and builds the Windows app. |
| `LICENSES`, `LICENSES-moon-sighting.txt` | Third-party notices. |

## Test it on GitHub

1. Create a new repository on GitHub.
2. Extract this ZIP. Upload or push all files inside `Prayer-Times-v2.0.0/` to
   the **root** of the repository so `Cargo.toml` is at the root.
3. In the repository open **Settings → Pages → Build and deployment** and set
   **Source** to **GitHub Actions**.
4. Push to `main` (or run **Actions → Build, test and publish Prayer Times
   2.0.0 → Run workflow**).
5. Wait for the workflow. It runs three jobs:
   - **Web app (Rust to WebAssembly)**: checks folder limits, runs the Rust core
     tests, builds the web app and uploads it as the `prayer-times-web`
     artifact. On `main` it also deploys the site to GitHub Pages.
   - **Deploy the web app to GitHub Pages**: publishes the site at
     `https://<your-name>.github.io/<repository-name>/`.
   - **Windows desktop app (Tauri 2)**: builds the web assets, builds the
     Windows app and uploads `Prayer-Times-2.0.0-Windows-x64`. Download the
     `.exe` installer (NSIS setup) or the portable
     `prayer-times-desktop.exe` from the workflow run page under
     **Artifacts**.

The first workflow run compiles Rust and can take 10 to 20 minutes.

## Run on your computer

Needed: Rust 1.90 or newer, the WebAssembly target, and Trunk.

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --locked

# Core tests and folder check
cargo test -p prayer-core
node scripts/check-folder-limits.mjs

# Web app (development server on http://127.0.0.1:8080)
cd crates/ui
trunk serve

# Web app (release build in ./dist)
trunk build --release
```

For the Windows desktop app, build the web assets first, then run Tauri from the
project root:

```sh
cd crates/ui
trunk build --release
cd ../..
npm install --global @tauri-apps/cli@^2
tauri build
```

The installer is written to `target/release/bundle/nsis/`.

## Features

- **Prayer times**: 12 calculation methods, 5 Asr schools, high-latitude rules,
  per-prayer adjustments, forbidden times and preferred times.
- **Dashboard**: live clock, next prayer countdown, live prayer card with
  fard/sunnah/nafl parts and progress, completion marks, reminders and
  notification support.
- **Location**: search from the bundled offline town list, coordinate entry,
  map link, city and country lookup, time zone lookup.
- **Tracker**: weekly view with per-day records, selected-day details and
  history.
- **Daily**: history events, revelation cards, daily reflections and pager.
- **Qur'an**: Surah, Juz' and Today's portion, 114 surahs, 30 juz, 556 ruku'
  passages, English (Saheeh International) and Bangla (Muhiuddin Khan), search,
  verse focus and mark-read progress.
- **Astronomy**: live DE442S astrolabe built from real ephemeris data, sun,
  moon and planet positions, rise and set times, eclipse estimate, moon phase
  and kernel status.
- **Weather**: current weather and daily high/low from Open-Meteo when online.
- **Settings**: 20 themes, 21 fonts, English and Bangla, time format, compact
  mode, reminders, notification controls, backup export and import.
- **Desktop shell**: tray icon with Open and Exit, close to tray, single
  instance, native notifications, autostart and live tray tooltip.

## Folder limits

Every folder in this package is under 24 MB and holds no more than 99 files
when its files are counted with all subfolders. The two ephemeris halves live in
separate top-level folders (`kernel-part1`, `kernel-part2`), each about 16 MB.
Build outputs (`target`, `dist`, `node_modules`) are not part of the package.
Run the check with:

```sh
node scripts/check-folder-limits.mjs
```

## Credits

Third-party texts, fonts, data and licences are listed in `LICENSES` and
`LICENSES-moon-sighting.txt`, with full licence texts next to the bundled files.
Main credits: Saheeh International and Muhiuddin Khan (Qur'an translations),
Tanzil Quran Metadata (CC BY 3.0), NASA/JPL DE442S ephemeris, moon-sighting by
Aric Camarata (MIT), GeoNames (CC BY 4.0), Open-Meteo (weather), and the font
authors under the SIL Open Font License and GNU GPL.
