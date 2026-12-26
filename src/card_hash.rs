//! Wallet pass identifier spelling variants.
//!
//! Adapted from AirCard-Windows `src/wallet_backup.rs` (MIT, see CREDITS.md).

/// Encodings that can refer to the same Wallet pass identifier.
///
/// The identifier shown by the scanner is usually the exact spelling used by
/// the Wallet directory, so try it first to avoid unnecessary AirTraffic
/// handshakes. The other forms cover identifier differences between iOS
/// versions and manually copied identifiers.
pub fn card_hash_candidates(card_hash: &str) -> Vec<String> {
    let original = card_hash.trim();
    let trimmed = original.trim_end_matches('=');
    if trimmed.is_empty() {
        return Vec::new();
    }

    let url_safe = trimmed.replace('+', "-").replace('/', "_");
    let standard = trimmed.replace('-', "+").replace('_', "/");
    let padded = |value: &str| {
        let mut value = value.to_string();
        while value.len() % 4 != 0 {
            value.push('=');
        }
        value
    };
    let candidates = [
        original.to_string(),
        trimmed.to_string(),
        standard.clone(),
        padded(&standard),
        url_safe.clone(),
        padded(&url_safe),
    ];

    let mut unique = Vec::new();
    for candidate in candidates {
        if !unique.contains(&candidate) {
            unique.push(candidate);
        }
    }
    unique
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_candidates_prioritize_original_and_cover_variants() {
        let input = "Rhb2FGEGvGEgMwAqVnO+FfE4b5w=";
        let candidates = card_hash_candidates(input);

        assert_eq!(candidates.first().map(String::as_str), Some(input));
        assert!(candidates.contains(&"Rhb2FGEGvGEgMwAqVnO+FfE4b5w".to_string()));
        assert!(candidates.contains(&"Rhb2FGEGvGEgMwAqVnO-FfE4b5w=".to_string()));
        assert!(candidates.contains(&"Rhb2FGEGvGEgMwAqVnO-FfE4b5w".to_string()));
        assert_eq!(
            candidates
                .iter()
                .filter(|candidate| candidate.as_str() == input)
                .count(),
            1
        );
    }

    #[test]
    fn card_4_identifier_keeps_the_device_spelling_first() {
        let input = "mqBn1jWP87+oVvoYkZcAvATcqec=";
        let candidates = card_hash_candidates(input);
        let first = candidates.first().expect("a candidate should exist");

        assert_eq!(first, input);
        assert!(
            !first.contains('/'),
            "the Wallet directory name cannot contain a slash"
        );
        assert!(candidates.contains(&"mqBn1jWP87-oVvoYkZcAvATcqec".to_string()));
    }
}
