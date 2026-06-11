//! A Wordle solver: suggests the guess that minimizes the expected number of
//! guesses to reach the answer, assuming every remaining candidate is equally
//! likely and considering only remaining candidates as guesses.

pub mod coloring;
pub mod solver;
pub mod words;

pub use coloring::Coloring;
pub use solver::{best_guess, filter_candidates, Clue, Suggestion};
