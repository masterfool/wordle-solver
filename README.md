# Wordle Solver

An interactive [Wordle](https://www.nytimes.com/games/wordle/index.html) solver
that runs entirely in your browser via WebAssembly.

**Use it here: <https://masterfool.github.io/wordle-solver/>**

Enter the guesses you've played and the colors Wordle showed you, and the
solver suggests the next word that minimizes the expected number of guesses.

## How to use it

- **Type** the word you guessed, on the on-screen keyboard or your own;
  letters appear black by default.
- **Set the colors** to match Wordle's feedback: tap a tile to cycle it, or
  with a physical keyboard pick a tile with <kbd>←</kbd>/<kbd>→</kbd> and
  recolor it with <kbd>↑</kbd>/<kbd>↓</kbd>.
- **Press *Suggest*** (or <kbd>Tab</kbd>) to get a suggestion. It's added to
  the board with the colors the solver already knows are certain — after
  you play it in Wordle, recolor the rest to match the real feedback.
- **Clear** (or <kbd>Esc</kbd>) starts over.

The status line shows how many words are still possible.

## How it works

The solver assumes every word in the built-in answer list (see below) is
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

The optimal opening word is precomputed and embedded (see
`solver::FIRST_GUESS`), since that search takes minutes.

## Word list

`words.txt` is derived from the NYT WordleBot's current word list as tracked
by [wordletools](https://wordletools.azurewebsites.net/weightedbottles),
which also estimates how likely WordleBot considers each word as a solution.
The original 2,309-word Wordle list is both stale (NYT answers like KAZOO,
GUANO, and SNAFU were never in it) and unpruned (NYT has since removed
several words from rotation).

The kept words are those WordleBot weights at ≥36% — the weights are sharply
bimodal, so this keeps the plausible cluster and drops near-impossible
entries (mostly obscure words and past-tense forms) — plus a small manual
allow list, minus two manual deny lists: words the NYT is judged unlikely to
ever use as an answer, and words that clear the weight floor but read as too
obscure or derivative to be plausible.

Regenerate with `scripts/build-wordlist.ps1`. It re-fetches the weights, so
the list tracks WordleBot as the NYT revises it, and it prints any
historical answers the rules exclude — expect MOULT and HUMPH (pre-NYT-era
picks, deliberately excluded) plus whatever the deny lists hold.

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
takes several seconds (the result is already embedded as
`solver::FIRST_GUESS`).

Run the tests with `cargo test`.

## Deployment

Pushes to `main` trigger a GitHub Actions workflow
(`.github/workflows/deploy.yml`) that runs the tests, builds the WebAssembly
package, and publishes `web/` to GitHub Pages. One-time repository setup:
**Settings → Pages → Source: GitHub Actions**.
