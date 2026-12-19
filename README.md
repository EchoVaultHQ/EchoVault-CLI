# EchoVault CLI

A terminal player for your [EchoVault](https://github.com/ACS-lessgo/EchoVault) library. Rust, [ratatui](https://ratatui.rs), [rodio](https://github.com/RustAudio/rodio). One binary, no Python.

It follows the desktop app's "Hi-Fi Listening Room" look: obsidian canvas, hairline modules, white for focus, and colour only where it means something (the lossless badge, the live level meter, the playing marker). See [DESIGN.md](DESIGN.md).

## Requirements

The CLI doesn't manage its own library. It reads the database the EchoVault desktop app builds (`sonicbox.db` in the app's config folder, e.g. `~/.config/EchoVault/`). Open the desktop app once and add a music folder first.

A terminal with truecolor (most modern ones) and a font with box-drawing and block characters.

## Install

```console
pipx install EchoVault-CLI      # or: pip install EchoVault-CLI
echovault
```

On Linux the prebuilt binary needs the system ALSA runtime (`libasound.so.2`; `alsa-lib` on Fedora, `libasound2` on Debian/Ubuntu), already present on most desktops. Upgrade with `pip install --user --upgrade EchoVault-CLI` or `pipx upgrade EchoVault-CLI`.

Or build from source: `cargo install --git https://github.com/EchoVaultHQ/EchoVault-CLI`. On Linux a source build needs the ALSA headers (`libasound2-dev` on Debian/Ubuntu, `alsa-lib-devel` on Fedora). Prebuilt wheels and binaries are attached to each GitHub release.

## Keys

| Key | Action |
|---|---|
| `↑` `↓` / `j` `k` | Move selection |
| `PgUp` `PgDn` `g` `G` | Page / top / bottom |
| `enter` | Play selected |
| `space` | Play / pause |
| `n` / `p` | Next / previous (`p` restarts the track after 3 s) |
| `←` `→` | Seek 5 s back / forward |
| `s` | Shuffle |
| `r` | Repeat: off, all, one |
| `+` `-` | Volume |
| `l` | Like / unlike (written back to the EchoVault library) |
| `/` | Search title, artist, album (`esc` clears) |
| `tab` / `1` `2` | Songs / Liked |
| `q` | Quit |

Formats: FLAC, WAV, MP3, AAC/M4A, OGG. The signal chips show what is actually playing: the decoder's sample rate, bit depth when the desktop app has scanned it, and an estimated bitrate for lossy files. `LOSSLESS` appears only for lossless containers.

Playing a track adds a play to the shared library, as in the desktop app.

## Architecture

A single Rust binary (`echovault`) with five small modules. There is no server, no config file and no network access.

```
                  ┌──────────────────────────────────────────────────┐
                  │ EchoVault desktop app (Electron)                 │
                  │  scans folders, tags, covers, loudness           │
                  └───────────────┬──────────────────────────────────┘
                                  │ writes
                       ~/.config/EchoVault/sonicbox.db  (SQLite, WAL)
                       ~/.config/EchoVault/covers/*.jpg
                                  │ reads / small writes
 ┌────────────────────────────────┴───────────────────────────────────┐
 │ echovault (this repo)                                              │
 │                                                                    │
 │  main.rs ── loop: tick → draw → poll input (50 ms)                 │
 │     │                                                              │
 │     ├─ app.rs    state + behaviour (queue, shuffle, repeat, keys)  │
 │     │    ├─ db.rs     library access (rusqlite)                    │
 │     │    └─ audio.rs  playback (rodio + symphonia) + level tap     │
 │     └─ ui.rs     pure rendering (ratatui), design tokens           │
 └────────────────────────────────────────────────────────────────────┘
```

| Module | Responsibility |
|---|---|
| `main.rs` | Terminal setup/restore, the event loop. Redraws every 50 ms so the clock and meter stay live; blocks on input for at most that long. |
| `app.rs` | The single `App` state struct. Handles every key, owns the filtered list, selection, now-playing, shuffle history and toasts. Decides what plays next. No drawing. |
| `db.rs` | Finds `sonicbox.db` (platform config dir + `EchoVault/`), loads tracks once at startup, computes library stats, and does the only two writes: play count and liked flag. |
| `audio.rs` | Opens the default output device, decodes one track at a time, exposes play/pause/seek/volume, and taps the sample stream to publish its peak level. |
| `ui.rs` | Turns `App` into frames. Holds the colour tokens (see [DESIGN.md](DESIGN.md)), the library table, side panel, progress line, transport bar and hint line. Never mutates playback. |

### Startup flow

1. `App::new()` opens the library. Missing file shows the "No library yet" screen with the path it looked for; an unreadable one shows a toast. Browsing still works without audio.
2. All tracks load into memory, ordered by artist, album, title. Stats (tracks, artists, liked, runtime, listened, storage) are computed from that list.
3. The audio device opens. If there is none (headless, no sound card), the UI still runs and playing shows a "no audio output" message.
4. `ratatui::init()` enters the alternate screen; a panic hook restores the terminal.

### Playback flow

```
 enter / n / p / auto-advance
          │
          ▼
   App::play(idx) ── file exists? ──no──▶ toast "file not found"
          │ yes
          ▼
   Audio::play(path)
     File → BufReader → rodio Decoder (symphonia: FLAC, WAV, MP3, AAC/M4A, OGG)
          → Tap (records peak of each ~1k samples into an atomic)
          → Player → mixer → output device
          │
          ▼
   db.bump_plays(id)   (shared with the desktop app)
```

- **Position and end of track:** elapsed time comes from the player itself. When its queue empties, `App::tick()` calls `next(auto = true)`.
- **Next:** shuffle picks a random entry from the current list. Otherwise it goes to the following row and wraps on a manual press. With repeat off, an automatic advance past the last row stops playback; repeat all wraps; repeat one replays the track.
- **Previous:** restarts the track if more than 3 s in. Otherwise it goes to the row above (or back through shuffle history).
- **Queue = what you see.** The playable list is the current view plus search filter, so filtering to an artist and pressing enter plays just that artist.
- **Seek and volume:** `←` `→` call `try_seek` on the player (clamped to the track length); volume moves in 5% steps.

### Level meter

`Tap` wraps the decoded source and stores the largest absolute sample of every ~1,024 samples. Each tick the UI reads it, multiplies by volume, converts to dBFS, maps a 40 dB window to 0..1, and applies a fast-attack, slow-release smoothing (×0.82 per tick). Green up to 60%, amber to 80%, coral above. It reads the real signal; it is not an animation.

### Rendering flow

`draw()` paints a black frame, then lays out: header, body, progress line, transport pill, hint line. The body is the library plus (at 96+ columns) the side panel.

- **Library:** title, artist, album, time columns sized from the available width. Album drops when the table is narrow. Scroll offset follows the selection.
- **Side panel:** cover (decoded from the cached JPEG and drawn as half-block cells, so any truecolor terminal works), title, artist, album, signal chips, library stats. Height decides what stays: stats go first, then the cover.
- **Signal chips:** sample rate comes from the decoder; bit depth from the DB when the desktop app has scanned it; bitrate for lossy files is estimated from file size and duration. `LOSSLESS` only for FLAC/WAV/AIFF/ALAC.
- **Text fitting:** every column is clipped and padded by display width (not character count) so Japanese titles line up.
- The cover is cached per track and size; it re-decodes only when either changes.

### Data contract with the desktop app

| Table / column | Used for | Written by CLI |
|---|---|---|
| `tracks`: `title`, `artist`, `album`, `duration`, `file_path`, `cover`, `file_size`, `bitDepth` | Library list, now playing, chips | no |
| `tracks.artist_id` | Distinct artist count | no |
| `tracks.isLiked` | Liked view, heart marker | yes (`l`) |
| `tracks.noOfPlays` | "listened" stat | yes (+1 per play) |

The CLI opens the database with a 2 s busy timeout because the desktop app may hold the write lock. A failed write shows a toast and never crashes playback. If the desktop app changes the schema, `db.rs` is the only place to update. The library is read once at startup; restart to pick up newly scanned tracks.

### Design

Terminal port of the desktop app's "Hi-Fi Listening Room": black canvas, hairline rounded modules, white for focus, colour only for real signal. Tokens and rules are in [DESIGN.md](DESIGN.md) and at the top of `src/ui.rs`.

### Dependencies

| Crate | Why |
|---|---|
| `ratatui`, `crossterm` | Terminal UI and input |
| `rodio` (with `symphonia-all`) | Output device and decoding |
| `rusqlite` (bundled SQLite) | Library access, no system SQLite needed |
| `image` (jpeg, png) | Cover decoding |
| `unicode-width` | Correct column widths for CJK |
| `dirs`, `anyhow` | Config path, error plumbing |

### Packaging and release flow

```
 edit code ──▶ PR ──▶ ci.yml: cargo test + release build on Linux/macOS/Windows
                │
              merge to main
                │
   bump Cargo.toml version ──▶ git tag vX.Y.Z ──▶ push tag
                                         │
                                         ▼
                                  publish.yml
        verify-version (tag == Cargo.toml) ─▶ wheels (5 targets) + sdist
                                         │
                         ┌───────────────┴───────────────┐
                         ▼                               ▼
              PyPI (trusted publishing)         GitHub release (files + notes)
              pip install EchoVault-CLI
```

`pyproject.toml` uses maturin with `bindings = "bin"`: the wheel contains the compiled `echovault` executable and no Python code, which is why `pip`/`pipx` installs work without Rust. Details and one-time setup are under [Releases](#releases).

## Development

```console
cargo run
cargo test
```

## Testing locally

1. **Prerequisites:** [Rust](https://rustup.rs) (stable), ALSA headers on Linux (`sudo apt install libasound2-dev` or `sudo dnf install alsa-lib-devel`), and a library: run the EchoVault desktop app once and add a music folder so `~/.config/EchoVault/sonicbox.db` exists.
2. **Run it:**
   ```console
   git clone https://github.com/EchoVaultHQ/EchoVault-CLI.git
   cd EchoVault-CLI
   cargo run            # debug build, quick to compile
   cargo run --release  # optimized build, use for judging smoothness
   ```
3. **Install it as the `echovault` command** (re-run to rebuild):
   ```console
   cargo install --path . --force
   echovault
   ```
4. **Unit tests:** `cargo test`
5. **Try these by hand:**
   - `enter` on a track plays it; `space` pauses; `←` `→` seek; the level meter should move with the music.
   - `/` then type: the list filters live; `esc` clears.
   - `tab` switches to Liked; with no likes you should see an empty-state message.
   - Resize the terminal: below 96 columns the side panel hides, below 86 the level/volume group hides.
   - Rename or move `sonicbox.db` temporarily: you should see the "No library yet" screen with the path it looked for.

**Heads up:** the CLI works on your real library. Playing a track adds a play and `l` changes the liked flag in `sonicbox.db`. To test safely, back the file up first (`cp ~/.config/EchoVault/sonicbox.db ~/sonicbox.db.bak`) and restore it afterwards.

## Releases

Releases are automated (`.github/workflows/publish.yml`). The PyPI package ships the compiled binary, so `pip install EchoVault-CLI` (or `pipx install EchoVault-CLI`) gives users the `echovault` command with no Rust toolchain.

1. Add a `## X.Y.Z` section to `CHANGELOG.md` (it becomes the release notes), bump `version` in `Cargo.toml`, and commit: `git commit -am "Bump version to X.Y.Z"` then `git push`.
2. Tag and push: `git tag vX.Y.Z && git push origin vX.Y.Z`.
3. The workflow checks the tag equals the `Cargo.toml` version, builds wheels (Linux x86_64/aarch64, macOS arm64/Intel, Windows) plus an sdist, uploads them to [PyPI](https://pypi.org/project/EchoVault-CLI/), and creates a GitHub release with the files and the changelog section as notes.

Publishing uses PyPI trusted publishing (no token stored). The trusted publisher on the PyPI project must point at owner `EchoVaultHQ`, repo `EchoVault-CLI`, workflow `publish.yml` (environment left blank). Update it under the project's Settings -> Publishing if the repo or workflow file is ever renamed.

CI (`ci.yml`) runs tests and a release build on Linux, macOS and Windows for every push to `main` and every PR. A failed publish can be re-run safely; already-uploaded files are skipped. PyPI never accepts the same version twice, so a fix needs a new version.

## License

[MIT](LICENSE.txt)
