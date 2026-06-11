//! WebAssembly bindings. Clues cross the JS boundary as a single
//! whitespace-separated string of WORD:COLORING pairs, e.g.
//! "crane:bygbb pilot:bbbyg".

use wasm_bindgen::prelude::*;

use crate::solver::{baseline_coloring, best_guess, filter_candidates, Clue};
use crate::words::word_list;

#[wasm_bindgen]
pub struct Suggestion {
    word: String,
    coloring: String,
    expected_guesses: f64,
    candidates: usize,
}

#[wasm_bindgen]
impl Suggestion {
    #[wasm_bindgen(getter)]
    pub fn word(&self) -> String {
        self.word.clone()
    }

    /// The weakest feedback each letter could still receive ("g"/"y"/"b" per
    /// position) — the natural starting colors for the suggested row.
    #[wasm_bindgen(getter)]
    pub fn coloring(&self) -> String {
        self.coloring.clone()
    }

    #[wasm_bindgen(getter = expectedGuesses)]
    pub fn expected_guesses(&self) -> f64 {
        self.expected_guesses
    }

    #[wasm_bindgen(getter)]
    pub fn candidates(&self) -> usize {
        self.candidates
    }
}

/// The best next guess given the clues so far, or an error if the clues are
/// malformed or no word matches them.
#[wasm_bindgen]
pub fn suggest(clues: &str) -> Result<Suggestion, JsError> {
    let clues = parse_clues(clues)?;
    let words = word_list();
    let candidates = filter_candidates(&words, &clues);

    let suggestion =
        best_guess(&candidates).ok_or_else(|| JsError::new("no words match the given clues"))?;

    Ok(Suggestion {
        expected_guesses: suggestion.expected_guesses(),
        coloring: baseline_coloring(&suggestion.word, &candidates).to_string(),
        word: suggestion.word,
        candidates: suggestion.candidates,
    })
}

/// The precomputed best opening word for an empty board.
#[wasm_bindgen(js_name = firstGuess)]
pub fn first_guess() -> String {
    crate::solver::FIRST_GUESS.to_string()
}

/// How many words remain consistent with the clues so far.
#[wasm_bindgen(js_name = remainingCount)]
pub fn remaining_count(clues: &str) -> Result<usize, JsError> {
    let clues = parse_clues(clues)?;
    Ok(filter_candidates(&word_list(), &clues).len())
}

fn parse_clues(clues: &str) -> Result<Vec<Clue>, JsError> {
    clues
        .split_whitespace()
        .map(|pair| pair.parse().map_err(|e: String| JsError::new(&e)))
        .collect()
}
