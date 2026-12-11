//! Housekeeping, once a minute on every instance. Each step is an idempotent delete, so
//! instances running it at the same time do no harm.

use std::time::Duration;

use crate::state::AppState;

const STEPS: &[(&str, &str)] = &[
    ("sessions", "DELETE FROM sessions WHERE expires_at < now()"),
    ("launcher tokens", "DELETE FROM launcher_tokens WHERE expires_at < now()"),
    ("launcher codes", "DELETE FROM launcher_codes WHERE expires_at < now()"),
    ("oauth states", "DELETE FROM oauth_states WHERE expires_at < now()"),
    ("oauth signups", "DELETE FROM oauth_signups WHERE expires_at < now()"),
    ("email tokens", "DELETE FROM email_tokens WHERE expires_at < now() - interval '7 days'"),
    ("server leases", "DELETE FROM server_leases WHERE expires_at < now() - interval '10 minutes'"),
    ("audit log", "DELETE FROM audit_log WHERE created_at < now() - interval '400 days'"),
];

pub async fn run(state: AppState) {
    let mut tick = tokio::time::interval(Duration::from_secs(60));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tick.tick().await;
        for (name, sql) in STEPS {
            if let Err(error) = sqlx::query(sql).execute(&state.db).await {
                tracing::warn!(%error, step = name, "cleanup failed");
            }
        }
        state.limits.shrink();
    }
}
