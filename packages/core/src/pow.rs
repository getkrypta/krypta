//! The puzzle a browser solves to create an account with no email.
//!
//! The API may not link this crate, so it checks answers with an Argon2 crate
//! of its own. One attempt is Argon2id version 0x13 with 19456 KiB, 2 passes,
//! 1 lane and a 32-byte output, where the password is the number as 8 bytes,
//! most significant first, and the salt is the challenge's 16 bytes. The
//! output's leading zero bits are counted from the top bit of its first byte,
//! and an answer needs at least `difficulty` of them. The `pow` vectors hold
//! the two sides equal.

use argon2::{Algorithm, Argon2, Block, Params, Version};

use crate::error::{Error, Result};

const POW_MEMORY_KIB: u32 = 19_456;
const POW_PASSES: u32 = 2;
const POW_PARALLELISM: u32 = 1;
const POW_HASH_BYTES: usize = 32;
// The only salt length libsodium accepts, so the reference can check answers.
const POW_CHALLENGE_BYTES: usize = 16;

/// The smallest answer among the `tries` numbers from `start`, or `None` when
/// there is none, so a caller can work in chunks: report progress, stop, or
/// carry on from `start + tries`. A challenge of the wrong length, or a
/// difficulty no hash can meet, is an error rather than `None`, which would
/// have the caller search forever.
pub fn solve_pow(challenge: &[u8], difficulty: u32, start: u64, tries: u32) -> Result<Option<u64>> {
    if challenge.len() != POW_CHALLENGE_BYTES || difficulty > POW_HASH_BYTES as u32 * 8 {
        return Err(Error::InvalidInput);
    }
    let params = Params::new(
        POW_MEMORY_KIB,
        POW_PASSES,
        POW_PARALLELISM,
        Some(POW_HASH_BYTES),
    )
    .map_err(|_| Error::InvalidInput)?;
    // One buffer for the whole chunk: allocating 19 MiB per try costs time.
    let mut memory = vec![Block::default(); params.block_count()];
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    for number in (0..tries).map_while(|offset| start.checked_add(u64::from(offset))) {
        let hash = pow_hash(&argon2, &mut memory, challenge, number)?;
        if leading_zero_bits(&hash) >= difficulty {
            return Ok(Some(number));
        }
    }
    Ok(None)
}

fn pow_hash(
    argon2: &Argon2,
    memory: &mut [Block],
    challenge: &[u8],
    number: u64,
) -> Result<[u8; POW_HASH_BYTES]> {
    let mut hash = [0u8; POW_HASH_BYTES];
    argon2
        .hash_password_into_with_memory(&number.to_be_bytes(), challenge, &mut hash, memory)
        .map_err(|_| Error::InvalidInput)?;
    Ok(hash)
}

fn leading_zero_bits(hash: &[u8]) -> u32 {
    let mut bits = 0;
    for byte in hash {
        bits += byte.leading_zeros();
        if *byte != 0 {
            break;
        }
    }
    bits
}

#[cfg(test)]
mod tests {
    use super::leading_zero_bits;

    #[test]
    fn zero_bits_count_from_the_top_bit_and_across_bytes() {
        assert_eq!(leading_zero_bits(&[0x80, 0]), 0);
        assert_eq!(leading_zero_bits(&[0x01, 0]), 7);
        assert_eq!(leading_zero_bits(&[0, 0x10, 0]), 11);
        assert_eq!(leading_zero_bits(&[0; 32]), 256);
    }
}
