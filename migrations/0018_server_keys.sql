-- Each running server's key (session protocol 17, QUIC). A server reports it with
-- `POST /game/session`, authenticated by its license; the portal keeps it on the lease and vouches
-- for it: "the holder of this license, at this address, uses this key".
--   transport_key: SHA-256 of the server certificate's SubjectPublicKeyInfo (the server's Ed25519
--                  key), the pin players' launchers and games connect with. Null for older
--                  servers (protocol 16 and before), which have none. The probe (`probe.rs`)
--                  connects with it as the pin; a server that shows another key is not listed.
ALTER TABLE server_leases
    ADD COLUMN transport_key bytea CHECK (octet_length(transport_key) = 32);
