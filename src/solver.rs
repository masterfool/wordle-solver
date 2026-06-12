use std::collections::HashMap;
use std::str::FromStr;

use rand::seq::SliceRandom;

use crate::coloring::Coloring;

/// The word the solver picks on an empty board, precomputed by running the
/// CLI with no arguments (a multi-minute search) so the web app can answer
/// instantly. Expected guesses: 3.669. Ties break randomly, so regenerating
/// may legitimately produce a different word with the same total.
pub const FIRST_GUESS: &str = "place";

/// One completed guess and the coloring Wordle showed for it.
#[derive(Clone, Debug)]
pub struct Clue {
    pub word: String,
    pub coloring: Coloring,
}

/// Parses "word:coloring", e.g. "crane:bygbb".
impl FromStr for Clue {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (word, coloring) = s
            .split_once(':')
            .ok_or_else(|| format!("expected WORD:COLORING (e.g. crane:bygbb), got {s:?}"))?;

        let word = word.to_ascii_lowercase();
        if word.len() != 5 || !word.bytes().all(|b| b.is_ascii_lowercase()) {
            return Err(format!("guess must be 5 letters a-z, got {word:?}"));
        }

        Ok(Clue {
            word,
            coloring: coloring.parse()?,
        })
    }
}

/// The words still consistent with every clue seen so far.
pub fn filter_candidates<'a>(words: &[&'a str], clues: &[Clue]) -> Vec<&'a str> {
    words
        .iter()
        .copied()
        .filter(|target| {
            clues
                .iter()
                .all(|clue| Coloring::of_guess(&clue.word, target) == clue.coloring)
        })
        .collect()
}

/// The weakest feedback each letter of `guess` could still receive: a
/// position is black if any candidate would color it black, else yellow if
/// any would color it yellow, else green (every candidate forces it). Used to
/// pre-color a suggested word with what is already known.
pub fn baseline_coloring(guess: &str, candidates: &[&str]) -> Coloring {
    let weakest = candidates
        .iter()
        .map(|target| Coloring::of_guess(guess, target).pairs())
        .reduce(|mut weakest, pairs| {
            for i in 0..5 {
                weakest[i] = weakest[i].min(pairs[i]);
            }
            weakest
        })
        .unwrap_or_default();
    Coloring::from_pairs(weakest)
}

/// The solver's recommended next guess.
#[derive(Clone, Debug)]
pub struct Suggestion {
    pub word: String,
    /// Guesses needed to reach every candidate, summed over all candidates
    /// (each assumed equally likely to be the answer).
    pub total_guesses: usize,
    pub candidates: usize,
}

impl Suggestion {
    pub fn expected_guesses(&self) -> f64 {
        self.total_guesses as f64 / self.candidates as f64
    }
}

/// The candidate that minimizes the expected number of guesses to reach the
/// answer, assuming each candidate is equally likely. Only remaining
/// candidates are considered as guesses ("hard mode" style). Ties are broken
/// randomly.
pub fn best_guess(candidates: &[&str]) -> Option<Suggestion> {
    let mut shuffled = candidates.to_vec();
    shuffled.shuffle(&mut rand::thread_rng());
    best_guess_in_order(&shuffled)
}

/// Like [`best_guess`], but ties are broken by list order (first wins).
pub fn best_guess_in_order(candidates: &[&str]) -> Option<Suggestion> {
    if candidates.is_empty() {
        return None;
    }

    let matrix = ColoringMatrix::new(candidates);
    let ids: Vec<usize> = (0..candidates.len()).collect();

    // Iterative deepening: retry with a larger depth and step budget until
    // the search finds a strategy within bounds.
    let mut max_depth = 2;
    loop {
        let max_steps = max_depth * ids.len();
        if let Some(choice) = search_top(&ids, &matrix, max_depth, max_steps) {
            return Some(Suggestion {
                word: candidates[choice.id].to_string(),
                total_guesses: choice.steps,
                candidates: candidates.len(),
            });
        }
        max_depth += 1;
    }
}

struct Choice {
    id: usize,
    steps: usize,
}

/// The top-level search: like [`search`], but spreads the outermost loop over
/// guesses across all cores. Only the first level is parallelized — each
/// top-level guess is already a large independent unit of work — and the
/// branch-and-bound budget is shared through an atomic so threads still prune
/// against the best total found anywhere. Returns the same word as the
/// sequential search (the first candidate in list order with the minimal
/// total); the shared bound only affects how much work pruning skips.
#[cfg(not(target_arch = "wasm32"))]
fn search_top(ids: &[usize], matrix: &ColoringMatrix, max_depth: usize, max_steps: usize) -> Option<Choice> {
    use rayon::prelude::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    if ids.len() <= 2 || max_depth < 2 {
        return search(ids, matrix, max_depth, max_steps);
    }

    let best_steps = AtomicUsize::new(max_steps + 1);
    let totals: Vec<Option<usize>> = ids
        .par_iter()
        .map(|&guess| {
            let bound = best_steps.load(Ordering::Relaxed);
            let steps = evaluate_guess(guess, ids, matrix, max_depth, bound)?;
            best_steps.fetch_min(steps, Ordering::Relaxed);
            Some(steps)
        })
        .collect();

    ids.iter()
        .zip(totals)
        .filter_map(|(&id, steps)| steps.map(|steps| Choice { id, steps }))
        .fold(None, |best: Option<Choice>, choice| {
            match best {
                Some(best) if best.steps <= choice.steps => Some(best),
                _ => Some(choice),
            }
        })
        .filter(|best| best.steps <= max_steps)
}

#[cfg(target_arch = "wasm32")]
fn search_top(ids: &[usize], matrix: &ColoringMatrix, max_depth: usize, max_steps: usize) -> Option<Choice> {
    search(ids, matrix, max_depth, max_steps)
}

/// Finds the guess among `ids` minimizing the total guesses to reach every
/// word in `ids`, or `None` if no strategy stays within `max_steps` total
/// steps and `max_depth` further guesses.
fn search(ids: &[usize], matrix: &ColoringMatrix, max_depth: usize, max_steps: usize) -> Option<Choice> {
    if ids.len() == 1 {
        return Some(Choice { id: ids[0], steps: 1 });
    }

    if max_depth < 2 {
        return None;
    }

    if ids.len() == 2 {
        // Guess either word: 1 if right, 2 if wrong = 3 total.
        return Some(Choice { id: ids[0], steps: 3 });
    }

    let mut best: Option<Choice> = None;
    let mut best_steps = max_steps + 1;

    for &guess in ids {
        if let Some(steps) = evaluate_guess(guess, ids, matrix, max_depth, best_steps) {
            if steps < best_steps {
                best = Some(Choice { id: guess, steps });
                best_steps = steps;
            }
        }
    }

    best
}

/// Total guesses to reach every word in `ids` when `guess` is played first,
/// or `None` if that total exceeds `bound` (or no strategy fits within
/// `max_depth` further guesses) — the branch-and-bound prune.
fn evaluate_guess(
    guess: usize,
    ids: &[usize],
    matrix: &ColoringMatrix,
    max_depth: usize,
    bound: usize,
) -> Option<usize> {
    // Every candidate costs one step for this guess.
    let mut steps = ids.len();

    for (coloring, group) in partition_by_guess(ids, guess, matrix) {
        // The all-green group is the guess itself, already solved.
        if coloring.is_all_green() {
            continue;
        }

        steps += search(&group, matrix, max_depth - 1, bound)?.steps;
        if steps > bound {
            return None;
        }
    }

    Some(steps)
}

/// Groups the candidates by the coloring they would produce if `guess` were
/// played against them. Words in the same group are indistinguishable to
/// that guess.
fn partition_by_guess(
    ids: &[usize],
    guess: usize,
    matrix: &ColoringMatrix,
) -> HashMap<Coloring, Vec<usize>> {
    let mut groups: HashMap<Coloring, Vec<usize>> = HashMap::new();
    for &target in ids {
        groups.entry(matrix.get(guess, target)).or_default().push(target);
    }
    groups
}

/// Colorings for every (guess, target) pair of the current candidates,
/// precomputed because the search revisits them heavily.
struct ColoringMatrix {
    n: usize,
    data: Vec<Coloring>,
}

impl ColoringMatrix {
    fn new(words: &[&str]) -> ColoringMatrix {
        let n = words.len();
        let mut data = Vec::with_capacity(n * n);
        for guess in words {
            for target in words {
                data.push(Coloring::of_guess(guess, target));
            }
        }
        ColoringMatrix { n, data }
    }

    fn get(&self, guess: usize, target: usize) -> Coloring {
        self.data[guess * self.n + target]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clue_parses_word_and_coloring() {
        let clue: Clue = "Crane:byGbb".parse().unwrap();
        assert_eq!(clue.word, "crane");
        assert_eq!(clue.coloring.to_string(), "bygbb");
    }

    #[test]
    fn clue_rejects_bad_input() {
        assert!("crane".parse::<Clue>().is_err());
        assert!("cranes:bbbbb".parse::<Clue>().is_err());
        assert!("crane:bbxbb".parse::<Clue>().is_err());
    }

    #[test]
    fn filter_keeps_only_consistent_words() {
        let words = vec!["cigar", "rebut", "sissy", "humph"];
        let clue = Clue {
            word: "rebut".to_string(),
            coloring: Coloring::of_guess("rebut", "sissy"),
        };
        let remaining = filter_candidates(&words, &[clue]);
        assert!(remaining.contains(&"sissy"));
        // "rebut" itself colors all green against "rebut", which differs.
        assert!(!remaining.contains(&"rebut"));
    }

    #[test]
    fn filter_with_no_clues_keeps_everything() {
        let words = vec!["cigar", "rebut"];
        assert_eq!(filter_candidates(&words, &[]).len(), 2);
    }

    #[test]
    fn single_candidate_takes_one_guess() {
        let s = best_guess_in_order(&["crane"]).unwrap();
        assert_eq!(s.word, "crane");
        assert_eq!(s.total_guesses, 1);
    }

    #[test]
    fn two_candidates_take_three_total_guesses() {
        let s = best_guess_in_order(&["abcde", "abcdf"]).unwrap();
        assert_eq!(s.word, "abcde");
        assert_eq!(s.total_guesses, 3);
    }

    #[test]
    fn prefers_the_guess_that_distinguishes_all_words() {
        // "batty"/"patty"/"tatty" cannot tell each other apart (the guessed
        // first letter is absent from both other words), but "pbzzz" splits
        // all four candidates into singletons: 4 first guesses + 3 solved on
        // the second guess = 7 total. Any other guess needs 8.
        let s = best_guess_in_order(&["batty", "patty", "tatty", "pbzzz"]).unwrap();
        assert_eq!(s.word, "pbzzz");
        assert_eq!(s.total_guesses, 7);
        assert_eq!(s.expected_guesses(), 1.75);
    }

    #[test]
    fn baseline_coloring_forces_green_for_lone_candidate() {
        assert_eq!(baseline_coloring("crane", &["crane"]).to_string(), "ggggg");
    }

    #[test]
    fn baseline_coloring_prefers_black_over_green() {
        // Position 1 is black against "shock", so it shows black even though
        // "stock" itself would make it green.
        assert_eq!(
            baseline_coloring("stock", &["stock", "shock"]).to_string(),
            "gbggg"
        );
    }

    #[test]
    fn baseline_coloring_yields_yellow_when_never_black_or_green() {
        // The a is in every candidate (never black) but never at position 0.
        assert_eq!(
            baseline_coloring("axxxx", &["zazzz", "zzazz"]).to_string(),
            "ybbbb"
        );
    }

    #[test]
    fn first_guess_is_a_real_candidate() {
        assert!(crate::words::word_list().contains(&FIRST_GUESS));
    }

    #[test]
    fn empty_candidates_yield_none() {
        assert!(best_guess(&[]).is_none());
    }

    #[test]
    fn best_guess_solves_a_real_filtered_game() {
        let words = crate::words::word_list();
        let clue: Clue = "align:bbbyy".parse().unwrap();
        let remaining = filter_candidates(&words, &[clue]);
        assert!(!remaining.is_empty());
        let s = best_guess(&remaining).unwrap();
        assert!(remaining.contains(&s.word.as_str()));
        assert!(s.expected_guesses() >= 1.0);
    }
}
