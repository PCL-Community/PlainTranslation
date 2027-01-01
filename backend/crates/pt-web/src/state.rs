use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pt_store::sqlx::PgPool;
use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard};
use uuid::Uuid;

use crate::config::AppConfig;
use crate::github::GithubClient;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub cfg: Arc<AppConfig>,
    pub github: GithubClient,
    pub fact_refresh_locks: Arc<FactRefreshLocks>,
    pub auth_failures: Arc<AuthFailureLimiter>,
}

const AUTH_FAILURE_WINDOW: Duration = Duration::from_secs(60);
const AUTH_FAILURE_LIMIT: u32 = 120;
const AUTH_FAILURE_MAX_ENTRIES: usize = 4096;

/// Bounded in-memory limiter for failed session lookups keyed by client IP.
/// It keeps forged-cookie floods from turning into unbounded database load.
#[derive(Default)]
pub struct AuthFailureLimiter {
    entries: Mutex<HashMap<IpAddr, (Instant, u32)>>,
}

impl AuthFailureLimiter {
    pub fn is_limited(&self, ip: IpAddr) -> bool {
        let now = Instant::now();
        let entries = self.entries.lock().unwrap_or_else(|err| err.into_inner());
        entries
            .get(&ip)
            .map(|(start, count)| {
                now.duration_since(*start) < AUTH_FAILURE_WINDOW
                    && *count >= AUTH_FAILURE_LIMIT
            })
            .unwrap_or(false)
    }

    pub fn record_failure(&self, ip: IpAddr) {
        let now = Instant::now();
        let mut entries = self.entries.lock().unwrap_or_else(|err| err.into_inner());
        if entries.len() >= AUTH_FAILURE_MAX_ENTRIES {
            entries.retain(|_, (start, _)| now.duration_since(*start) < AUTH_FAILURE_WINDOW);
            if entries.len() >= AUTH_FAILURE_MAX_ENTRIES {
                entries.clear();
            }
        }
        match entries.get_mut(&ip) {
            Some((start, count)) if now.duration_since(*start) < AUTH_FAILURE_WINDOW => {
                *count = count.saturating_add(1);
            }
            _ => {
                entries.insert(ip, (now, 1));
            }
        }
    }
}

/// Per-user in-process single-flight guard for GitHub facts refreshes.
///
/// Refresh token rotation must not run concurrently for the same user in one
/// process; the database layer still protects against races across replicas.
#[derive(Default)]
pub struct FactRefreshLocks {
    map: Mutex<HashMap<Uuid, Arc<AsyncMutex<()>>>>,
}

impl FactRefreshLocks {
    pub async fn acquire(self: &Arc<Self>, user_id: Uuid) -> FactRefreshGuard {
        let lock = {
            let mut map = self.map.lock().unwrap_or_else(|err| err.into_inner());
            map.entry(user_id)
                .or_insert_with(|| Arc::new(AsyncMutex::new(())))
                .clone()
        };
        let guard = lock.clone().lock_owned().await;
        FactRefreshGuard {
            locks: Arc::clone(self),
            user_id,
            lock,
            guard: Some(guard),
        }
    }
}

pub struct FactRefreshGuard {
    locks: Arc<FactRefreshLocks>,
    user_id: Uuid,
    lock: Arc<AsyncMutex<()>>,
    guard: Option<OwnedMutexGuard<()>>,
}

impl Drop for FactRefreshGuard {
    fn drop(&mut self) {
        drop(self.guard.take());
        let mut map = self.locks.map.lock().unwrap_or_else(|err| err.into_inner());
        if let Some(existing) = map.get(&self.user_id) {
            // One reference is in the map, the other is our self.lock.
            // Any waiter or active owner adds another reference.
            if Arc::ptr_eq(existing, &self.lock) && Arc::strong_count(existing) == 2 {
                map.remove(&self.user_id);
            }
        }
    }
}
