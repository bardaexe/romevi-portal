// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The people a server's owner lets into its panel, and what each may do.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use super::model::{AddPerson, Person, Rights, Shared};
use super::{kinds, routes, store};
use crate::identity::{Auth, User, confirmed};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::limits::check;
use crate::state::AppState;

/// The most people one server has.
const PEOPLE_MAX: i64 = 50;

/// The servers others shared with the one who asks.
pub async fn shared(
    State(state): State<AppState>,
    Auth(user): Auth,
) -> ApiResult<Json<Vec<Shared>>> {
    Ok(Json(store::shared(&state.db, user.id).await?))
}

pub async fn list(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Vec<Person>>> {
    owned(&state, id, &user).await?;
    Ok(Json(store::people(&state.db, id).await?))
}

pub async fn add(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
    Json(body): Json<AddPerson>,
) -> ApiResult<Json<Vec<Person>>> {
    // Looking for names is what this could be misused for.
    check(&state.limits.friend_requests, &user.id)?;
    owned(&state, id, &user).await?;
    user.require_trusted()?;
    confirmed::require(&state.db, &user).await?;
    let rights = checked(body.rights)?;
    let username = body.username.trim();
    let person = store::named(&state.db, username)
        .await?
        .ok_or_else(|| ApiError::bad("no_such_account", "there is no account with that name"))?;
    if person == user.id {
        return Err(ApiError::bad("owner", "you have every right already"));
    }
    if !store::add(&state.db, id, person, &rights, PEOPLE_MAX).await? {
        return Err(ApiError::conflict(
            "too_many_people",
            format!("a server has at most {PEOPLE_MAX} people"),
        ));
    }
    // Someone who was there already may have had other rights.
    state.panel.forget_person(id, person);
    log(
        &state,
        id,
        &user,
        "people.add",
        &described(username, &rights),
    )
    .await?;
    Ok(Json(store::people(&state.db, id).await?))
}

pub async fn change(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path((id, person)): Path<(Uuid, Uuid)>,
    Json(body): Json<Rights>,
) -> ApiResult<Json<Vec<Person>>> {
    owned(&state, id, &user).await?;
    confirmed::require(&state.db, &user).await?;
    let rights = checked(body.rights)?;
    if !store::change(&state.db, id, person, &rights).await? {
        return Err(ApiError::NotFound);
    }
    state.panel.forget_person(id, person);
    let people = store::people(&state.db, id).await?;
    let name = people.iter().find(|one| one.id == person);
    let name = name.map_or("", |one| one.username.as_str());
    log(
        &state,
        id,
        &user,
        "people.change",
        &described(name, &rights),
    )
    .await?;
    Ok(Json(people))
}

/// The owner takes someone's rights away, or someone gives up their own (without the password).
pub async fn remove(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path((id, person)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    if person != user.id {
        owned(&state, id, &user).await?;
        confirmed::require(&state.db, &user).await?;
    }
    let people = store::people(&state.db, id).await?;
    let name = people.iter().find(|one| one.id == person);
    let name = name.map(|one| one.username.clone()).unwrap_or_default();
    if !store::remove(&state.db, id, person).await? {
        return Err(ApiError::NotFound);
    }
    state.panel.forget_person(id, person);
    log(&state, id, &user, "people.remove", &name).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn owned(state: &AppState, server: Uuid, user: &User) -> ApiResult<()> {
    match routes::access(state, server, user.id).await?.owner {
        true => Ok(()),
        false => Err(ApiError::Forbidden("only the owner manages the people")),
    }
}

/// The rights of the list, each once, `view` always among them.
fn checked(rights: Vec<String>) -> ApiResult<Vec<String>> {
    if let Some(unknown) = rights
        .iter()
        .find(|right| !kinds::RIGHTS.contains(&right.as_str()))
    {
        let short: String = unknown.chars().take(20).collect();
        return Err(ApiError::bad(
            "invalid_rights",
            format!("there is no right {short}"),
        ));
    }
    Ok(kinds::RIGHTS
        .iter()
        .filter(|right| **right == "view" || rights.iter().any(|given| given == *right))
        .map(|right| (*right).to_owned())
        .collect())
}

fn described(name: &str, rights: &[String]) -> String {
    format!("{name}: {}", rights.join(", "))
}

async fn log(
    state: &AppState,
    server: Uuid,
    user: &User,
    action: &str,
    target: &str,
) -> ApiResult<()> {
    let line = store::Line {
        server,
        user: user.id,
        action,
        target,
        outcome: "done",
    };
    store::log(&state.db, line).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rights_are_those_of_the_list_and_everyone_sees_the_server() {
        let given = |rights: &[&str]| checked(rights.iter().map(|r| (*r).to_owned()).collect());
        assert_eq!(given(&[]).unwrap(), ["view"]);
        let some = given(&["power", "players", "power"]).unwrap();
        assert_eq!(some, ["view", "players", "power"]);
        assert!(given(&["owner"]).is_err());
    }
}
