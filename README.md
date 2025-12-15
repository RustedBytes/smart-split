# smart-split

Smart horizontal splitter for tall screenshots. It chases natural whitespace near ideal cut points so the resulting slices stay readable and evenly sized.

<img src="screenshot.png" alt="Example split" height="400"/>

## Install
- Requires Rust (stable) and Cargo.
- From the repo root:
  - `cargo install --path .` to put `smart-split` on your PATH, or
  - `cargo build --release` and run `target/release/smart-split`.

## Quick use
```
smart-split --input screenshot.png --parts 6
```
- Inputs: png / jpg / jpeg / webp.
- Outputs land in `out/` by default as `<name>_part_01_of_06.png` (use `--out-dir` or `--format` to change).
- If the smart search cannot find valid cuts, it automatically falls back to even splits; `--dumb` forces even splits from the start.

## CLI options (most common first)
- `-i, --input <FILE>`: source image.
- `-p, --parts <N>`: how many slices to create.
- `-o, --out-dir <DIR>`: where to write slices (default `out/`).
- `--overlap <PX>`: duplicate rows above/below each slice for reading continuity (default 0).
- `--window <PX>`: search range above/below each ideal cut for whitespace (default 220).
- `--threshold <0-255>`: brightness threshold for detecting ink; higher = more aggressive ink detection (default 242).
- `--min-part-height <PX>`: guardrail against tiny slices (default 200).
- `--candidates <N>`: candidate cut lines kept per split point; higher is slower but can be smarter (default 50).
- `--alpha <F32>` / `--beta <F32>`: weights for equal heights vs. whitespace preference (defaults 1.0 / 6.0).
- `--format <png|jpg|webp>`: force output format (defaults to input extension or png).
- `--dumb`: disable smart search and split evenly.

## Recipes
- Balanced splits with overlap for chats: `smart-split -i chat.png -p 5 --beta 8 --overlap 24`
- Make whitespace wins more likely: lower `--threshold` (e.g., 235) or raise `--beta`.
- Constrain tiny cuts: raise `--min-part-height` or lower `--parts`.

## How it works
- Scores each row for "ink" by sampling pixels and smoothing the result.
- Around each ideal cut line, keeps the best whitespace candidates.
- Runs dynamic programming to pick cuts that balance equal heights (`alpha`) with whitespace preference (`beta`).
- Ensures segments respect `--min-part-height`; otherwise falls back to even slices.

## Development
- Run locally: `cargo run -- --input screenshot.png --parts 6`
- Lint/tests: none yet; image-based snapshot tests would be a good addition if you tweak the algorithm.
