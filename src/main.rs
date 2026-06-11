use std::process::exit;

use wordle_solver::{best_guess, filter_candidates, words, Clue};

const USAGE: &str = "\
Usage: wordle-solver [GUESS:COLORING ...]

Each argument is a guess you have played and the coloring Wordle showed,
as five letters of g (green), y (yellow), b (black/gray).

  Example: wordle-solver crane:bygbb pilot:bbbyg

With no arguments, searches for the best opening word (slow).";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return;
    }

    let clues: Vec<Clue> = match args.iter().map(|a| a.parse()).collect() {
        Ok(clues) => clues,
        Err(message) => {
            eprintln!("Error: {message}\n\n{USAGE}");
            exit(2);
        }
    };

    let words = words::word_list();
    let candidates = filter_candidates(&words, &clues);

    match candidates.len() {
        0 => {
            eprintln!("No words match the given clues.");
            exit(1);
        }
        n => println!("{n} candidate{} remain", if n == 1 { "" } else { "s" }),
    }

    let suggestion = best_guess(&candidates).unwrap();
    println!(
        "Suggested guess: {} (expected guesses: {:.3})",
        suggestion.word,
        suggestion.expected_guesses()
    );
}
