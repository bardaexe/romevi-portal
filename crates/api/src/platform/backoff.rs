// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! How long to wait before trying again after a failure: doubling waits up to a cap, so a
//! database that is down is asked a few times a minute at first and then once every few minutes.

use std::time::Duration;

/// The wait after the first failure.
pub const RETRY_FIRST: Duration = Duration::from_secs(5);
/// The longest wait between tries.
pub const RETRY_MOST: Duration = Duration::from_secs(300);

/// The wait before try number `failures + 1`: [`RETRY_FIRST`], doubled per failure, at most
/// [`RETRY_MOST`]. No failure yet waits [`RETRY_FIRST`] too.
pub fn retry_after(failures: u32) -> Duration {
    let doublings = failures.saturating_sub(1);
    // 2^doublings, or the largest factor when that does not fit.
    let factor = 1u32.checked_shl(doublings).unwrap_or(u32::MAX);
    RETRY_FIRST.saturating_mul(factor).min(RETRY_MOST)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_double_up_to_the_cap() {
        let seconds = |failures| retry_after(failures).as_secs();
        assert_eq!(seconds(1), 5);
        assert_eq!(seconds(2), 10);
        assert_eq!(seconds(3), 20);
        assert_eq!(seconds(7), 300);
        assert_eq!(seconds(40), 300);
        assert_eq!(seconds(u32::MAX), 300, "no overflow");
    }
}
