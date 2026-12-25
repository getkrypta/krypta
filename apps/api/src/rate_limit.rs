use redis::{AsyncCommands, aio::ConnectionManager};

// INCR and EXPIRE in one script rather than two round trips. Split across two
// commands, a crash or dropped connection between them leaves a counter with
// no expiry, and once that counter passes the limit the key is refused
// forever: a permanent lockout of one address or account that nothing ever
// clears.
const INCREMENT_SCRIPT: &str = r#"
local count = redis.call('INCR', KEYS[1])
if count == 1 then
  redis.call('EXPIRE', KEYS[1], ARGV[1])
end
return count
"#;

// Counts only while the total is below a ceiling, and returns the total from
// before. One script, so requests racing for the last place cannot all take it.
const INCREMENT_BELOW_SCRIPT: &str = r#"
local count = tonumber(redis.call('GET', KEYS[1]) or '0')
if count < tonumber(ARGV[2]) then
  if redis.call('INCR', KEYS[1]) == 1 then
    redis.call('EXPIRE', KEYS[1], ARGV[1])
  end
end
return count
"#;

fn redis_key(key: &str) -> String {
    format!("ratelimit:{key}")
}

pub async fn check_rate_limit(
    redis: &mut ConnectionManager,
    key: &str,
    max_requests: u32,
    window_secs: u64,
) -> anyhow::Result<bool> {
    Ok(increment(redis, key, window_secs).await? <= i64::from(max_requests))
}

/// Counts one and returns the total for this window.
pub async fn increment(
    redis: &mut ConnectionManager,
    key: &str,
    window_secs: u64,
) -> anyhow::Result<i64> {
    Ok(redis::Script::new(INCREMENT_SCRIPT)
        .key(redis_key(key))
        .arg(window_secs)
        .invoke_async(redis)
        .await?)
}

/// Counts one only if the total was below `ceiling`, and returns the total from
/// before: the caller got a place exactly when that is below `ceiling`.
pub async fn increment_below(
    redis: &mut ConnectionManager,
    key: &str,
    ceiling: u32,
    window_secs: u64,
) -> anyhow::Result<u32> {
    let before: i64 = redis::Script::new(INCREMENT_BELOW_SCRIPT)
        .key(redis_key(key))
        .arg(window_secs)
        .arg(ceiling)
        .invoke_async(redis)
        .await?;
    Ok(u32::try_from(before).unwrap_or(u32::MAX))
}

/// The total for this window, without counting anything.
pub async fn count(redis: &mut ConnectionManager, key: &str) -> anyhow::Result<u32> {
    let count: Option<i64> = redis.get(redis_key(key)).await?;
    Ok(count.map_or(0, |count| u32::try_from(count).unwrap_or(u32::MAX)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    async fn test_redis() -> ConnectionManager {
        crate::test_db::redis().await
    }

    #[tokio::test]
    async fn allows_up_to_the_limit_then_blocks() {
        let mut redis = test_redis().await;
        let key = format!("test:{}", Uuid::now_v7());

        assert!(check_rate_limit(&mut redis, &key, 2, 60).await.unwrap());
        assert!(check_rate_limit(&mut redis, &key, 2, 60).await.unwrap());
        assert!(!check_rate_limit(&mut redis, &key, 2, 60).await.unwrap());
    }

    #[tokio::test]
    async fn the_counter_carries_its_expiry_from_the_first_increment() {
        let mut redis = test_redis().await;
        let key = format!("test:{}", Uuid::now_v7());

        check_rate_limit(&mut redis, &key, 5, 60).await.unwrap();

        let ttl: i64 = redis.ttl(format!("ratelimit:{key}")).await.unwrap();
        assert!(
            (1..=60).contains(&ttl),
            "a fresh counter must expire with its window, got ttl {ttl}"
        );
    }

    #[tokio::test]
    async fn counting_below_a_ceiling_stops_there_and_keeps_its_expiry() {
        let mut redis = test_redis().await;
        let key = format!("test:{}", Uuid::now_v7());

        for expected in [0, 1, 2, 2] {
            assert_eq!(
                increment_below(&mut redis, &key, 2, 60).await.unwrap(),
                expected
            );
        }
        assert_eq!(count(&mut redis, &key).await.unwrap(), 2);
        let ttl: i64 = redis.ttl(format!("ratelimit:{key}")).await.unwrap();
        assert!((1..=60).contains(&ttl));
    }
}
