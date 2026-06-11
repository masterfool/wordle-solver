/// The candidate answer list, embedded at compile time so the solver works
/// without filesystem access (required for WebAssembly).
const WORDS_TXT: &str = include_str!("../words.txt");

pub fn word_list() -> Vec<&'static str> {
    WORDS_TXT
        .lines()
        .map(str::trim)
        .filter(|word| !word.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_list_is_loaded_and_well_formed() {
        let words = word_list();
        assert!(words.len() > 2000);
        assert!(words
            .iter()
            .all(|w| w.len() == 5 && w.bytes().all(|b| b.is_ascii_lowercase())));
    }
}
