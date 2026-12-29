//! The Quarter account entitlement token and its offline check.
//!
//! The account server signs a small token. Each app checks the signature
//! offline against public keys built into the app, so it works on a plane.
//! After the last successful online check the app keeps its paid features for
//! a grace of N days (default 14) with no network, then asks to go online once.
//!
//! Token format (see README.md for the full spec):
//!
//! ```text
//! base64url(claims JSON) "." base64url(Ed25519 signature)
//! ```
//!
//! No padding. The signature covers the ASCII bytes of the first segment.
//!
//! No private key lives in this crate. [`BUILTIN_KEYS`] is empty until the
//! account server has a production key, so today every token is refused with
//! [`TokenError::UnknownKey`] unless the caller supplies a [`Keyring`].

pub mod licence;
mod plans;
pub mod signin;

pub use plans::{APPS, Plan, covers};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use ed25519_dalek::{Signature, VerifyingKey, PUBLIC_KEY_LENGTH, SIGNATURE_LENGTH};
use serde::{Deserialize, Serialize};

/// Seconds since the Unix epoch, UTC.
pub type UnixTime = u64;

pub const DAY: u64 = 24 * 60 * 60;

/// Days of offline grace after the last successful online check.
/// Guess: 14; the business model sets the real number.
pub const DEFAULT_GRACE_DAYS: u64 = 14;

/// How far the device clock may run behind the server before we call it
/// wrong. Five minutes.
pub const DEFAULT_CLOCK_SKEW: u64 = 5 * 60;

/// Longest token we will look at, in bytes. A real token is a few hundred.
pub const MAX_TOKEN_LEN: usize = 8 * 1024;

/// The signed claims. Field names are the wire names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claims {
    /// Opaque account id. Never an email or a name.
    pub sub: String,
    /// One of [`Plan`], by its id.
    pub plan: String,
    /// Feature flags the plan unlocks, for example `checkpoints.postgres`.
    pub features: Vec<String>,
    /// How many devices the plan allows. The server enforces it at sign-in;
    /// the app only shows it.
    pub devices: u32,
    /// When the server issued the token. Issuing counts as an online check.
    pub issued: UnixTime,
    /// Hard end of the token. No grace past this.
    pub expires: UnixTime,
    /// Which signing key signed it, so keys can rotate.
    pub key_id: String,
}

impl Claims {
    pub fn has(&self, feature: &str) -> bool {
        self.features.iter().any(|f| f == feature)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenError {
    /// Not two base64url segments, too long, padded, or a signature of the
    /// wrong length.
    Malformed(&'static str),
    /// The claims are not the JSON we expect, or do not make sense.
    BadClaims(String),
    /// No built-in public key has this key id.
    UnknownKey(String),
    /// The signature does not match the claims under that key.
    BadSignature,
}

/// A public key compiled into the app.
#[derive(Debug, Clone, Copy)]
pub struct BuiltinKey {
    pub key_id: &'static str,
    pub public_key: [u8; PUBLIC_KEY_LENGTH],
}

/// The production public keys, by key id.
///
/// Empty on purpose: the account server has no production key yet. When it
/// does, add its 32-byte public key here (public keys only; the private key
/// never enters this repository). Keep old keys here until every token they
/// signed has expired.
pub const BUILTIN_KEYS: &[BuiltinKey] = &[];

/// Public keys the app trusts, by key id.
#[derive(Debug, Clone, Default)]
pub struct Keyring {
    keys: Vec<(String, VerifyingKey)>,
}

impl Keyring {
    /// The keys compiled into the app ([`BUILTIN_KEYS`]).
    pub fn builtin() -> Self {
        let mut ring = Keyring::default();
        for k in BUILTIN_KEYS {
            // A bad built-in key is a build mistake; skip it so it can never
            // verify anything, rather than panic in a user's app.
            let _ = ring.add_bytes(k.key_id, &k.public_key);
        }
        ring
    }

    pub fn add(&mut self, key_id: &str, key: VerifyingKey) {
        self.keys.retain(|(id, _)| id != key_id);
        self.keys.push((key_id.to_string(), key));
    }

    /// Add a raw 32-byte public key. Refuses bytes that are not a valid
    /// point, and weak (small-order) keys.
    pub fn add_bytes(
        &mut self,
        key_id: &str,
        bytes: &[u8; PUBLIC_KEY_LENGTH],
    ) -> Result<(), TokenError> {
        let key = VerifyingKey::from_bytes(bytes)
            .map_err(|_| TokenError::Malformed("public key is not a valid Ed25519 point"))?;
        if key.is_weak() {
            return Err(TokenError::Malformed("public key is weak"));
        }
        self.add(key_id, key);
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    fn get(&self, key_id: &str) -> Option<&VerifyingKey> {
        self.keys.iter().find(|(id, _)| id == key_id).map(|(_, k)| k)
    }

    /// Check the token's form and signature. Says nothing about time; see
    /// [`check`] for that.
    pub fn verify(&self, token: &str) -> Result<Claims, TokenError> {
        if token.len() > MAX_TOKEN_LEN {
            return Err(TokenError::Malformed("token too long"));
        }
        let (claims_b64, sig_b64) =
            token.split_once('.').ok_or(TokenError::Malformed("missing '.'"))?;
        if claims_b64.is_empty() || sig_b64.is_empty() {
            return Err(TokenError::Malformed("empty segment"));
        }
        if sig_b64.contains('.') {
            return Err(TokenError::Malformed("more than two segments"));
        }
        let claims_json = URL_SAFE_NO_PAD
            .decode(claims_b64)
            .map_err(|_| TokenError::Malformed("claims are not base64url without padding"))?;
        let sig_bytes = URL_SAFE_NO_PAD
            .decode(sig_b64)
            .map_err(|_| TokenError::Malformed("signature is not base64url without padding"))?;
        let sig_bytes: [u8; SIGNATURE_LENGTH] = sig_bytes
            .try_into()
            .map_err(|_| TokenError::Malformed("signature is not 64 bytes"))?;
        let signature = Signature::from_bytes(&sig_bytes);

        // Parse before the signature only to learn key_id. Nothing parsed
        // here is trusted until the signature checks out.
        let claims: Claims = serde_json::from_slice(&claims_json)
            .map_err(|e| TokenError::BadClaims(e.to_string()))?;
        let key = self
            .get(&claims.key_id)
            .ok_or_else(|| TokenError::UnknownKey(claims.key_id.clone()))?;
        key.verify_strict(claims_b64.as_bytes(), &signature)
            .map_err(|_| TokenError::BadSignature)?;

        if claims.expires <= claims.issued {
            return Err(TokenError::BadClaims("expires is not after issued".into()));
        }
        Ok(claims)
    }
}

/// Make a token. Only for the account server, tools and tests; apps build
/// without the `issue` feature, so they hold no signing code.
#[cfg(any(test, feature = "issue"))]
pub fn issue(claims: &Claims, key: &ed25519_dalek::SigningKey) -> String {
    use ed25519_dalek::Signer as _;
    let json = serde_json::to_vec(claims).expect("claims always serialize");
    let claims_b64 = URL_SAFE_NO_PAD.encode(json);
    let sig = key.sign(claims_b64.as_bytes());
    format!("{claims_b64}.{}", URL_SAFE_NO_PAD.encode(sig.to_bytes()))
}

/// The time source, so tests can fix the clock.
pub trait Clock {
    fn now(&self) -> UnixTime;
}

pub struct FixedClock(pub UnixTime);

impl Clock for FixedClock {
    fn now(&self) -> UnixTime {
        self.0
    }
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> UnixTime {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Policy {
    /// Days the app may stay offline after the last successful online check.
    pub grace_days: u64,
    /// Seconds the device clock may run behind before we call it wrong.
    pub clock_skew: u64,
}

impl Default for Policy {
    fn default() -> Self {
        Policy { grace_days: DEFAULT_GRACE_DAYS, clock_skew: DEFAULT_CLOCK_SKEW }
    }
}

/// What the app may do right now. Free features work in every state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// Signed, in date, inside the offline grace. `offline_days_left` is whole
    /// days (rounded up) until the app must go online again.
    Active { claims: Claims, offline_days_left: u64 },
    /// The offline grace is used up. Paid features wait for one online check.
    NeedsOnlineCheck { claims: Claims },
    /// Past the token's `expires`. Sign in again.
    Expired { claims: Claims },
    /// The device clock is before the token was issued or before the last
    /// online check. Fix the clock or go online.
    ClockBehind { claims: Claims },
    /// The token did not check out.
    Invalid(TokenError),
}

impl Status {
    /// True only when the token is active and carries the feature.
    pub fn allows(&self, feature: &str) -> bool {
        matches!(self, Status::Active { claims, .. } if claims.has(feature))
    }

    pub fn claims(&self) -> Option<&Claims> {
        match self {
            Status::Active { claims, .. }
            | Status::NeedsOnlineCheck { claims }
            | Status::Expired { claims }
            | Status::ClockBehind { claims } => Some(claims),
            Status::Invalid(_) => None,
        }
    }
}

/// The offline check.
///
/// `last_online_check` is the server time of the last successful online
/// check, as the app stored it (use the time the server returned, not the
/// device clock). `None` means "never recorded"; the token's `issued` counts
/// as an online check either way, so the later of the two is used.
pub fn check(
    token: &str,
    keys: &Keyring,
    clock: &dyn Clock,
    last_online_check: Option<UnixTime>,
    policy: &Policy,
) -> Status {
    let claims = match keys.verify(token) {
        Ok(c) => c,
        Err(e) => return Status::Invalid(e),
    };
    let now = clock.now();
    let last = last_online_check.map_or(claims.issued, |t| t.max(claims.issued));

    if now.saturating_add(policy.clock_skew) < last {
        return Status::ClockBehind { claims };
    }
    if now >= claims.expires {
        return Status::Expired { claims };
    }
    let deadline = last.saturating_add(policy.grace_days.saturating_mul(DAY));
    if now >= deadline {
        return Status::NeedsOnlineCheck { claims };
    }
    let offline_days_left = (deadline - now).div_ceil(DAY);
    Status::Active { claims, offline_days_left }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::SigningKey;

    const ISSUED: UnixTime = 1_800_000_000;
    const EXPIRES: UnixTime = ISSUED + 365 * DAY;

    /// A throwaway keypair, made fresh for each test run.
    fn keypair() -> SigningKey {
        let mut seed = [0u8; 32];
        getrandom::getrandom(&mut seed).expect("os randomness");
        SigningKey::from_bytes(&seed)
    }

    fn hex<const N: usize>(s: &str) -> [u8; N] {
        let v: Vec<u8> = (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect();
        v.try_into().unwrap()
    }

    // RFC 8032, section 7.1, TEST 1. A known answer holds the signing code to the standard across upgrades of
    // ed25519-dalek and curve25519-dalek (RUSTSEC-2026-0620 moved them to 3.0 and 5.1).
    #[test]
    fn the_rfc_8032_answer_is_given() {
        use ed25519_dalek::{Signer as _, Verifier as _};
        let sk = SigningKey::from_bytes(&hex("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60"));
        assert_eq!(sk.verifying_key().to_bytes(), hex::<32>("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a"));
        let sig = sk.sign(b"");
        assert_eq!(sig.to_bytes(), hex::<64>("e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b"));
        sk.verifying_key().verify(b"", &sig).unwrap();
        sk.verifying_key().verify_strict(b"", &sig).unwrap();
        assert!(sk.verifying_key().verify_strict(b"x", &sig).is_err());
    }

    fn claims(key_id: &str) -> Claims {
        Claims {
            sub: "acct_7f3a9c".into(),
            plan: "premium".into(),
            features: vec!["checkpoints.postgres".into(), "runs.history".into()],
            devices: 3,
            issued: ISSUED,
            expires: EXPIRES,
            key_id: key_id.into(),
        }
    }

    fn ring(key_id: &str, sk: &SigningKey) -> Keyring {
        let mut r = Keyring::default();
        r.add(key_id, sk.verifying_key());
        r
    }

    struct Fixture {
        token: String,
        keys: Keyring,
    }

    fn fixture() -> Fixture {
        let sk = keypair();
        Fixture { token: issue(&claims("k1"), &sk), keys: ring("k1", &sk) }
    }

    fn at(f: &Fixture, now: UnixTime, last: Option<UnixTime>) -> Status {
        check(&f.token, &f.keys, &FixedClock(now), last, &Policy::default())
    }

    fn days_left(s: &Status) -> Option<u64> {
        match s {
            Status::Active { offline_days_left, .. } => Some(*offline_days_left),
            _ => None,
        }
    }

    // ---- format ----

    #[test]
    fn round_trip_and_wire_names() {
        let f = fixture();
        assert_eq!(f.keys.verify(&f.token).unwrap(), claims("k1"));

        let (seg1, seg2) = f.token.split_once('.').unwrap();
        assert!(!f.token.contains('='), "no padding");
        let json: serde_json::Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(seg1).unwrap()).unwrap();
        let mut names: Vec<_> = json.as_object().unwrap().keys().cloned().collect();
        names.sort();
        assert_eq!(names, ["devices", "expires", "features", "issued", "key_id", "plan", "sub"]);
        assert_eq!(URL_SAFE_NO_PAD.decode(seg2).unwrap().len(), 64);
    }

    #[test]
    fn signature_covers_the_ascii_claims_segment() {
        use ed25519_dalek::Verifier as _;
        let sk = keypair();
        let t = issue(&claims("k1"), &sk);
        let (seg1, seg2) = t.split_once('.').unwrap();
        let sig: [u8; 64] = URL_SAFE_NO_PAD.decode(seg2).unwrap().try_into().unwrap();
        sk.verifying_key().verify(seg1.as_bytes(), &Signature::from_bytes(&sig)).unwrap();
    }

    #[test]
    fn unknown_claims_are_ignored_but_still_signed() {
        let sk = keypair();
        let mut v = serde_json::to_value(claims("k1")).unwrap();
        v["seats"] = serde_json::json!(5);
        let seg1 = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&v).unwrap());
        let t = sign_segment(&seg1, &sk);
        assert_eq!(ring("k1", &sk).verify(&t).unwrap(), claims("k1"));
    }

    fn sign_segment(seg1: &str, sk: &SigningKey) -> String {
        use ed25519_dalek::Signer as _;
        format!("{seg1}.{}", URL_SAFE_NO_PAD.encode(sk.sign(seg1.as_bytes()).to_bytes()))
    }

    // ---- signature and keys ----

    #[test]
    fn tampered_claims_fail() {
        let f = fixture();
        let (_, sig) = f.token.split_once('.').unwrap();
        let mut c = claims("k1");
        c.plan = "team".into();
        c.devices = 99;
        let forged =
            format!("{}.{sig}", URL_SAFE_NO_PAD.encode(serde_json::to_vec(&c).unwrap()));
        assert_eq!(f.keys.verify(&forged), Err(TokenError::BadSignature));
    }

    #[test]
    fn flipped_signature_bit_fails() {
        let f = fixture();
        let (seg1, seg2) = f.token.split_once('.').unwrap();
        let mut sig = URL_SAFE_NO_PAD.decode(seg2).unwrap();
        sig[10] ^= 1;
        let t = format!("{seg1}.{}", URL_SAFE_NO_PAD.encode(sig));
        assert_eq!(f.keys.verify(&t), Err(TokenError::BadSignature));
    }

    #[test]
    fn other_key_with_same_id_fails() {
        let attacker = keypair();
        let f = fixture();
        let t = issue(&claims("k1"), &attacker);
        assert_eq!(f.keys.verify(&t), Err(TokenError::BadSignature));
    }

    #[test]
    fn unknown_key_id() {
        let sk = keypair();
        let t = issue(&claims("k9"), &sk);
        assert_eq!(ring("k1", &sk).verify(&t), Err(TokenError::UnknownKey("k9".into())));
    }

    #[test]
    fn rotation_two_keys() {
        let old = keypair();
        let new = keypair();
        let mut r = Keyring::default();
        r.add("k1", old.verifying_key());
        r.add("k2", new.verifying_key());
        assert!(r.verify(&issue(&claims("k1"), &old)).is_ok());
        assert!(r.verify(&issue(&claims("k2"), &new)).is_ok());
        // Right key id, wrong key: k2's id with k1's key.
        assert_eq!(r.verify(&issue(&claims("k2"), &old)), Err(TokenError::BadSignature));
    }

    #[test]
    fn builtin_keyring_is_empty_and_refuses() {
        assert!(Keyring::builtin().is_empty());
        let f = fixture();
        let s = check(&f.token, &Keyring::builtin(), &FixedClock(ISSUED), None, &Policy::default());
        assert_eq!(s, Status::Invalid(TokenError::UnknownKey("k1".into())));
    }

    #[test]
    fn weak_public_key_refused() {
        // The identity point (small order) is a valid encoding but weak.
        let mut identity = [0u8; 32];
        identity[0] = 1;
        let mut r = Keyring::default();
        assert!(r.add_bytes("k1", &identity).is_err());
        assert!(r.is_empty());
        let sk = keypair();
        assert!(r.add_bytes("k1", sk.verifying_key().as_bytes()).is_ok());
    }

    // ---- malformed input ----

    #[test]
    fn malformed_tokens() {
        let f = fixture();
        let (seg1, seg2) = f.token.split_once('.').unwrap();
        let cases: Vec<String> = vec![
            String::new(),
            "abc".into(),
            format!("{seg1}."),
            format!(".{seg2}"),
            format!("{seg1}.{seg2}.{seg2}"),
            format!("{seg1}=.{seg2}"),
            format!("{seg1}.{seg2}=="),
            format!("{seg1}.{}", &seg2[..20]),
            format!("{seg1}.!!!!"),
            format!("{}.{seg2}", "a".repeat(MAX_TOKEN_LEN)),
            format!("{}.{seg2}", seg1.replace('-', "+").replace('_', "/") + "+/"),
        ];
        for t in cases {
            assert!(
                matches!(f.keys.verify(&t), Err(TokenError::Malformed(_))),
                "should be malformed: {t:?}"
            );
        }
    }

    #[test]
    fn bad_claims_even_when_signed() {
        let sk = keypair();
        let r = ring("k1", &sk);
        let signed = |json: &str| sign_segment(&URL_SAFE_NO_PAD.encode(json), &sk);

        assert!(matches!(r.verify(&signed("{")), Err(TokenError::BadClaims(_))));
        assert!(matches!(r.verify(&signed(r#"{"sub":"a"}"#)), Err(TokenError::BadClaims(_))));

        // Duplicate field: serde refuses, so a second "plan" cannot sneak in.
        let mut v = serde_json::to_string(&claims("k1")).unwrap();
        v.insert_str(1, r#""plan":"team","#);
        assert!(matches!(r.verify(&signed(&v)), Err(TokenError::BadClaims(_))));

        let mut c = claims("k1");
        c.expires = c.issued;
        assert!(matches!(r.verify(&issue(&c, &sk)), Err(TokenError::BadClaims(_))));
    }

    // ---- offline grace, fixed clocks ----

    #[test]
    fn fresh_token_has_full_grace() {
        let f = fixture();
        let s = at(&f, ISSUED, None);
        assert_eq!(days_left(&s), Some(14));
        assert!(s.allows("checkpoints.postgres"));
        assert!(!s.allows("warehouse.snowflake"));
    }

    #[test]
    fn grace_counts_down_from_last_online_check() {
        let f = fixture();
        let last = ISSUED + 40 * DAY;
        assert_eq!(days_left(&at(&f, last, Some(last))), Some(14));
        assert_eq!(days_left(&at(&f, last + 1, Some(last))), Some(14));
        assert_eq!(days_left(&at(&f, last + DAY, Some(last))), Some(13));
        assert_eq!(days_left(&at(&f, last + 13 * DAY + 1, Some(last))), Some(1));
        assert_eq!(days_left(&at(&f, last + 14 * DAY - 1, Some(last))), Some(1));
        let s = at(&f, last + 14 * DAY, Some(last));
        assert!(matches!(s, Status::NeedsOnlineCheck { .. }));
        assert!(!s.allows("checkpoints.postgres"));
        assert_eq!(s.claims().unwrap().sub, "acct_7f3a9c");
    }

    #[test]
    fn online_check_restores_grace() {
        let f = fixture();
        let first = ISSUED + 10 * DAY;
        let now = first + 20 * DAY;
        assert!(matches!(at(&f, now, Some(first)), Status::NeedsOnlineCheck { .. }));
        assert_eq!(days_left(&at(&f, now, Some(now))), Some(14));
    }

    #[test]
    fn issued_counts_as_online_check() {
        let f = fixture();
        // A stored check older than the token does not shorten the grace.
        assert_eq!(days_left(&at(&f, ISSUED + DAY, Some(ISSUED - 100 * DAY))), Some(13));
        assert!(matches!(at(&f, ISSUED + 14 * DAY, None), Status::NeedsOnlineCheck { .. }));
    }

    #[test]
    fn custom_grace_days() {
        let f = fixture();
        let p7 = Policy { grace_days: 7, ..Policy::default() };
        let p0 = Policy { grace_days: 0, ..Policy::default() };
        let s = |t, p: &Policy| check(&f.token, &f.keys, &FixedClock(t), None, p);
        assert_eq!(days_left(&s(ISSUED, &p7)), Some(7));
        assert!(matches!(s(ISSUED + 7 * DAY, &p7), Status::NeedsOnlineCheck { .. }));
        assert!(matches!(s(ISSUED, &p0), Status::NeedsOnlineCheck { .. }));
        let huge = Policy { grace_days: u64::MAX, ..Policy::default() };
        assert!(matches!(s(EXPIRES - 1, &huge), Status::Active { .. }));
    }

    #[test]
    fn expiry_is_hard_even_inside_grace() {
        let f = fixture();
        let last = EXPIRES - DAY;
        assert!(matches!(at(&f, EXPIRES - 1, Some(last)), Status::Active { .. }));
        let s = at(&f, EXPIRES, Some(last));
        assert!(matches!(s, Status::Expired { .. }));
        assert!(!s.allows("checkpoints.postgres"));
    }

    #[test]
    fn clock_behind_is_caught() {
        let f = fixture();
        let last = ISSUED + 30 * DAY;
        let skew = DEFAULT_CLOCK_SKEW;
        assert!(matches!(at(&f, last - skew, Some(last)), Status::Active { .. }));
        assert!(matches!(at(&f, last - skew - 1, Some(last)), Status::ClockBehind { .. }));
        // Rolling the clock back to before issue cannot revive an expired token.
        assert!(matches!(at(&f, ISSUED - DAY, None), Status::ClockBehind { .. }));
        assert!(!at(&f, ISSUED - DAY, None).allows("checkpoints.postgres"));
    }

    #[test]
    fn invalid_token_has_no_claims() {
        let f = fixture();
        let s = check("nope", &f.keys, &FixedClock(ISSUED), None, &Policy::default());
        assert!(s.claims().is_none());
        assert!(!s.allows("checkpoints.postgres"));
    }
}
