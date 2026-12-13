# Lineage Below

**Play it in the browser: https://nojsun.github.io/dungeon/**

A choice-driven dungeon roguelite about a family, not a hero. Every life is one random character
from the village of Glutbach; every death passes one generation, and the dungeon remembers what
your bloodline did to it.

Written in Rust with [macroquad](https://github.com/not-fl3/macroquad). Low-poly 3D, rendered at a
low resolution through a dithered pixel-art filter. Made to run on low-end phones and PCs:
the web build is a single ~0.85 MB WASM file, there are no textures or audio files (music and
sound effects are synthesised live at 22 kHz), and the whole scene is a handful of draw calls.

Plays in English and Spanish (toggle on the title screen).

## Play

- **Tap / click** a choice, or press **1-5**.
- **I** opens the pack, **N** the family map, **P** the party, **Esc** closes overlays.
- Rename your dynasty (Home → Property) and name weapons or armour (Pack → Name). On phones, tap the name box to bring up the keyboard.
- The speaker button (or **M**) cycles music and effects, effects only, and mute.
- Works in portrait (phones) and landscape.

The game saves after every decision (browser `localStorage` on the web, a JSON file in your
user data folder on desktop).

## Build

Native (Windows / macOS / Linux):

```sh
cargo run --release
```

On Linux, native audio needs the ALSA headers (`sudo apt install libasound2-dev`).

Web (itch.io HTML5):

```sh
rustup target add wasm32-unknown-unknown
./build_web.sh          # -> dist/web/ and dist/lineage-below-web.zip
```

Upload `dist/lineage-below-web.zip` to itch.io as an HTML5 game ("This file will be played in
the browser"). Optional: install `wasm-opt` (binaryen) first for a smaller WASM.

Every push to `main` rebuilds the web version and publishes it to GitHub Pages through `.github/workflows/pages.yml`.

To try it locally: `python3 -m http.server -d dist/web 8000` and open http://localhost:8000.

To hear every mood and effect while tuning: `cargo test --release preview -- --ignored` writes
`lineage_below_preview.wav` to the temp folder.

Tests (a 36k-decision random playthrough in both languages, plus a save round trip):

```sh
cargo test --release
```

## Layout

| File | What it holds |
| --- | --- |
| `src/data.rs` | Items, enemies and their attacks, biomes, traits, world events, names |
| `src/state.rs` | The persistent world (resources, ancestors, events, estate) and the save format |
| `src/game.rs` | Card flow, hunger, aging hooks, death and generations, market, combat |
| `src/rooms.rs` | Every dungeon room and its choices |
| `src/estate.rs` | Years, old age, home, businesses, marriage, children, heirs |
| `src/party.rs` | Companions: hiring family, wages, fighting beside you, realm party gates |
| `src/render.rs` | Procedural low-poly meshes, lighting shader, pixel filter |
| `src/ui.rs` | Parchment-and-wood HUD, cards and overlays (drawn procedurally) |
| `src/audio.rs`, `web/lb_audio.js` | Synthesised sound effects and generative music, WebAudio / native output |
| `src/i18n.rs` | English / Spanish strings |
| `src/storage.rs`, `web/lb_storage.js` | Save storage (file / localStorage) |

See [DESIGN.md](DESIGN.md) for the game design.

## Credits

- Font: [Pixelify Sans](https://github.com/eifetx/Pixelify-Sans) by Stefie Justprince, SIL Open
  Font License 1.1 (`assets/fonts/OFL.txt`), subset to Latin characters.
- Everything else (models, UI, text) is procedural / original.
