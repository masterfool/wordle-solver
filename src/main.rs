#![allow(non_snake_case)]

use std::fmt;
use std::fmt::{Display, Formatter};
use std::fs::File;
use std::io::{BufRead, BufReader};
use multimap::MultiMap;
use rand::seq::SliceRandom;

fn main() {

    let path = "words.txt";
    let file = File::open(path).unwrap();
    let reader = BufReader::new(file);
    let lines = reader.lines();


    let mut words = Vec::new();
    for line in lines {
        let word = line.unwrap();
        if word.len() > 0
        {
            words.push(word);
        }
    }
    let mut rng = rand::thread_rng();
    words.shuffle(&mut rng);

    let mut ids = Vec::new();
    for i in 0..words.len() {
        ids.push(i);
    }

    let mut colorings : Vec<Vec<WordColoring>> = Vec::new();
    for i in 0..words.len() {

        let mut colorings_for_i : Vec<WordColoring> = Vec::new();

        for j in 0..words.len() {
            colorings_for_i.push(WordColoring::guess_against(&words[i], &words[j]));
        }

        colorings.push(colorings_for_i);
    }

    // START - Modify this section to choose next best guess
    let first_guess = "align";
    let possible_second_guess = "xxxxx";
    let first_coloring = WordColoring::guess_against(first_guess, possible_second_guess);

    let mut remaining_words = Vec::new();
    for i in 0..words.len() {
        let coloring = WordColoring::guess_against(&first_guess, &words[i]);
        if first_coloring == coloring {
            remaining_words.push(i);
        }
    }
    ids = remaining_words;
    // END - Modify this section to choose next best guess

    let mut next = WordChoice { id: 99999, steps: 99999 };
    let mut max_depth = 2;
    while next.id == 99999 {
        let max_steps = max_depth * ids.len();
        next = next_word(&ids, &colorings, max_depth, max_steps);
        max_depth = max_depth + 1;
    }

    println!("{} {}", words[next.id], next.steps);
    println!("Done.")
}

fn next_word(ids : &Vec<usize>, colorings: &Vec<Vec<WordColoring>>, max_depth: usize, max_steps: usize) -> WordChoice {

    if ids.len() < 2 {
        return WordChoice { id: ids[0], steps: 1 };
    }

    if max_depth < 2 {
        return WordChoice { id: 99999, steps: max_steps + 1 };
    }

    if ids.len() < 3 {
        return WordChoice { id: ids[0], steps: 3};
    }

    let mut best_choice = WordChoice {id: 99999, steps: max_steps + 1 };
    for guess in ids {
        let words_by_coloring = partition_by_guess(ids, *guess, colorings);

        let mut steps: usize = ids.len();
        for (_coloring, words) in words_by_coloring.iter_all() {
            let choice = next_word(words, colorings, max_depth - 1, best_choice.steps);
            steps += choice.steps;

            if steps > best_choice.steps {
                break;
            }
        }

        if steps < best_choice.steps {
            best_choice = WordChoice {id: *guess, steps: steps};
        }


    }

    return best_choice;
}

fn partition_by_guess(word_ids: &Vec<usize>, guess: usize, colorings: &Vec<Vec<WordColoring>>) -> MultiMap<WordColoring, usize> {
    let mut words_by_coloring = MultiMap::new();
    for target in word_ids {
        words_by_coloring.insert(colorings[guess][*target], *target);
    }
    words_by_coloring
}

#[derive(Copy, Clone, Eq, Hash, PartialEq)]
struct WordColoring {
    bit_pairs: u32, // Five pairs of bits, high-order bit = correct place, low-order bit = correct letter
}

impl WordColoring {
    fn guess_against(guess: &str, target: &str) -> WordColoring {
        let mut letter_histogram: [i32; 26] = [0; 26];

        let guess_letters = Self::str_to_letter_indices(guess);
        let target_letters =  Self::str_to_letter_indices(target);

        for &letter in &target_letters {
            letter_histogram[letter] += 1;
        }

        let mut green = 0;
        for i in 0..5 {
            green *= 4;

            if guess_letters[i] == target_letters[i] {
                green += 2;
                letter_histogram[guess_letters[i]] -= 1;
            }
        }

        let mut yellow = 0;
        for i in 0..5 {
            yellow *= 4;

            if guess_letters[i] != target_letters[i] &&
                letter_histogram[guess_letters[i]] > 0 {
                yellow += 1;
                letter_histogram[guess_letters[i]] -= 1;
            }
        }

        WordColoring { bit_pairs : green + yellow }
    }

    fn str_to_letter_indices(string: &str) -> Vec<usize> {

        let mut letter_indices: Vec<usize> = Vec::new();

        for byte in string.as_bytes() {
            letter_indices.push((byte - b'a') as usize);
        }

        letter_indices
    }
}

impl Display for WordColoring {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {

        let mut x = self.bit_pairs;

        let mut chars : Vec<&str> = Vec::new();
        for _i in 0..5 {
            let val = x % 4;

            if val == 2 {
                chars.push("G");
            }
            else if val == 1 {
                chars.push("y");
            }
            else {
                chars.push("-");
            }

            x /= 4;
        }

        chars.reverse();

        let s : String = chars.into_iter().collect();
        write!(f, "{:?}", s)
    }
}

struct WordChoice {
    id: usize,
    steps: usize,
}


