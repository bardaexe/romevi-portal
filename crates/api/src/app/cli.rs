// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The command line: `portal-api [serve | migrate | grant-role <username> <role> |
//! revoke-role <username> <role> | set-plan <username> <plan>]`.

use anyhow::{Context, bail};
use sqlx::PgPool;

use crate::identity::role;
use crate::platform::config::Config;

const USAGE: &str = "usage: portal-api [serve | migrate | grant-role <username> <role> | \
revoke-role <username> <role> | set-plan <username> <plan>]";

/// Runs the command the arguments name (without the program's own name).
pub async fn run(args: &[&str]) -> anyhow::Result<()> {
    match args {
        [] | ["serve"] => super::serve(Config::from_env()?).await,
        ["migrate"] => migrate().await,
        ["grant-role", username, name] => change_role(username, name, true).await,
        ["revoke-role", username, name] => change_role(username, name, false).await,
        ["set-plan", username, plan] => set_plan(username, plan).await,
        _ => bail!(USAGE),
    }
}

async fn connect() -> anyhow::Result<PgPool> {
    let url = std::env::var("PORTAL_DATABASE_URL").context("PORTAL_DATABASE_URL is required")?;
    Ok(PgPool::connect(&url).await?)
}

async fn migrate() -> anyhow::Result<()> {
    let db = connect().await?;
    crate::MIGRATOR.run(&db).await?;
    println!("migrations applied");
    Ok(())
}

async fn set_plan(username: &str, plan: &str) -> anyhow::Result<()> {
    let db = connect().await?;
    let changed =
        sqlx::query("UPDATE users SET plan_id = $2, updated_at = now() WHERE username = $1")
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
        Some(roles) => println!("{username}: [{}]", roles.join(", ")),
        None => bail!("no user {username}"),
    }
    Ok(())
}
