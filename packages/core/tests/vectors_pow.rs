mod common;

use common::vectors;
use krypta_core::*;

const CHALLENGE: [u8; 16] = [7; 16];

fn unb64(v: &serde_json::Value) -> Vec<u8> {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    URL_SAFE_NO_PAD.decode(v.as_str().unwrap()).unwrap()
}

#[test]
fn the_smallest_answer_in_range_matches() {
    let v = vectors();
    let cases = v["pow"]["solve"].as_array().unwrap();
    assert!(cases.iter().any(|c| c["answer"].is_null()));
    for c in cases {
        let number = |name: &str| c[name].as_u64().unwrap();
        let found = solve_pow(
            &unb64(&c["challenge"]),
            number("difficulty") as u32,
            number("start"),
            number("tries") as u32,
        );
        assert_eq!(found, Ok(c["answer"].as_u64()), "{c}");
    }
}

#[test]
fn each_hash_has_exactly_the_zero_bits_recorded() {
    let v = vectors();
    for h in v["pow"]["hashes"].as_array().unwrap() {
        let challenge = unb64(&h["challenge"]);
        let number = h["number"].as_u64().unwrap();
        let bits = h["leadingZeroBits"].as_u64().unwrap() as u32;
        assert_eq!(solve_pow(&challenge, bits, number, 1), Ok(Some(number)));
        assert_eq!(solve_pow(&challenge, bits + 1, number, 1), Ok(None));
    }
}

#[test]
fn a_challenge_that_is_not_16_bytes_is_refused() {
    for len in [0usize, 15, 17, 32] {
        // Even with no tries, so a caller learns before it starts looping.
        assert_eq!(
            solve_pow(&vec![7; len], 0, 0, 0),
            Err(Error::InvalidInput),
            "{len}"
        );
    }
}

#[test]
fn a_difficulty_no_hash_can_meet_is_refused() {
    assert_eq!(solve_pow(&CHALLENGE, 256, 0, 1), Ok(None));
    assert_eq!(solve_pow(&CHALLENGE, 257, 0, 1), Err(Error::InvalidInput));
}

#[test]
fn no_tries_and_the_end_of_the_range_find_nothing() {
    assert_eq!(solve_pow(&CHALLENGE, 0, 0, 0), Ok(None));
    assert_eq!(solve_pow(&CHALLENGE, 0, u64::MAX, 5), Ok(Some(u64::MAX)));
    assert_eq!(solve_pow(&CHALLENGE, 256, u64::MAX, 5), Ok(None));
}
