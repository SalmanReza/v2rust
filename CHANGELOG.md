# Changelog

## Prayer Times 2.0.0 (Rust Edition)

A complete rewrite of Prayer Times 5.7.1 in Rust.

- New Rust core (`prayer-core`): prayer engine with 12 calculation methods, 5 Asr
  schools and high-latitude rules; Hijri crescent prediction with Umm al-Qura
  fallback; pure Rust reader for the bundled JPL DE442S ephemeris; sun, moon,
  planet and eclipse calculations.
- New web interface in Rust (Leptos 0.8, WebAssembly, built with Trunk): welcome
  and location search, dashboard with live countdown and prayer progress,
  weekly tracker, daily history and reflections, offline Qur'an with search and
  reading plan, astronomy page, settings, about page and backup export/import.
- New sleeker astrolabe drawn in SVG from live DE442S data. It has a plate, rete,
  rule, star pointers, sun and moon markers, real-time sky updates, drag, flip,
  rotate and reset controls.
- Real-time clock, prayer reminders and native notifications, with a 1 Hz live
  tick and no leaked timers.
- 20 themes, 21 fonts, English and Bangla interface, compact mode, responsive
  mobile layout.
- Windows desktop shell in Tauri 2: tray icon with Open and Exit, close to tray,
  single instance, native notifications, autostart and tray tooltip.
- DE442S kernel stored as two byte-exact parts in separate top-level folders
  (`kernel-part1`, `kernel-part2`) so every folder stays under 24 MB.
- GitHub Actions workflow: tests, checks folder limits, builds and deploys the
  web app to GitHub Pages, and builds the Windows installer and executable.
