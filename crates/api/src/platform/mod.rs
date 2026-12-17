// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Tools that know no feature, no user and no route: configuration, errors, cryptography,
//! checks, rate limits, skipped writes, storage, mail, signing, pictures and request plumbing.

pub mod config;
pub mod crypto;
pub mod error;
pub mod http;
pub mod limits;
pub mod mail;
pub mod picture;
pub mod recent;
pub mod signing;
pub mod storage;
pub mod upload;
pub mod validate;
