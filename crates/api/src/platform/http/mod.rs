// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Request plumbing that knows no feature: the client's address, cookies, the CSRF check and the
//! headers every answer carries.

pub mod client_ip;
pub mod cookies;
pub mod csrf;
pub mod headers;

pub use client_ip::ClientIp;
pub use cookies::{clear_cookie, cookie, set_cookie};
pub use headers::{api_headers, immutable_picture, user_agent};
