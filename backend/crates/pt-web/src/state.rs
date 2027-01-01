use std::sync::Arc;

use pt_store::sqlx::PgPool;

use crate::config::AppConfig;
use crate::github::GithubClient;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub cfg: Arc<AppConfig>,
    pub github: GithubClient,
}
