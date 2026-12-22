# SDK capabilities (attos-sdk)

Capability negotiation between consumers and the SDK provider surface.

## Model

- `Version { major, minor, patch }` — ordered lexicographically; a
  provider version *meets* a minimum when `have >= want`.
- `CapSet` — bounded (`MAX_CAPS = 8`), insertion-ordered; `insert`
  rejects `Duplicate` and `Full` (reject-not-wrap).
- `Request { caps, min_version }` — what a consumer needs.
- `Offer { caps, version }` — what a provider provides.

## Negotiation outcome

`negotiate(req, offer)` is fail-closed and returns:

- `Satisfied` — every requested cap is provided **and** the version
  meets the minimum.
- `MissingCap(name)` — the first requested cap the offer lacks.
- `VersionTooLow { have, want }` — checked first: a too-low version
  fails even when every capability is present.

## Conventions shared with the fleet

- Fail-closed: unknown or missing data is a failure, never a default.
- Reject-not-wrap: bounded lists overflow as errors, not evictions.
- Model checks are not implementation proofs: this crate validates the
  negotiation contract, not a full runtime handshake.
