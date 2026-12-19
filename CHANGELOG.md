# Changelog

Each `## X.Y.Z` section becomes the GitHub release notes for tag `vX.Y.Z`.

## 0.2.2

### Fixes
- `pip install --user EchoVault-CLI` on Linux produced an `echovault` command that crashed with `FileNotFoundError`. The wheel now installs the plain binary directly, so pip, pip `--user`, pipx and venv installs all work.
- Linux now relies on the system ALSA library (`libasound.so.2`), present on any desktop with audio. On minimal systems install `alsa-lib` (Fedora) or `libasound2` (Debian/Ubuntu).
- If you installed 0.2.1: run `pip install --user --upgrade EchoVault-CLI` (or `pipx upgrade EchoVault-CLI`).

## 0.2.1

A ground-up rewrite: EchoVault CLI is now a single native binary written in Rust, redesigned to match the EchoVault desktop app's "Hi-Fi Listening Room" look.

### New design
- Obsidian black canvas with hairline rounded panels. White marks focus; colour is reserved for real signal.
- Now-playing panel with cover art, title, artist, album and signal chips: `LOSSLESS`, sample rate, bit depth (when the desktop app has scanned it), estimated bitrate for lossy files, and the file format.
- Live level meter driven by the audio actually being decoded (green, amber, coral), plus a volume slider.
- Pill-style tabs, shuffle/repeat chips and a white play/pause button, matching the desktop app.
- Library stats panel: tracks, artists, liked, runtime, listened, storage.
- Layout adapts to the terminal size; Japanese and other wide-character titles align correctly.
- Clear empty states: no library found, no search matches, no liked songs.

### New features
- Search by title, artist or album with `/`.
- Liked view (`tab` or `1` / `2`) and `l` to like or unlike a track, saved back to the EchoVault library.
- Seek with `←` / `→`, page and jump keys, vim-style `j` / `k`.
- Repeat modes: off, all, one. The old repeat behaviour was unreliable.
- Previous restarts the current track if it has played for more than 3 seconds.
- Playing from a filtered list queues just that list.

### Under the hood
- Rust with ratatui, rodio (symphonia decoders: FLAC, WAV, MP3, AAC/M4A, OGG) and bundled SQLite. No Python runtime, faster startup, one executable.
- `pip install EchoVault-CLI` / `pipx install EchoVault-CLI` still works; the wheel now ships the compiled binary for Linux (x86_64, aarch64), macOS (Apple silicon, Intel) and Windows.
- Automated CI on every PR and a tag-driven release pipeline (PyPI trusted publishing plus GitHub release).
- New README sections: architecture and process flow, local testing, releases. Design tokens documented in `DESIGN.md`.

### Upgrading
- Same command (`echovault`) and same library file; nothing to migrate.
- Needs a truecolor terminal. Building from source on Linux needs ALSA headers (`libasound2-dev`).
- Library is read at startup; restart to pick up tracks the desktop app scanned later.
- Removed: the Textual themes (Dracula, Arctic) and the command palette.

## 0.0.5 and earlier

Python/Textual versions. See the git history.
