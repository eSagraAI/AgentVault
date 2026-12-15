//! Embedded BIP-39 English wordlist (2048 words, MIT licensed).
//!
//! Source: <https://github.com/bitcoin/bips/blob/master/bip-0039/english.txt>

use std::sync::LazyLock;

const RAW: &str = include_str!("data/bip39-english.txt");

static WORDS: LazyLock<Vec<&'static str>> =
    LazyLock::new(|| RAW.lines().filter(|line| !line.is_empty()).collect());

/// Returns the embedded wordlist.
pub fn wordlist() -> &'static [&'static str] {
    &WORDS
}

/// Number of words in the embedded list (2048).
pub const WORDLIST_LEN: usize = 2048;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wordlist_has_expected_length_and_shape() {
        let words = wordlist();
        assert_eq!(words.len(), WORDLIST_LEN);
        assert_eq!(words.first().copied(), Some("abandon"));
        assert_eq!(words.last().copied(), Some("zoo"));
        assert!(
            words
                .iter()
                .all(|word| !word.is_empty() && word.chars().all(|c| c.is_ascii_lowercase()))
        );
    }
}
