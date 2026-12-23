// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! `GET /launcher/chat/events?after=`: the launcher's open answer, server-sent events of
//! [`News`] each ([`super::live`]). It ends by itself after [`OPEN_FOR`] (the launcher comes back
//! with the place it was at, and its sign-in is looked at again), and when the API shuts down,
//! which waits for every answer.

use std::convert::Infallible;
use std::time::Duration;

use axum::extract::{Query, State};
use axum::response::sse::{Event as Sent, KeepAlive, Sse};
use futures::Stream;
use futures::stream::unfold;
use serde::Deserialize;
use tokio::sync::watch;
use tokio::time::Instant;

use super::live::{Full, Listening, News};
use super::routes::chat;
use crate::identity::LauncherAuth;
use crate::platform::error::{ApiError, ApiResult};
use crate::state::AppState;

/// How long an answer stays open.
const OPEN_FOR: Duration = Duration::from_secs(600);
/// A quiet answer says this often that it is there: proxies keep it, and one whose launcher is
/// gone is found out.
const STILL_THERE: Duration = Duration::from_secs(25);

#[derive(Deserialize)]
pub struct After {
    /// The place of the last answer ([`News::after`]).
    after: Option<String>,
}

/// An open answer: what goes out first, and what it listens to until `until` or the API's end.
struct Open {
    closing: watch::Receiver<bool>,
    first: Option<News>,
    listening: Listening,
    until: Instant,
}

impl Open {
    /// What goes out next; none ends the answer.
    async fn next(&mut self) -> Option<News> {
        if let Some(first) = self.first.take() {
            return Some(first);
        }
        tokio::select! {
            news = self.listening.news.recv() => news,
            () = tokio::time::sleep_until(self.until) => None,
            _ = self.closing.wait_for(|closing| *closing) => None,
        }
    }
}

pub async fn events(
    State(state): State<AppState>,
    LauncherAuth(me): LauncherAuth,
    Query(After { after }): Query<After>,
) -> ApiResult<Sse<impl Stream<Item = Result<Sent, Infallible>>>> {
    chat(&state)?;
    let (first, listening) = state
        .chat_live
        .listen(me.id, after.as_deref())
        .map_err(|full| match full {
            Full::Person => ApiError::RateLimited,
            Full::Instance => ApiError::Unavailable("live messages"),
        })?;
    let open = Open {
        first: Some(first),
        listening,
        until: Instant::now() + OPEN_FOR,
        closing: state.closing.subscribe(),
    };
    let news = unfold(open, |mut open| async move {
        let news = open.next().await?;
        // `News` holds strings and flags only: it is always written.
        let sent = Sent::default().json_data(&news).unwrap_or_default();
        Some((Ok(sent), open))
    });
    Ok(Sse::new(news).keep_alive(KeepAlive::new().interval(STILL_THERE)))
}
