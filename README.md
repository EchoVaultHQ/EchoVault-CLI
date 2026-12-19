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

Releases are automated (`.github/workflows/release.yml`). The PyPI package ships the compiled binary, so `pip install EchoVault-CLI` (or `pipx install EchoVault-CLI`) gives users the `echovault` command with no Rust toolchain.

1. Bump `version` in `Cargo.toml` and commit: `git commit -am "Bump version to X.Y.Z"` then `git push`.
2. Tag and push: `git tag vX.Y.Z && git push origin vX.Y.Z`.
3. The workflow checks the tag equals the `Cargo.toml` version, builds wheels (Linux x86_64/aarch64, macOS arm64/Intel, Windows) plus an sdist, uploads them to [PyPI](https://pypi.org/project/EchoVault-CLI/), and creates a GitHub release with the files and generated notes.

One-time setup:
- PyPI: project **EchoVault-CLI** -> Settings -> Publishing -> add a trusted publisher: owner `EchoVaultHQ`, repo `EchoVault-CLI`, workflow `release.yml`, environment `pypi`.
- GitHub: repo Settings -> Environments -> create `pypi` (optionally require your approval before publishing).

CI (`ci.yml`) runs tests and a release build on Linux, macOS and Windows for every push to `main` and every PR. A failed publish can be re-run safely; already-uploaded files are skipped. PyPI never accepts the same version twice, so a fix needs a new version.

## License

[MIT](LICENSE.txt)
