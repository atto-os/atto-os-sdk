//! attos-sdk: capability negotiation foundation.
//!
//! A consumer requests capabilities and a minimum version; the provider
//! offers a set of capabilities at a version. Negotiation succeeds only
//! when every requested capability is provided and the provided version
//! meets the minimum. Everything is fail-closed and bounded.

/// A semantic-ish version triple.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl Version {
    pub const fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self { major, minor, patch }
    }
}

/// A capability name (fixed string, bounded set).
pub type CapName = &'static str;

/// Maximum capabilities in a request or offer list.
pub const MAX_CAPS: usize = 8;

/// Bounded, sorted-by-insertion list of capability names.
#[derive(Debug, Default, Clone)]
pub struct CapSet {
    names: [Option<CapName>; MAX_CAPS],
    len: usize,
}

impl CapSet {
    /// Insert a capability. Rejects duplicates and overflow.
    pub fn insert(&mut self, name: CapName) -> Result<(), CapError> {
        if self.names.iter().flatten().any(|n| *n == name) {
            return Err(CapError::Duplicate);
        }
        if self.len == MAX_CAPS {
            return Err(CapError::Full);
        }
        self.names[self.len] = Some(name);
        self.len += 1;
        Ok(())
    }

    /// Whether the set contains `name`.
    pub fn contains(&self, name: CapName) -> bool {
        self.names.iter().flatten().any(|n| *n == name)
    }

    /// Number of capabilities.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Iterate names in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = CapName> + '_ {
        self.names.iter().flatten().copied()
    }
}

/// A negotiation request: required capabilities plus a minimum version.
#[derive(Debug, Clone)]
pub struct Request {
    pub caps: CapSet,
    pub min_version: Version,
}

/// A provider offer: provided capabilities plus its version.
#[derive(Debug, Clone)]
pub struct Offer {
    pub caps: CapSet,
    pub version: Version,
}

/// Outcome of `negotiate`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Negotiation {
    /// Every requested cap provided; version meets the minimum.
    Satisfied,
    /// At least one requested capability is not provided.
    MissingCap(CapName),
    /// Provider version is below the requested minimum.
    VersionTooLow { have: Version, want: Version },
}

/// Negotiate an offer against a request.
pub fn negotiate(req: &Request, offer: &Offer) -> Negotiation {
    if offer.version < req.min_version {
        return Negotiation::VersionTooLow {
            have: offer.version,
            want: req.min_version,
        };
    }
    for name in req.caps.iter() {
        if !offer.caps.contains(name) {
            return Negotiation::MissingCap(name);
        }
    }
    Negotiation::Satisfied
}

/// Errors from bounded list operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CapError {
    Duplicate,
    Full,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(major: u16, minor: u16, patch: u16) -> Version {
        Version::new(major, minor, patch)
    }

    fn caps(names: &[&'static str]) -> CapSet {
        let mut c = CapSet::default();
        for n in names {
            c.insert(n).unwrap();
        }
        c
    }

    #[test]
    fn satisfied_when_all_caps_present_and_version_met() {
        let req = Request {
            caps: caps(&["fs", "net"]),
            min_version: v(1, 2, 0),
        };
        let offer = Offer {
            caps: caps(&["fs", "net", "gpu"]),
            version: v(1, 3, 0),
        };
        assert_eq!(negotiate(&req, &offer), Negotiation::Satisfied);
        // Exact version also satisfies (>= semantics).
        let offer2 = Offer {
            caps: caps(&["fs", "net"]),
            version: v(1, 2, 0),
        };
        assert_eq!(negotiate(&req, &offer2), Negotiation::Satisfied);
    }

    #[test]
    fn missing_cap_is_reported() {
        let req = Request {
            caps: caps(&["fs", "net"]),
            min_version: v(0, 1, 0),
        };
        let offer = Offer {
            caps: caps(&["fs", "gpu"]),
            version: v(9, 0, 0),
        };
        assert_eq!(negotiate(&req, &offer), Negotiation::MissingCap("net"));
    }

    #[test]
    fn version_too_low_fails_closed_even_with_all_caps() {
        let req = Request {
            caps: caps(&["fs"]),
            min_version: v(1, 2, 0),
        };
        let offer = Offer {
            caps: caps(&["fs", "net"]),
            version: v(1, 1, 9),
        };
        assert_eq!(
            negotiate(&req, &offer),
            Negotiation::VersionTooLow { have: v(1, 1, 9), want: v(1, 2, 0) }
        );
        // Major bump wins over minor: ordering is lexicographic.
        let offer2 = Offer {
            caps: caps(&["fs"]),
            version: v(0, 9, 9),
        };
        assert!(matches!(
            negotiate(&req, &offer2),
            Negotiation::VersionTooLow { .. }
        ));
    }

    #[test]
    fn capset_duplicate_and_overflow_rejected() {
        let mut c = CapSet::default();
        assert_eq!(c.insert("a"), Ok(()));
        assert_eq!(c.insert("a"), Err(CapError::Duplicate));
        assert_eq!(c.len(), 1);
        for i in 0..MAX_CAPS - 1 {
            let name: &'static str = match i {
                0 => "b", 1 => "c", 2 => "d", 3 => "e", 4 => "f", 5 => "g", 6 => "h",
                _ => unreachable!(),
            };
            assert_eq!(c.insert(name), Ok(()));
        }
        assert_eq!(c.insert("i"), Err(CapError::Full));
        assert_eq!(c.len(), MAX_CAPS);
        assert!(c.contains("h"));
        assert!(!c.contains("i"));
    }

    #[test]
    fn empty_request_satisfied_by_any_offer() {
        let req = Request { caps: CapSet::default(), min_version: v(0, 0, 0) };
        let offer = Offer { caps: CapSet::default(), version: v(0, 0, 0) };
        assert_eq!(negotiate(&req, &offer), Negotiation::Satisfied);
        // But an empty offer still fails a non-empty request.
        let req2 = Request { caps: caps(&["fs"]), min_version: v(0, 0, 0) };
        assert_eq!(negotiate(&req2, &offer), Negotiation::MissingCap("fs"));
    }
}
