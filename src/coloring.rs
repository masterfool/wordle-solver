use std::fmt::{self, Display, Formatter};
use std::str::FromStr;

/// The feedback Wordle gives for one guess: each of the five letters is
/// green (correct place), yellow (in the word, wrong place), or black.
///
/// Packed into a u32 as five 2-bit pairs, most significant pair first:
/// high bit = green, low bit = yellow.
#[derive(Copy, Clone, Eq, Hash, PartialEq, Debug)]
pub struct Coloring {
    bit_pairs: u32,
}

const GREEN: u32 = 2;
const YELLOW: u32 = 1;

impl Coloring {
    pub const ALL_GREEN: Coloring = Coloring {
        bit_pairs: 0b10_10_10_10_10,
    };

    /// The coloring Wordle would show for `guess` when the answer is `target`.
    ///
    /// Greens consume a letter from the target before yellows are awarded, so
    /// duplicate letters in the guess are colored at most as many times as
    /// they appear in the target. Both words must be five ASCII lowercase
    /// letters.
    pub fn of_guess(guess: &str, target: &str) -> Coloring {
        let guess = letter_indices(guess);
        let target = letter_indices(target);

        let mut remaining = [0i32; 26];
        for &letter in &target {
            remaining[letter] += 1;
        }

        let mut greens = 0;
        for i in 0..5 {
            greens *= 4;
            if guess[i] == target[i] {
                greens += GREEN;
                remaining[guess[i]] -= 1;
            }
        }

        let mut yellows = 0;
        for i in 0..5 {
            yellows *= 4;
            if guess[i] != target[i] && remaining[guess[i]] > 0 {
                yellows += YELLOW;
                remaining[guess[i]] -= 1;
            }
        }

        Coloring {
            bit_pairs: greens + yellows,
        }
    }

    /// One more than the largest value [`Coloring::index`] can return.
    pub(crate) const INDEX_COUNT: usize = 243;

    /// The coloring read as a five-digit base-3 number: a small integer unique
    /// to it, for compact storage and indexing arrays. All green is the highest.
    pub(crate) fn index(&self) -> u8 {
        self.pairs().iter().fold(0, |index, &pair| index * 3 + pair as u8)
    }

    pub fn is_all_green(&self) -> bool {
        *self == Self::ALL_GREEN
    }

    /// The five per-position values, leftmost letter first
    /// (black = 0 < yellow = 1 < green = 2).
    pub(crate) fn pairs(&self) -> [u32; 5] {
        let mut pairs = [0; 5];
        for (i, pair) in pairs.iter_mut().enumerate() {
            *pair = (self.bit_pairs >> (2 * (4 - i))) & 3;
        }
        pairs
    }

    pub(crate) fn from_pairs(pairs: [u32; 5]) -> Coloring {
        let mut bit_pairs = 0;
        for pair in pairs {
            debug_assert!(pair <= GREEN);
            bit_pairs = bit_pairs * 4 + pair;
        }
        Coloring { bit_pairs }
    }
}

fn letter_indices(word: &str) -> [usize; 5] {
    let bytes: [u8; 5] = word
        .as_bytes()
        .try_into()
        .unwrap_or_else(|_| panic!("word must be exactly 5 letters, got {word:?}"));
    bytes.map(|b| {
        assert!(b.is_ascii_lowercase(), "word must be ASCII lowercase, got {word:?}");
        (b - b'a') as usize
    })
}

/// Parses five letters of `g` (green), `y` (yellow), `b` (black), e.g. "gybbb".
impl FromStr for Coloring {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.chars().count() != 5 {
            return Err(format!("coloring must be exactly 5 letters, got {s:?}"));
        }

        let mut bit_pairs = 0;
        for c in s.chars() {
            bit_pairs *= 4;
            bit_pairs += match c.to_ascii_lowercase() {
                'g' => GREEN,
                'y' => YELLOW,
                'b' => 0,
                other => return Err(format!("invalid coloring letter {other:?} (use g/y/b)")),
            };
        }

        Ok(Coloring { bit_pairs })
    }
}

impl Display for Coloring {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        for i in (0..5).rev() {
            let c = match (self.bit_pairs >> (2 * i)) & 3 {
                GREEN => 'g',
                YELLOW => 'y',
                _ => 'b',
            };
            write!(f, "{c}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coloring(guess: &str, target: &str) -> String {
        Coloring::of_guess(guess, target).to_string()
    }

    #[test]
    fn exact_match_is_all_green() {
        assert_eq!(coloring("crane", "crane"), "ggggg");
        assert!(Coloring::of_guess("crane", "crane").is_all_green());
    }

    #[test]
    fn no_shared_letters_is_all_black() {
        assert_eq!(coloring("crane", "doubt"), "bbbbb");
    }

    #[test]
    fn yellow_for_misplaced_letters() {
        assert_eq!(coloring("notes", "stone"), "yyyyy");
    }

    #[test]
    fn duplicate_guess_letters_limited_by_target_count() {
        // "abide" has one e and one d: the first e in "speed" is yellow,
        // the second exhausts the count and goes black.
        assert_eq!(coloring("speed", "abide"), "bbyby");
    }

    #[test]
    fn greens_consume_before_yellows() {
        // Both e's in "tense" are matched by greens, so the leading e of
        // "eerie" gets no yellow.
        assert_eq!(coloring("eerie", "tense"), "bgbbg");
    }

    #[test]
    fn pairs_round_trip() {
        for s in ["ggggg", "bbbbb", "gybbg", "ybgyb"] {
            let c: Coloring = s.parse().unwrap();
            assert_eq!(Coloring::from_pairs(c.pairs()), c);
        }
        // Leftmost letter is pairs[0].
        let c: Coloring = "gbbbb".parse().unwrap();
        assert_eq!(c.pairs(), [2, 0, 0, 0, 0]);
    }

    #[test]
    fn parse_display_round_trip() {
        for s in ["ggggg", "bbbbb", "gybbg", "ybgyb"] {
            let c: Coloring = s.parse().unwrap();
            assert_eq!(c.to_string(), s);
        }
    }

    #[test]
    fn parse_is_case_insensitive() {
        let c: Coloring = "GyBbG".parse().unwrap();
        assert_eq!(c.to_string(), "gybbg");
    }

    #[test]
    fn parse_rejects_bad_input() {
        assert!("gybb".parse::<Coloring>().is_err());
        assert!("gybbbb".parse::<Coloring>().is_err());
        assert!("gxbbb".parse::<Coloring>().is_err());
    }

    #[test]
    fn parse_agrees_with_of_guess() {
        let parsed: Coloring = "bgbbg".parse().unwrap();
        assert_eq!(parsed, Coloring::of_guess("eerie", "tense"));
    }
}
