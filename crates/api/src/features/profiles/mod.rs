// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Profiles: a person's nickname, picture and when they joined; their about text, the listed
//! servers they run and the assets they made, each shown to whom they chose (`everyone`,
//! `friends`, `nobody`); and, for a signed-in viewer, how the two stand and what they can do
//! (add, message). Someone a person blocked sees every part hidden and can do nothing, and is not
//! told why.

mod model;
mod routes;
mod store;

use axum::Router;
use axum::routing::get;

use crate::state::AppState;

/// `/users`.
pub fn routes() -> Router<AppState> {
    Router::new().route("/{key}", get(routes::profile))
}

/// `/launcher/users`: the same profiles, with the launcher's token.
pub fn launcher_routes() -> Router<AppState> {
    Router::new().route("/{key}", get(routes::launcher_profile))
}

#[cfg(test)]
mod tests {
    use super::routes::shows;

    #[test]
    fn audiences() {
        assert!(shows("everyone", false, false, false));
        assert!(
            !shows("everyone", false, true, true),
            "blocked sees nothing"
        );
        assert!(shows("friends", false, true, false));
        assert!(!shows("friends", false, false, false));
        assert!(!shows("nobody", false, true, false));
        assert!(
            shows("nobody", true, false, false),
            "you always see your own"
        );
    }
}
