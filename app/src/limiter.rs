use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use anyhow::Context;
use axum::http::StatusCode;
use redis::aio::ConnectionManager;

use crate::{ApiError, accounts::digest};

type Counters = Arc<Mutex<HashMap<String, (Instant, u32)>>>;
const WINDOW: Duration = Duration::from_secs(300);
const TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Clone)]
pub(crate) enum Limiter {
    Memory(Counters),
    Redis(ConnectionManager),
}

impl Limiter {
    pub async fn connect(url: Option<&str>) -> anyhow::Result<Self> {
        let Some(url) = url else {
            return Ok(Self::Memory(Default::default()));
        };
        let client = redis::Client::open(url).context("Redis 连接字符串不合法")?;
        let conn = tokio::time::timeout(TIMEOUT, client.get_connection_manager())
            .await
            .context("Redis 连接超时")?
            .context("无法连接 Redis")?;
        Ok(Self::Redis(conn))
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Memory(_) => "Memory",
            Self::Redis(_) => "Redis",
        }
    }

    pub async fn ping(&self) -> Result<(), ApiError> {
        if let Self::Redis(conn) = self {
            tokio::time::timeout(
                TIMEOUT,
                redis::cmd("PING").query_async::<String>(&mut conn.clone()),
            )
            .await
            .map_err(|_| ApiError::unavailable())?
            .map_err(|_| ApiError::unavailable())?;
        }
        Ok(())
    }

    /// 固定五分钟窗口。Redis 通过原子脚本设置首个增量及 TTL；内存模式限制键总数。
    pub async fn check(&self, namespace: &str, identity: &str, limit: u32) -> Result<(), ApiError> {
        let key = format!("aivexis:rate:{namespace}:{}", digest(identity));
        let count = match self {
            Self::Memory(counters) => {
                let mut counters = counters.lock().map_err(|_| ApiError::unavailable())?;
                let now = Instant::now();
                if let Some((_, count)) =
                    counters.get_mut(&key).filter(|(expires, _)| *expires > now)
                {
                    *count = count.saturating_add(1);
                    *count
                } else {
                    if counters.len() >= 8192 {
                        counters.retain(|_, (until, _)| *until > now);
                    }
                    if counters.len() >= 8192 {
                        return Err(ApiError::unavailable());
                    }
                    counters.insert(key, (now + WINDOW, 1));
                    1
                }
            }
            Self::Redis(conn) => {
                let mut cmd = redis::cmd("EVAL");
                cmd.arg("local n=redis.call('INCR',KEYS[1]); if n==1 then redis.call('EXPIRE',KEYS[1],ARGV[1]); end; return n")
                    .arg(1).arg(key).arg(WINDOW.as_secs());
                tokio::time::timeout(TIMEOUT, cmd.query_async(&mut conn.clone()))
                    .await
                    .map_err(|_| ApiError::unavailable())?
                    .map_err(|_| ApiError::unavailable())?
            }
        };
        if count > limit {
            return Err(ApiError::new(
                StatusCode::TOO_MANY_REQUESTS,
                "尝试次数过多，请五分钟后再试",
            ));
        }
        Ok(())
    }
}
