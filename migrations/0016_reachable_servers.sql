-- The public list shows only servers players can reach. The portal connects to each live lease's
-- address and port about once a minute and asks `PUBLIC 1` (`probe.rs`).
--   probed_at:    when an instance last claimed the lease for a probe; claims are atomic, so
--                 several API instances never probe the same lease at once.
--   reachable_at: the last probe that got a ROME VI server's answer. Listed while it is under
--                 three minutes old.
--   probe_error:  why the last probe failed (`timed out`, `refused`, `private address`, ...), or
--                 null when it succeeded. Shown to the owner only.
ALTER TABLE server_leases
    ADD COLUMN probed_at timestamptz,
    ADD COLUMN reachable_at timestamptz,
    ADD COLUMN probe_error text CHECK (char_length(probe_error) <= 64);
