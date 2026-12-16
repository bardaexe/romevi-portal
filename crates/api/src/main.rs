// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! `portal-api [serve | migrate | grant-role <username> <role> | revoke-role <username> <role> |
//! set-plan <username> <plan>]`

use anyhow::{Context, bail};
use romevi_portal_api::identity::role;
use romevi_portal_api::platform::config::Config;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn,tower_http=info"));
    if std::env::var("PORTAL_LOG_FORMAT").as_deref() == Ok("json") {
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .json()
            .init();
    } else {
        tracing_subscriber::fmt().with_env_filter(filter).init();
    }

    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        [] | ["serve"] => serve().await,
        ["migrate"] => {
            let db = connect().await?;
            romevi_portal_api::MIGRATOR.run(&db).await?;
            println!("migrations applied");
            Ok(())
        }
        ["grant-role", username, name] => change_role(username, name, true).await,
        ["revoke-role", username, name] => change_role(username, name, false).await,
        ["set-plan", username, plan] => {
            let db = connect().await?;
            let changed = sqlx::query(
                "UPDATE users SET plan_id = $2, updated_at = now() WHERE username = $1",
            )
            .bind(username)
            .bind(plan)
            .execute(&db)
            .await
            .context("no such plan?")?
            .rows_affected();
            if changed == 0 {
                bail!("no user {username}");
            }
            println!("{username} is on plan {plan}");
            Ok(())
        }
        _ => bail!(
            "usage: portal-api [serve | migrate | grant-role <username> <role> | revoke-role <username> <role> | \
             set-plan <username> <plan>]"
        ),
    }
}

async fn connect() -> anyhow::Result<sqlx::PgPool> {
    let url = std::env::var("PORTAL_DATABASE_URL").context("PORTAL_DATABASE_URL is required")?;
    Ok(sqlx::PgPool::connect(&url).await?)
}

async fn change_role(username: &str, name: &str, grant: bool) -> anyhow::Result<()> {
    if !role::ALL.contains(&name) {
        bail!("roles are: {}", role::ALL.join(", "));
    }
    let db = connect().await?;
    let sql = if grant {
        "UPDATE users SET roles = array_append(roles, $2), updated_at = now() WHERE username = $1 AND NOT ($2 = ANY(roles))"
    } else {
        "UPDATE users SET roles = array_remove(roles, $2), updated_at = now() WHERE username = $1"
    };
    sqlx::query(sql)
        .bind(username)
        .bind(name)
        .execute(&db)
        .await?;
    let roles: Option<Vec<String>> =
        sqlx::query_scalar("SELECT roles FROM users WHERE username = $1")
            .bind(username)
            .fetch_optional(&db)
            .await?;
    match roles {
        Some(r) => println!("{username}: [{}]", r.join(", ")),
        None => bail!("no user {username}"),
    }
    Ok(())
}

async fn serve() -> anyhow::Result<()> {
    romevi_portal_api::serve(Config::from_env()?).await
}
