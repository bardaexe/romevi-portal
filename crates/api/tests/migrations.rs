// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The applied migrations never change. sqlx keeps each migration's checksum in the database and
//! the live API refuses to start when a file it already applied reads differently, so a changed
//! byte in an old migration stops production. This pins every applied migration's checksum (as
//! sqlx computes it, SHA-384 of the file) and fails when one changes or disappears.
//!
//! A new migration is added to `APPLIED` once it has been released.

const APPLIED: &[(i64, &str)] = &[
    (
        1,
        "ddc5107edf812a7594946bc2777fc4e19c63902b43c1de79930bcac9fe46eacf0d4a3679501b0f4bb16caf30df048ad6",
    ),
    (
        2,
        "c982229c5e5969c780eac4e688add0d4741d99072118e5ec4aabe4d7fc238cd925407b56858610cac2f9d72f363c7b8b",
    ),
    (
        3,
        "b9ac2a3f714122701ea3d2bc87a3e0e11ee1a2371a7a7fb521664f235cff7fa5af5382ca186122c6fc3404b4a39d6303",
    ),
    (
        4,
        "1ad73eac7ffe6406d4cf2621b3a6746e88849b8e6a95929babb5485fdb8b853c4236b8b6ec7e40e3f0c4d843965ba057",
    ),
    (
        5,
        "cfbe1cabec7fd5f74f1dd94817204adad40f9414b1149cdc14547a07812900bd3fce50022fc86e8c8ea27dfa40ccf8a4",
    ),
    (
        6,
        "54a3e2d1aa1c1dd9556a25e09a75f84c2e4000412d616769feb86f5fa53493e51b15d0f66e8adcfac93c5601b096e45e",
    ),
    (
        7,
        "ea3b07f6fd0be67ae0805300ab72e1d8ac94076ba38ed0719b4c9dbbc13f574e172151f25640cde171ad67f093662dcc",
    ),
    (
        8,
        "06744bdb4f433a8dc3ab9625649396637db716f4ca2143a13f4dbcfce90f6d7fcc895da3a807622f046998f8dd117c63",
    ),
    (
        9,
        "7253234e336eaf7eb8115ba30fc5afc815f7f468f49492a90c340ca9ac2d0738233eddc60f3fd3c05fc54c082d0b9f71",
    ),
    (
        10,
        "e213a4c247db44f57ee6a80f5687c6102ae0222f1517249058ca8bbe6a06a654660f80ef6d41d2350ef336b1b6daf810",
    ),
    (
        11,
        "b1f9c348723f8196e8a767ac56d981d3a8bc44ab3c5de8ed2307a0a0f796cffd2b36175570d00f8f44478f2d60d72bf3",
    ),
    (
        12,
        "3a26d9b337d6d0719315ed51f1d26b95a1ba08fec5b2397b0957b79962b233bcab0687e0146a7b94d997f156a0564039",
    ),
    (
        13,
        "f559c2c47ccf50b9400ab8d80f49796c3cf0dfb29af1121eebd90cbd5453aa1b649f72de958cb3688f4452f653eb023d",
    ),
    (
        14,
        "cfb9f8b51c9e9197184348bcee12cfc7dcda8ef3477f57efd6d58b6b1243cbe0e6ccc5da6c89be1d245f0ffa867c52e3",
    ),
    (
        15,
        "d33bbbf1d13f224ef6c8489e1f5eb67c36dd2d7878ee069f19ab9d9e564aa01db2aa1ea3f5ba262b1a9e2ef06b250159",
    ),
    (
        16,
        "919dd31d69d8cef6495f3177504b2d21fce5659f33d4c9b45469834cf65f70a3bb0c4745f4a3641d256cd7720ddae14c",
    ),
    (
        17,
        "eda19fc2db1bc04fc7fecb029214716ca2569034fa0aa233ccab2586d8d9e0c79cd74a6fcaac9c1791d3ac014babf233",
    ),
    (
        18,
        "d4983eac3e104ab49e7d216c912a73359c669ebe657fa3a6e6754fb47451cc96b31d62f0e3295985b9e5781b48b8663b",
    ),
    (
        19,
        "0053267dc7eccc27b975cdc7726153f6c6f67bbccc021b99939d0565b5fe96dd2aa43baeb8d94192764c7f02ba16c88b",
    ),
    (
        20,
        "aff051a7059a83fe66c3fdd5a32e27a2cbe7ae5b920aed72bef35caf7e3852524a75faea07e139239192ee31fb7fd5d0",
    ),
    (
        21,
        "baf2697fc9e2c41ced11a0169fee1f16a1b09ef65566d7c0ca83f88b922efd5bec4f79d6e4e490c3a55b423a0a120d07",
    ),
    (
        22,
        "a173fc8bcfddd7cf0bf41ba24651d10bfee65dfe226201fa72fc969a3523cd51c08e894dd0bd867cc8ba2a8594b5df09",
    ),
    (
        23,
        "76bd65996370af053c50e69f4f6705e96369c4b913f5f6ac52a67c29a57fbd82c539b393fc239365f04137c942057b0b",
    ),
    (
        24,
        "67cac9f9083e22e199757c2c9f1e3eba0569cee02d5b50865c4a28d9f608ea5344e65991a95d207e43b62d9ceca9e4ea",
    ),
    (
        25,
        "c4a77e3e9078e1f2b24ee852b5793bde05ec668631e04bfeabd65cb2818283b5290f4760c7abd63c9d1db2b49a004417",
    ),
    (
        26,
        "8aee61a1e53a1ac016a2217793e4fec69ee4381317771e4a7a2bec2efacbfaae90c671a095ee734e1ac60f034a96af90",
    ),
];

#[test]
fn applied_migrations_are_unchanged() {
    let embedded: Vec<_> = romevi_portal_api::MIGRATOR.iter().collect();
    for (version, expected) in APPLIED {
        let migration = embedded
            .iter()
            .find(|migration| migration.version == *version)
            .unwrap_or_else(|| panic!("migration {version} is gone"));
        assert_eq!(
            hex::encode(&migration.checksum),
            *expected,
            "migration {version} ({}) changed: applied migrations must stay byte-identical",
            migration.description
        );
    }
}

#[test]
fn new_migrations_come_after_the_applied_ones() {
    let last = APPLIED.last().map(|(version, _)| *version).unwrap_or(0);
    let mut versions: Vec<i64> = romevi_portal_api::MIGRATOR
        .iter()
        .map(|migration| migration.version)
        .collect();
    let sorted = {
        let mut version = versions.clone();
        version.sort_unstable();
        version
    };
    assert_eq!(versions, sorted, "migrations are in order");
    versions.dedup();
    assert_eq!(
        versions.len(),
        romevi_portal_api::MIGRATOR.iter().count(),
        "no version twice"
    );
    let applied: Vec<i64> = versions
        .iter()
        .copied()
        .filter(|version| *version <= last)
        .collect();
    let pinned: Vec<i64> = APPLIED.iter().map(|(version, _)| *version).collect();
    assert_eq!(applied, pinned, "every migration up to {last} is pinned");
}
