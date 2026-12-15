use rand::{RngCore, rngs::OsRng};
use serde::{Deserialize, Serialize};

use crate::error::VaultError;
use crate::wordlist;

/// Minimum generated password length.
pub const MIN_PASSWORD_LENGTH: usize = 8;
/// Maximum generated password length.
pub const MAX_PASSWORD_LENGTH: usize = 256;

const LOWERCASE: &str = "abcdefghijklmnopqrstuvwxyz";
const UPPERCASE: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &str = "0123456789";
const SYMBOLS: &str = "!@#$%^&*()-_=+[]{};:,.?";
const AMBIGUOUS: &[char] = &['0', 'O', 'o', '1', 'l', 'I', '|'];

/// Options controlling random password generation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PasswordOptions {
    /// Total password length.
    pub length: usize,
    /// Include uppercase ASCII letters.
    pub uppercase: bool,
    /// Include lowercase ASCII letters.
    pub lowercase: bool,
    /// Include digits.
    pub digits: bool,
    /// Include symbols.
    pub symbols: bool,
    /// Exclude visually ambiguous characters (`0 O o 1 l I |`).
    pub exclude_ambiguous: bool,
    /// Guarantee at least one character from each enabled class.
    pub require_each: bool,
}

impl Default for PasswordOptions {
    fn default() -> Self {
        Self {
            length: 24,
            uppercase: true,
            lowercase: true,
            digits: true,
            symbols: true,
            exclude_ambiguous: true,
            require_each: true,
        }
    }
}

impl PasswordOptions {
    /// Validates options and returns them normalized for generation.
    pub fn validate(&self) -> Result<(), VaultError> {
        if !(MIN_PASSWORD_LENGTH..=MAX_PASSWORD_LENGTH).contains(&self.length) {
            return Err(VaultError::InvalidInput(format!(
                "password length must be between {MIN_PASSWORD_LENGTH} and {MAX_PASSWORD_LENGTH}"
            )));
        }
        let classes = self.enabled_class_count();
        if classes == 0 {
            return Err(VaultError::InvalidInput(
                "enable at least one character set".to_string(),
            ));
        }
        if self.require_each && self.length < classes {
            return Err(VaultError::InvalidInput(
                "password length is too short to include every enabled character set".to_string(),
            ));
        }
        Ok(())
    }

    fn enabled_class_count(&self) -> usize {
        usize::from(self.uppercase)
            + usize::from(self.lowercase)
            + usize::from(self.digits)
            + usize::from(self.symbols)
    }

    fn charsets(&self) -> Vec<&'static str> {
        let mut sets = Vec::with_capacity(4);
        if self.lowercase {
            sets.push(LOWERCASE);
        }
        if self.uppercase {
            sets.push(UPPERCASE);
        }
        if self.digits {
            sets.push(DIGITS);
        }
        if self.symbols {
            sets.push(SYMBOLS);
        }
        sets
    }

    fn alphabet(&self) -> Vec<char> {
        let mut chars: Vec<char> = self.charsets().iter().flat_map(|set| set.chars()).collect();
        if self.exclude_ambiguous {
            chars.retain(|c| !AMBIGUOUS.contains(c));
        }
        chars
    }

    /// Shannon entropy estimate in bits for a uniformly random password.
    pub fn entropy_bits(&self) -> f64 {
        let alphabet_len = self.alphabet().len();
        if alphabet_len <= 1 {
            0.0
        } else {
            self.length as f64 * (alphabet_len as f64).log2()
        }
    }
}

/// A generated password and its estimated entropy.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GeneratedPassword {
    /// Generated secret. Keep out of logs.
    pub password: String,
    /// Estimated entropy in bits.
    pub entropy_bits: f64,
}

/// Generates a cryptographically secure random password.
pub fn generate_password(options: &PasswordOptions) -> Result<GeneratedPassword, VaultError> {
    options.validate()?;

    let alphabet = options.alphabet();
    if alphabet.is_empty() {
        return Err(VaultError::InvalidInput(
            "the selected character sets are empty".to_string(),
        ));
    }

    let mut rng = OsRng;
    let mut chars: Vec<char> = Vec::with_capacity(options.length);

    if options.require_each {
        for set in options.charsets() {
            let class: Vec<char> = set
                .chars()
                .filter(|c| !(options.exclude_ambiguous && AMBIGUOUS.contains(c)))
                .collect();
            let index = random_index(&mut rng, class.len() as u32)? as usize;
            chars.push(class[index]);
        }
    }

    while chars.len() < options.length {
        let index = random_index(&mut rng, alphabet.len() as u32)? as usize;
        chars.push(alphabet[index]);
    }

    shuffle(&mut chars, &mut rng)?;

    let entropy_bits = options.entropy_bits();
    let value: String = chars.into_iter().collect();
    Ok(GeneratedPassword {
        password: value,
        entropy_bits,
    })
}

fn random_index(rng: &mut impl RngCore, upper: u32) -> Result<u32, VaultError> {
    debug_assert!(upper > 0);
    let limit = u32::MAX - (u32::MAX % upper);
    loop {
        let mut buf = [0u8; 4];
        rng.try_fill_bytes(&mut buf)
            .map_err(|err| VaultError::Crypto(format!("OS random source failed: {err}")))?;
        let value = u32::from_le_bytes(buf);
        if value < limit {
            return Ok(value % upper);
        }
    }
}

fn shuffle(chars: &mut [char], rng: &mut impl RngCore) -> Result<(), VaultError> {
    for index in (1..chars.len()).rev() {
        let swap_with = random_index(rng, (index + 1) as u32)? as usize;
        chars.swap(index, swap_with);
    }
    Ok(())
}

/// Minimum words in a generated passphrase.
pub const MIN_PASSPHRASE_WORDS: usize = 3;
/// Maximum words in a generated passphrase.
pub const MAX_PASSPHRASE_WORDS: usize = 12;

/// Options controlling passphrase generation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PassphraseOptions {
    /// Number of words to generate (3-12).
    pub word_count: usize,
    /// Separator between words (0-8 characters).
    pub separator: String,
    /// Capitalize the first letter of each word.
    pub capitalize: bool,
    /// Append a random two-digit number.
    pub include_number: bool,
}

impl Default for PassphraseOptions {
    fn default() -> Self {
        Self {
            word_count: 6,
            separator: "-".to_string(),
            capitalize: false,
            include_number: false,
        }
    }
}

impl PassphraseOptions {
    /// Validates passphrase options.
    pub fn validate(&self) -> Result<(), VaultError> {
        if !(MIN_PASSPHRASE_WORDS..=MAX_PASSPHRASE_WORDS).contains(&self.word_count) {
            return Err(VaultError::InvalidInput(format!(
                "passphrase word count must be between {MIN_PASSPHRASE_WORDS} and {MAX_PASSPHRASE_WORDS}"
            )));
        }
        if self.separator.chars().count() > 8 {
            return Err(VaultError::InvalidInput(
                "passphrase separator cannot exceed 8 characters".to_string(),
            ));
        }
        Ok(())
    }

    /// Estimated entropy in bits for unique words from the embedded wordlist.
    pub fn entropy_bits(&self) -> f64 {
        let word_bits = self.word_count as f64 * 11.0;
        let number_bits = if self.include_number {
            100f64.log2()
        } else {
            0.0
        };
        word_bits + number_bits
    }
}

/// A generated passphrase and its estimated entropy.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GeneratedPassphrase {
    /// Generated passphrase. Keep out of logs.
    pub passphrase: String,
    /// Number of words included.
    pub word_count: usize,
    /// Estimated entropy in bits.
    pub entropy_bits: f64,
}

/// Generates a cryptographically secure passphrase from the embedded wordlist.
pub fn generate_passphrase(options: &PassphraseOptions) -> Result<GeneratedPassphrase, VaultError> {
    options.validate()?;
    let list = wordlist::wordlist();
    let mut rng = OsRng;
    let mut chosen: Vec<&'static str> = Vec::with_capacity(options.word_count);
    while chosen.len() < options.word_count {
        let index = random_index(&mut rng, list.len() as u32)? as usize;
        let word = list[index];
        if !chosen.contains(&word) {
            chosen.push(word);
        }
    }

    let mut words: Vec<String> = chosen
        .into_iter()
        .map(|word| {
            if options.capitalize {
                let mut chars = word.chars();
                match chars.next() {
                    Some(first) => {
                        let mut capitalized = first.to_ascii_uppercase().to_string();
                        capitalized.push_str(chars.as_str());
                        capitalized
                    }
                    None => String::new(),
                }
            } else {
                word.to_string()
            }
        })
        .collect();

    if options.include_number {
        let number = random_index(&mut rng, 100)?;
        words.push(format!("{number:02}"));
    }

    let passphrase = words.join(&options.separator);
    let entropy_bits = options.entropy_bits();
    Ok(GeneratedPassphrase {
        passphrase,
        word_count: options.word_count,
        entropy_bits,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn letters_only() -> PasswordOptions {
        PasswordOptions {
            length: 32,
            lowercase: true,
            uppercase: true,
            digits: true,
            symbols: false,
            exclude_ambiguous: true,
            require_each: true,
        }
    }

    #[test]
    fn generates_requested_length_and_all_classes() {
        let options = PasswordOptions::default();
        let generated = generate_password(&options).expect("generation succeeds");
        assert_eq!(generated.password.chars().count(), options.length);
        assert!(generated.password.chars().any(|c| c.is_ascii_lowercase()));
        assert!(generated.password.chars().any(|c| c.is_ascii_uppercase()));
        assert!(generated.password.chars().any(|c| c.is_ascii_digit()));
        assert!(generated.password.chars().any(|c| SYMBOLS.contains(c)));
        assert!(generated.entropy_bits > 100.0);
    }

    #[test]
    fn excludes_ambiguous_characters() {
        let options = PasswordOptions {
            length: 200,
            exclude_ambiguous: true,
            ..PasswordOptions::default()
        };
        let generated = generate_password(&options).expect("generation succeeds");
        assert!(
            generated.password.chars().all(|c| !AMBIGUOUS.contains(&c)),
            "generated password contained an ambiguous character"
        );
    }

    #[test]
    fn respects_single_character_class() {
        let options = PasswordOptions {
            length: 8,
            uppercase: false,
            lowercase: true,
            digits: false,
            symbols: false,
            exclude_ambiguous: true,
            require_each: true,
        };
        let generated = generate_password(&options).expect("generation succeeds");
        assert_eq!(generated.password.len(), 8);
        assert!(
            generated
                .password
                .chars()
                .all(|c| c.is_ascii_lowercase() && !AMBIGUOUS.contains(&c))
        );
        let expected = 8.0 * ((LOWERCASE.chars().count() - 2) as f64).log2();
        assert!((generated.entropy_bits - expected).abs() < 1e-9);
    }

    #[test]
    fn produces_varied_passwords() {
        let options = PasswordOptions::default();
        let mut seen = HashSet::new();
        for _ in 0..32 {
            let generated = generate_password(&options).expect("generation succeeds");
            seen.insert(generated.password);
        }
        assert_eq!(seen.len(), 32, "random generator repeated outputs");
    }

    #[test]
    fn rejects_invalid_options() {
        let no_classes = PasswordOptions {
            uppercase: false,
            lowercase: false,
            digits: false,
            symbols: false,
            ..PasswordOptions::default()
        };
        assert!(generate_password(&no_classes).is_err());

        let too_short = PasswordOptions {
            length: 2,
            ..PasswordOptions::default()
        };
        assert!(generate_password(&too_short).is_err());

        let impossible_require_each = PasswordOptions {
            length: 3,
            uppercase: true,
            lowercase: true,
            digits: true,
            symbols: true,
            require_each: true,
            ..PasswordOptions::default()
        };
        assert!(generate_password(&impossible_require_each).is_err());
    }

    #[test]
    fn letters_only_never_emits_symbols() {
        let options = letters_only();
        let generated = generate_password(&options).expect("generation succeeds");
        assert!(
            generated
                .password
                .chars()
                .all(|c| c.is_ascii_alphanumeric())
        );
    }

    #[test]
    fn generates_unique_passphrases_with_configured_shape() {
        let options = PassphraseOptions {
            word_count: 6,
            separator: " ".to_string(),
            capitalize: true,
            include_number: true,
        };
        let generated = generate_passphrase(&options).expect("passphrase");
        let parts: Vec<&str> = generated.passphrase.split(' ').collect();
        assert_eq!(parts.len(), 7);
        assert_eq!(generated.word_count, 6);
        assert!(
            parts[..6]
                .iter()
                .all(|word| word.chars().next().is_some_and(|c| c.is_ascii_uppercase()))
        );
        assert!(parts[6].chars().all(|c| c.is_ascii_digit()));
        let unique: HashSet<&str> = parts[..6].iter().copied().collect();
        assert_eq!(unique.len(), 6);
        assert!(generated.entropy_bits > 66.0);
        for word in &parts[..6] {
            let lower = word.to_ascii_lowercase();
            assert!(wordlist::wordlist().contains(&lower.as_str()));
        }
    }

    #[test]
    fn validates_passphrase_options() {
        assert!(
            generate_passphrase(&PassphraseOptions {
                word_count: 2,
                ..PassphraseOptions::default()
            })
            .is_err()
        );
        assert!(
            generate_passphrase(&PassphraseOptions {
                word_count: 6,
                separator: "---------".to_string(),
                ..PassphraseOptions::default()
            })
            .is_err()
        );
    }
}
