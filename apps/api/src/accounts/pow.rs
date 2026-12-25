//! The puzzle a browser solves before a private account is created.
//!
//! Email signup costs an inbox. Private signup asks for nothing about the
//! person, so it asks for computing time instead: find a number whose Argon2id
//! hash with a random challenge starts with enough zero bits. How many bits
//! depends on how many accounts this source and the whole instance made in the
//! last hour, so a flood gets expensive while one person barely notices.
//!
//! The parameters mirror `packages/core/src/pow.rs`, which this crate may not
//! link; the vectors in `packages/crypto/vectors/v1.json` hold the two equal.

use argon2::{Algorithm, Argon2, Params, Version};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use redis::{AsyncCommands, aio::ConnectionManager};
use sha2::{Digest, Sha256};

use crate::{client_ip::SourceId, rate_limit};

const ARGON2_M_COST_KIB: u32 = 19_456;
const ARGON2_T_COST: u32 = 2;
const ARGON2_P_COST: u32 = 1;

const CHALLENGE_BYTES: usize = 16;
pub const CHALLENGE_TTL_SECS: u64 = 10 * 60;

/// The largest integer a JavaScript number holds exactly. An answer above it
/// may already have been rounded on its way here, so it is refused rather than
/// checked as some other number.
pub const MAX_ANSWER: u64 = (1 << 53) - 1;

const SIGNUP_WINDOW_SECS: u64 = 60 * 60;

/// Up to this many times the registration limit, a source still gets a puzzle,
/// only a harder one. Tor and VPN users share addresses and are who private
/// accounts are for, so they are slowed before they are refused.
const HARDENED_SIGNUPS_FACTOR: u32 = 4;

/// Private signups an hour, across the instance, before the puzzle hardens.
const BUSY_SIGNUPS_PER_HOUR: u32 = 50;

/// Where rising stops: about a thousand tries, near a minute on a slow phone.
/// Without it a flood would lock real people out, which is the flood's goal.
const MAX_RAISED_DIFFICULTY: u32 = 10;

/// Counted without a source, so it means the same after an API restart.
const INSTANCE_SIGNUPS_KEY: &str = "code_signups";

/// What the next puzzle asks for, given how busy the instance is.
#[derive(Clone, Copy)]
pub struct Pressure {
    base_difficulty: u32,
    signups_at_base: u32,
    pub instance_signups: u32,
}

impl Pressure {
    pub async fn load(
        redis: &mut ConnectionManager,
        base_difficulty: u32,
        signups_at_base: u32,
    ) -> anyhow::Result<Self> {
        Ok(Self {
            base_difficulty,
            signups_at_base,
            instance_signups: rate_limit::count(redis, INSTANCE_SIGNUPS_KEY).await?,
        })
    }

    /// Signups an hour after which one source is refused outright.
    fn ceiling(self) -> u32 {
        self.signups_at_base.saturating_mul(HARDENED_SIGNUPS_FACTOR)
    }

    /// Leading zero bits asked of a source's `nth` signup this hour.
    pub fn difficulty_for(self, nth: u32) -> u32 {
        let from_source = nth.saturating_sub(self.signups_at_base);
        let doublings = (self.instance_signups / BUSY_SIGNUPS_PER_HOUR)
            .checked_ilog2()
            .unwrap_or(0);
        self.base_difficulty
            .saturating_add(from_source)
            .saturating_add(doublings)
            // An operator's own setting may sit above the cap; it is never lowered.
            .min(MAX_RAISED_DIFFICULTY.max(self.base_difficulty))
    }

    /// The last of a source's signups that a puzzle this hard still pays for.
    fn signups_paid_by(self, difficulty: u32) -> u32 {
        (1..=self.ceiling())
            .rev()
            .find(|nth| self.difficulty_for(*nth) <= difficulty)
            .unwrap_or(0)
    }
}

pub struct Challenge {
    pub challenge: String,
    pub difficulty: u32,
}

/// A challenge taken out of Redis, which nobody can present again.
pub struct RedeemedChallenge {
    bytes: [u8; CHALLENGE_BYTES],
    difficulty: u32,
}

pub enum Admission {
    Admitted,
    /// The puzzle was solved for an easier hour, or for an earlier signup.
    TooEasy,
    Refused,
}

fn signups_key(source: SourceId) -> String {
    // The counter email registration spends too, so neither kind of signup
    // gives a source a second budget.
    format!("register:{source}")
}

fn challenge_key(challenge: &[u8]) -> String {
    format!("code_challenge:{:x}", Sha256::digest(challenge))
}

pub fn decode_challenge(raw: &str) -> Option<[u8; CHALLENGE_BYTES]> {
    URL_SAFE_NO_PAD.decode(raw).ok()?.try_into().ok()
}

/// Issues a puzzle, or `None` when this source may not sign up for now.
pub async fn issue(
    redis: &mut ConnectionManager,
    source: SourceId,
    pressure: Pressure,
) -> anyhow::Result<Option<Challenge>> {
    let signups = rate_limit::count(redis, &signups_key(source)).await?;
    if signups >= pressure.ceiling() {
        return Ok(None);
    }
    let difficulty = pressure.difficulty_for(signups + 1);
    let mut bytes = [0_u8; CHALLENGE_BYTES];
    rand::fill(&mut bytes);
    // Nothing ties the record to the source: a source id does not survive a
    // restart, and a puzzle being solved has to.
    let _: () = redis
        .set_ex(challenge_key(&bytes), difficulty, CHALLENGE_TTL_SECS)
        .await?;
    Ok(Some(Challenge {
        challenge: URL_SAFE_NO_PAD.encode(bytes),
        difficulty,
    }))
}

/// Takes the challenge out of Redis, so it buys at most one Argon2 check.
pub async fn redeem(
    redis: &mut ConnectionManager,
    bytes: [u8; CHALLENGE_BYTES],
) -> anyhow::Result<Option<RedeemedChallenge>> {
    let difficulty: Option<u32> = redis.get_del(challenge_key(&bytes)).await?;
    Ok(difficulty.map(|difficulty| RedeemedChallenge { bytes, difficulty }))
}

/// Whether this source has any signups left, without spending one.
pub async fn may_sign_up(
    redis: &mut ConnectionManager,
    source: SourceId,
    pressure: Pressure,
) -> anyhow::Result<bool> {
    Ok(rate_limit::count(redis, &signups_key(source)).await? < pressure.ceiling())
}

/// Spends one of the source's signups on this puzzle.
///
/// The difficulty is judged against the pressure now, not when the puzzle was
/// issued, or a source could collect easy ones and spend them all in a flood.
pub async fn admit(
    redis: &mut ConnectionManager,
    source: SourceId,
    pressure: Pressure,
    redeemed: &RedeemedChallenge,
) -> anyhow::Result<Admission> {
    let paid_until = pressure.signups_paid_by(redeemed.difficulty);
    let signups =
        rate_limit::increment_below(redis, &signups_key(source), paid_until, SIGNUP_WINDOW_SECS)
            .await?;
    Ok(if signups < paid_until {
        Admission::Admitted
    } else if signups >= pressure.ceiling() {
        Admission::Refused
    } else {
        Admission::TooEasy
    })
}

/// Counts an account that was really created. Attempts are not counted: they
/// are free to make, and would let anyone raise the price for everybody.
pub async fn record_signup(redis: &mut ConnectionManager) -> anyhow::Result<()> {
    rate_limit::increment(redis, INSTANCE_SIGNUPS_KEY, SIGNUP_WINDOW_SECS).await?;
    Ok(())
}

impl RedeemedChallenge {
    /// One Argon2id hash, the cost of a login check.
    pub fn is_solved_by(&self, answer: u64) -> anyhow::Result<bool> {
        Ok(leading_zero_bits(&puzzle_hash(&self.bytes, answer)?) >= self.difficulty)
    }
}

fn puzzle_hash(challenge: &[u8], answer: u64) -> anyhow::Result<[u8; 32]> {
    let mut hash = [0_u8; 32];
    let params = Params::new(
        ARGON2_M_COST_KIB,
        ARGON2_T_COST,
        ARGON2_P_COST,
        Some(hash.len()),
    )
    .map_err(|error| anyhow::anyhow!("invalid puzzle parameters: {error}"))?;
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(&answer.to_be_bytes(), challenge, &mut hash)
        .map_err(|error| anyhow::anyhow!("puzzle hash failed: {error}"))?;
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
    use super::*;
    use crate::client_ip::SourceHasher;

    async fn test_redis() -> ConnectionManager {
        crate::test_db::redis().await
    }

    fn new_source() -> SourceId {
        SourceHasher::random().source_id("203.0.113.7".parse().unwrap())
    }

    fn pressure(instance_signups: u32) -> Pressure {
        Pressure {
            base_difficulty: 5,
            signups_at_base: 5,
            instance_signups,
        }
    }

    #[test]
    fn puzzle_hashes_match_the_core_vectors() {
        let vectors: serde_json::Value =
            serde_json::from_str(include_str!("../../../../packages/crypto/vectors/v1.json"))
                .unwrap();
        let hashes = vectors["pow"]["hashes"].as_array().unwrap();
        assert!(!hashes.is_empty());
        for vector in hashes {
            let challenge = decode_challenge(vector["challenge"].as_str().unwrap()).unwrap();
            let number = vector["number"].as_u64().unwrap();
            let bits = u32::try_from(vector["leadingZeroBits"].as_u64().unwrap()).unwrap();
            let hash = puzzle_hash(&challenge, number).unwrap();
            assert_eq!(
                URL_SAFE_NO_PAD.encode(hash),
                vector["hash"].as_str().unwrap()
            );
            assert_eq!(leading_zero_bits(&hash), bits);

            let with_difficulty = |difficulty| RedeemedChallenge {
                bytes: challenge,
                difficulty,
            };
            assert!(with_difficulty(bits).is_solved_by(number).unwrap());
            assert!(
                !with_difficulty(bits + 1).is_solved_by(number).unwrap(),
                "an answer one bit short must not pass"
            );
        }
        for vector in vectors["pow"]["solve"].as_array().unwrap() {
            let Some(answer) = vector["answer"].as_u64() else {
                continue;
            };
            let redeemed = RedeemedChallenge {
                bytes: decode_challenge(vector["challenge"].as_str().unwrap()).unwrap(),
                difficulty: u32::try_from(vector["difficulty"].as_u64().unwrap()).unwrap(),
            };
            assert!(redeemed.is_solved_by(answer).unwrap());
        }
    }

    #[test]
    fn leading_zero_bits_count_from_the_top_of_the_first_byte() {
        assert_eq!(leading_zero_bits(&[0x80, 0]), 0);
        assert_eq!(leading_zero_bits(&[0x01, 0xff]), 7);
        assert_eq!(leading_zero_bits(&[0, 0x10]), 11);
        assert_eq!(leading_zero_bits(&[0, 0]), 16);
    }

    #[test]
    fn the_puzzle_hardens_with_a_sources_signups_up_to_the_cap() {
        let quiet = pressure(0);
        assert_eq!(quiet.difficulty_for(1), 5);
        assert_eq!(quiet.difficulty_for(5), 5);
        assert_eq!(quiet.difficulty_for(6), 6);
        assert_eq!(quiet.difficulty_for(7), 7);
        assert_eq!(quiet.difficulty_for(20), MAX_RAISED_DIFFICULTY);
        assert_eq!(quiet.ceiling(), 20);
    }

    #[test]
    fn each_doubling_of_instance_signups_adds_one_bit_and_a_quiet_hour_takes_it_back() {
        assert_eq!(pressure(99).difficulty_for(1), 5);
        assert_eq!(pressure(100).difficulty_for(1), 6);
        assert_eq!(pressure(199).difficulty_for(1), 6);
        assert_eq!(pressure(200).difficulty_for(1), 7);
        assert_eq!(pressure(0).difficulty_for(1), 5);
    }

    #[test]
    fn the_difficulty_never_overflows_and_never_drops_below_the_setting() {
        assert_eq!(
            pressure(u32::MAX).difficulty_for(u32::MAX),
            MAX_RAISED_DIFFICULTY
        );
        let strict = Pressure {
            base_difficulty: 20,
            signups_at_base: 1000,
            instance_signups: u32::MAX,
        };
        assert_eq!(strict.difficulty_for(u32::MAX), 20);
    }

    #[tokio::test]
    async fn a_challenge_is_redeemed_once_and_expires() {
        let mut redis = test_redis().await;
        let issued = issue(&mut redis, new_source(), pressure(0))
            .await
            .unwrap()
            .unwrap();
        let bytes = decode_challenge(&issued.challenge).unwrap();
        let ttl: i64 = redis.ttl(challenge_key(&bytes)).await.unwrap();
        assert!((1..=CHALLENGE_TTL_SECS as i64).contains(&ttl));

        assert!(redeem(&mut redis, bytes).await.unwrap().is_some());
        assert!(redeem(&mut redis, bytes).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn puzzles_collected_while_easy_do_not_pay_for_later_signups() {
        let mut redis = test_redis().await;
        let source = new_source();
        let easy = RedeemedChallenge {
            bytes: [0; CHALLENGE_BYTES],
            difficulty: 5,
        };
        for _ in 0..5 {
            assert!(matches!(
                admit(&mut redis, source, pressure(0), &easy).await.unwrap(),
                Admission::Admitted
            ));
        }
        for _ in 0..3 {
            assert!(matches!(
                admit(&mut redis, source, pressure(0), &easy).await.unwrap(),
                Admission::TooEasy
            ));
        }
        // The refusals above spent nothing, so the next puzzle is the sixth.
        let next = issue(&mut redis, source, pressure(0))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(next.difficulty, 6);
        assert!(matches!(
            admit(&mut redis, new_source(), pressure(100), &easy)
                .await
                .unwrap(),
            Admission::TooEasy
        ));
    }

    #[tokio::test]
    async fn a_source_is_refused_after_four_times_the_registration_limit() {
        let mut redis = test_redis().await;
        let source = new_source();
        let hardest = RedeemedChallenge {
            bytes: [0; CHALLENGE_BYTES],
            difficulty: MAX_RAISED_DIFFICULTY,
        };
        for _ in 0..20 {
            assert!(matches!(
                admit(&mut redis, source, pressure(0), &hardest)
                    .await
                    .unwrap(),
                Admission::Admitted
            ));
        }
        assert!(matches!(
            admit(&mut redis, source, pressure(0), &hardest)
                .await
                .unwrap(),
            Admission::Refused
        ));
        assert!(!may_sign_up(&mut redis, source, pressure(0)).await.unwrap());
        assert!(
            issue(&mut redis, source, pressure(0))
                .await
                .unwrap()
                .is_none()
        );
    }
}
