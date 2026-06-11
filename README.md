# Wordle Solver

An interactive [Wordle](https://www.nytimes.com/games/wordle/index.html) solver
that runs entirely in your browser via WebAssembly.

**Use it here: <https://masterfool.github.io/wordle-solver/>**

Enter the guesses you've played and the colors Wordle showed you, and the
solver suggests the next word that minimizes the expected number of guesses.

## How to use it

- **Type** the word you guessed; letters appear black by default.
- **Set the colors** to match Wordle's feedback: click a tile, or cycle the
  most recent letter with <kbd>↑</kbd>/<kbd>↓</kbd>.
- **Press <kbd>Tab</kbd>** (or the *Suggest next guess* button) to get a
  suggestion. It's added to the board all black — after you play it in
  Wordle, recolor it to match the real feedback.
- **Clear** starts over.

The status line shows how many words are still possible.

## How it works

The solver assumes every word in the built-in answer list (2,309 words) is
equally likely, filters the list down to the words consistent with all
feedback so far, then picks the candidate that minimizes the expected number
of guesses to reach the answer. The search is exact (recursive over feedback
partitions, with iterative deepening and branch-and-bound pruning), not a
one-step entropy heuristic.

Two properties to be aware of:

- Only words that could still be the answer are considered as guesses
  ("hard mode" style) — it never plays an eliminated word purely for
  information.
- Ties between equally good guesses are broken randomly, so you may get
  different suggestions for the same board.

The optimal opening word ("scamp", 3.713 expected guesses) is precomputed
and embedded, since that search takes minutes.

## Running locally

Prerequisites: [Rust](https://rustup.rs/) and
[wasm-pack](https://github.com/wasm-bindgen/wasm-pack)
(`cargo install wasm-pack`, or download a release binary).

```sh
rustup target add wasm32-unknown-unknown
wasm-pack build --target web --out-dir web/pkg
```

Then serve the `web/` directory with any static file server and open
<http://localhost:8000/>:

```sh
python -m http.server 8000 -d web     # if you have Python
npx serve -l 8000 web                 # if you have Node
```

```powershell
.\scripts\serve.ps1                   # Windows, no dependencies
```

(A server is required — browsers won't load WebAssembly from `file://`.)

## Command-line interface

The same solver is usable from the terminal. Each argument is a guess you
played plus the coloring Wordle showed, written as five letters of
`g` (green), `y` (yellow), `b` (black):

```sh
cargo run --release -- crane:bygbb pilot:bbbyg
```

With no arguments it searches for the best opening word from scratch, which
takes a few minutes (the result is already embedded as
`solver::FIRST_GUESS`).

Run the tests with `cargo test`.

## Deployment

Pushes to `main` trigger a GitHub Actions workflow
(`.github/workflows/deploy.yml`) that runs the tests, builds the WebAssembly
package, and publishes `web/` to GitHub Pages. One-time repository setup:
**Settings → Pages → Source: GitHub Actions**.
