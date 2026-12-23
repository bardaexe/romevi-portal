// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! One handler for two askers. A route the browser and the launcher both have is one function
//! generic over [`Asker`], mounted as `handler::<Auth>` under the browser's path and as
//! `handler::<LauncherAuth>` under `/launcher`: the same checks and the same answer, while each
//! path still takes only its own way of signing in.

use axum::extract::FromRequestParts;

use crate::identity::launcher_token::LauncherAuth;
use crate::identity::session::Auth;
use crate::identity::user::User;
use crate::platform::error::ApiError;
use crate::state::AppState;

/// Someone signed in, one way.
pub trait Asker: FromRequestParts<AppState, Rejection = ApiError> + Send + 'static {
    /// Whether their staff roles count here. The launcher's token acts for the player only: a
    /// stolen one of a staff member opens nobody else's ticket and answers none as staff.
    const STAFF_WORK: bool;

    fn user(self) -> User;
}

impl Asker for Auth {
    const STAFF_WORK: bool = true;

    fn user(self) -> User {
        self.0
    }
}

impl Asker for LauncherAuth {
    const STAFF_WORK: bool = false;

    fn user(self) -> User {
        self.0
    }
}
