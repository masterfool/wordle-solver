use std::str::FromStr;

use rand::seq::SliceRandom;

use crate::coloring::Coloring;

/// The word the solver picks on an empty board, precomputed by running the
/// CLI with no arguments (a search of several seconds) so the web app can answer
/// instantly. Expected guesses: 3.653. Ties break randomly, so regenerating
/// may legitimately produce a different word with the same total.
pub const FIRST_GUESS: &str = "plate";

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
/// against the best total found anywhere. Guesses are handed out most
/// promising first, so that budget gets tight early. Returns the first
/// candidate in list order with the minimal total; neither the evaluation
/// order nor the shared bound affects which word that is.
#[cfg(not(target_arch = "wasm32"))]
fn search_top(ids: &[usize], matrix: &ColoringMatrix, max_depth: usize, max_steps: usize) -> Option<Choice> {
    use rayon::prelude::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    if ids.len() <= 2 || max_depth < 2 {
        return search(ids, matrix, max_depth, max_steps);
    }

    let best_steps = AtomicUsize::new(max_steps);
    // par_bridge rather than par_iter: it hands guesses out in ranked order,
    // where par_iter would start each thread in a different part of the list.
    ranked_guesses(ids, matrix)
        .into_iter()
        .par_bridge()
        .filter_map(|(_, guess)| {
            let bound = best_steps.load(Ordering::Relaxed);
            let steps = evaluate_guess(guess, ids, matrix, max_depth, bound)?;
            best_steps.fetch_min(steps, Ordering::Relaxed);
            Some(Choice { id: guess, steps })
        })
        .min_by_key(|choice| (choice.steps, choice.id))
}

#[cfg(target_arch = "wasm32")]
fn search_top(ids: &[usize], matrix: &ColoringMatrix, max_depth: usize, max_steps: usize) -> Option<Choice> {
    search(ids, matrix, max_depth, max_steps)
}

/// Finds the guess among `ids` minimizing the total guesses to reach every
/// word in `ids`, or `None` if no strategy stays within `max_steps` total
/// steps and `max_depth` further guesses.
fn search(ids: &[usize], matrix: &ColoringMatrix, max_depth: usize, max_steps: usize) -> Option<Choice> {
    if min_steps(ids.len()) > max_steps {
        return None;
    }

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

    if max_depth == 2 {
        // The next guess must be the last wrong one, so it has to tell every
        // candidate apart.
        return ids
            .iter()
            .find(|&&guess| separates_all(guess, ids, matrix))
            .map(|&id| Choice { id, steps: min_steps(ids.len()) });
    }

    let mut best: Option<Choice> = None;
    let mut bound = max_steps;

    for (lower_bound, guess) in ranked_guesses(ids, matrix) {
        if lower_bound > bound {
            // Ranked by lower bound, so no later guess can do better.
            break;
        }
        if let Some(steps) = evaluate_guess(guess, ids, matrix, max_depth, bound) {
            best = Some(Choice { id: guess, steps });
            // From here on only a strict improvement is interesting.
            bound = steps - 1;
        }
    }

    best
}

/// The fewest total guesses that could possibly reach `n` candidates: one
/// for the word guessed first, two for each of the others.
fn min_steps(n: usize) -> usize {
    2 * n - 1
}

/// The set of colorings seen so far while playing one guess.
#[derive(Default)]
struct ColoringSet([u64; Coloring::INDEX_COUNT.div_ceil(64)]);

impl ColoringSet {
    /// Adds a coloring index, returning whether it was new.
    fn insert(&mut self, index: u8) -> bool {
        let word = &mut self.0[usize::from(index / 64)];
        let bit = 1 << (index % 64);
        let is_new = *word & bit == 0;
        *word |= bit;
        is_new
    }
}

/// Whether `guess` gives a different coloring for every word in `ids`.
fn separates_all(guess: usize, ids: &[usize], matrix: &ColoringMatrix) -> bool {
    let row = matrix.row(guess);
    let mut seen = ColoringSet::default();
    ids.iter().all(|&target| seen.insert(row[target]))
}

/// Every guess in `ids` with a lower bound on its total, lowest (most
/// promising) first. The bound assumes [`min_steps`] for each group the
/// guess leaves, so it depends only on how many groups there are.
fn ranked_guesses(ids: &[usize], matrix: &ColoringMatrix) -> Vec<(usize, usize)> {
    let mut ranked: Vec<(usize, usize)> = ids
        .iter()
        .map(|&guess| {
            let row = matrix.row(guess);
            let mut seen = ColoringSet::default();
            let groups = ids.iter().filter(|&&target| seen.insert(row[target])).count();
            // ids.len() for this guess, plus 2 * size - 1 for each group
            // other than the all-green one.
            (ids.len() + 2 * (ids.len() - 1) - (groups - 1), guess)
        })
        .collect();
    ranked.sort_unstable();
    ranked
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
    let mut groups = partition_by_guess(ids, guess, matrix);
    // Small groups are cheap to search, and one that can't be solved within
    // max_depth rules the guess out before any time goes into the big ones.
    groups.sort_by_key(|group| group.len());

    // Every candidate costs one step for this guess. Groups not yet searched
    // count at their lower bound; each search replaces it with the real cost.
    let mut steps = ids.len() + groups.iter().map(|group| min_steps(group.len())).sum::<usize>();
    if steps > bound {
        return None;
    }

    for group in &groups {
        let others = steps - min_steps(group.len());
        steps = others + search(group, matrix, max_depth - 1, bound - others)?.steps;
    }

    Some(steps)
}

/// Groups the candidates by the coloring they would produce if `guess` were
/// played against them. Words in the same group are indistinguishable to
/// that guess. The all-green group, `guess` itself, is left out: it is
/// already solved.
fn partition_by_guess(ids: &[usize], guess: usize, matrix: &ColoringMatrix) -> Vec<Vec<usize>> {
    let row = matrix.row(guess);
    let mut slots = [u8::MAX; Coloring::INDEX_COUNT];
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for &target in ids {
        if target == guess {
            continue;
        }
        let slot = &mut slots[usize::from(row[target])];
        if *slot == u8::MAX {
            *slot = groups.len() as u8;
            groups.push(Vec::new());
        }
        groups[usize::from(*slot)].push(target);
    }
    groups
}

/// Coloring indexes for every (guess, target) pair of the current candidates,
/// precomputed because the search revisits them heavily.
struct ColoringMatrix {
    n: usize,
    data: Vec<u8>,
}

impl ColoringMatrix {
    fn new(words: &[&str]) -> ColoringMatrix {
        let n = words.len();
        let mut data = Vec::with_capacity(n * n);
        for guess in words {
            for target in words {
                data.push(Coloring::of_guess(guess, target).index());
            }
        }
        ColoringMatrix { n, data }
    }

    /// The coloring index of every target when `guess` is played.
    fn row(&self, guess: usize) -> &[u8] {
        &self.data[guess * self.n..][..self.n]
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
