# Volcano

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust: stable](https://img.shields.io/badge/rust-stable-b7410e.svg?logo=rust&logoColor=white)](rust-toolchain.toml)
[![WebAssembly](https://img.shields.io/badge/WebAssembly-client-654ff0.svg?logo=webassembly&logoColor=white)](crates/client)
[![WebGL 2](https://img.shields.io/badge/WebGL-2-990000.svg?logo=webgl&logoColor=white)](crates/client/src/gl.rs)
[![Languages: English, French](https://img.shields.io/badge/languages-EN%20%7C%20FR-2f6df6.svg)](#languages)

An original board game for 2 to 4 players, in the browser, over a local network.
An archipelago, a volcano, and clans trading bamboo, pearl, coral, taro and obsidian.

Everything is written in Rust: the rules, the server, and the 3D client compiled to Wasm.

![A game in progress: the archipelago in the centre, the clans on the left, the dice rolls and the log on the right](docs/screenshot.jpg)

## Play

You need Rust installed through [rustup](https://rustup.rs). In this folder:

```sh
cargo xtask run
```

The first build downloads the libraries and takes a few minutes. Then open `http://localhost:8080`.
The other computers open the address shown in the terminal, then enter the table code.

- macOS may ask you to allow incoming connections: accept, otherwise the others won't see the game.
- Port already in use: `cargo xtask run --port 9000`.
- To keep a single file: `cargo xtask build` produces `target/release/volcano`, which also contains the site.

Mouse: drag to orbit the board, scroll to zoom, hover over a card to animate it.

The right-hand panel folds away to make more room for the board. "Log" shows or hides the game feed and the
messages there, "Rolls" the distribution of the dice rolls. These choices are remembered from one game to the next.

## Languages

The game is available in English and French. It starts in the first of the browser's preferred languages that it
supports, and in English if there is none. The button on the home screen or in the right-hand panel switches
language at any time, and the choice is remembered. Players at the same table can each use their own language.

The terminal output follows the system locale (`LC_ALL`, `LC_MESSAGES`, `LANG`) in the same way.

## Why cheating isn't possible

- The server rolls the dice, shuffles the omens and validates every move. The browser only makes suggestions.
- Each player receives their own view: the others' hands, the draw pile and future randomness are never sent to them.
- A seat is tied to a secret token. Reloading the page finds it again, and another player cannot take it.

The server runs on one computer: the person who holds it is the one who has to be trustworthy.

## Architecture

| Crate | Role |
|---|---|
| `domain` | The rules. No dependencies, no input/output, deterministic randomness. |
| `bot` | The opponent. It only receives the view from its own seat. |
| `application` | Tables, reconnection, bot pacing. Takes messages and the time, returns messages. |
| `server` | Network adapter (axum, WebSocket). Embeds the site. |
| `client` | Browser adapter (WebGL 2, interface, texts in both languages). In solo play, it runs `application` locally. |
| `xtask` | Build: Wasm first, then the server. |

`domain`, `bot` and `application` are compiled both natively and to Wasm.

```sh
cargo test                                                   # rules, secrets, reconnection, simulated games
cargo test --release -p bot -- --nocapture                   # balance over 4,500 games
```

To tune the game, the costs and thresholds are at the top of `crates/domain/src/game.rs`. The archipelago changes
with every game: three identical arms around the centre, then the volcano on one of the hexagons. The rules that
discard unplayable shapes (span, dangling islets, spots touching three islets, neighbours of the volcano) are at
the top of `topology.rs`. Run the simulation again afterwards to check the balance.

## Licences

Code: MIT. Bricolage Grotesque font: SIL Open Font License (see `web/bricolage-LICENSE.txt`).
