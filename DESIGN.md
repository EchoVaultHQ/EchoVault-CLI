# EchoVault CLI: design

Terminal translation of the desktop app's [DESIGN.md](https://github.com/ACS-lessgo/EchoVault/blob/main/DESIGN.md), "The Hi-Fi Listening Room". Tokens live at the top of `src/ui.rs`.

| Token | Value | Use |
|---|---|---|
| canvas | `#000000` | gutters, whole frame |
| chassis | `#0a0a0a` | module fill |
| mid / raised | `#141414` / `#1a1a1a` | chips, search, selected row |
| text | `#ededed` | titles, focus, primary button, progress fill |
| muted / dim | `#a0a0a0` / `#828282` | artist, labels, times (4.5:1 or better on black) |
| hairline | `#333333` | borders, empty track |
| meter green | `#3fb67a` | lossless badge, playing marker, meter low |
| amber / coral | `#e5b84a` / `#e5594a` | meter hot / peak; amber also for toasts |

Rules carried over:
- Monochrome by default. Colour is reserved for real signal: lossless/format facts, the level meter (peak of the audio actually decoded, on a 40 dB window), the playing marker.
- Modules are rounded hairline boxes separated by a one-cell gutter.
- Pills: selected is white fill with black text; idle is `#141414` fill with muted text. Play/pause is the white primary pill.
- Lowercase section labels, as in the app's library view. The serif display face has no terminal equivalent, so hierarchy comes from weight and brightness.
- Honest about fidelity: nothing is labelled lossless unless the container is.
- Responsive: below 96 columns the side panel drops; below 86 the level/volume cluster drops; cover and library stats give way to track facts as height shrinks.
