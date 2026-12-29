//! Signing in from a desktop app, by device code (RFC 8628), against the Quarter account service
//! (`services/account`).
//!
//! # The rule: no account, no network
//!
//! Every Quarter app works fully with no account. Opening, editing, saving and checking files never needs one, and
//! never waits for one. Nothing in this module reaches the network on its own:
//!
//! - [`Account::new`], [`Account::is_signed_in`] and [`Account::token`] only look at the base URL and the
//!   [`SecretStore`]. They never call the [`Transport`].
//! - Only [`Account::start`], [`Account::poll`], [`Account::wait`] and [`Account::sign_out`] make requests, and an
//!   app calls them only after the person asks to sign in or out.
//! - Nothing here runs on start-up, on a timer or in the background.
//!
//! The tests hold this with a transport that fails the test on any call.
//!
//! # Flow
//!
//! 1. [`Account::start`] asks for a device code. Show the person `user_code` and `verification_uri` (or open
//!    `verification_uri_complete` in their browser).
//! 2. They sign in there by email link and approve.
//! 3. [`Account::wait`] polls at the interval the server asks for, slowing down when told to, until the person
//!    approves, says no, or the code expires. On success the app token goes into the [`SecretStore`] (the OS
//!    keychain in an app, [`MemoryStore`] in tests). It is never written to a file by this module.
//! 4. [`Account::sign_out`] revokes the token on the server and removes it from the store.

use std::fmt;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::Deserialize;

/// Name under which an app keeps its token in the OS keychain.
pub const KEYCHAIN_SERVICE: &str = "so.quarter.account";

/// The apps the service knows as device clients: the same names as `CLIENTS` in services/account/src/config.ts.
pub const CLIENTS: [&str; 7] = ["voltage", "pilot", "statics", "kernel", "entropy", "hub", "wave"];

const DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";
/// RFC 8628 section 3.5: add this to the interval on `slow_down`.
const SLOW_DOWN_STEP: u64 = 5;
/// The longest a device code may live or an interval may be, whatever a server says.
const MAX_EXPIRES: u64 = 30 * 60;
const MAX_INTERVAL: u64 = 60;
const USER_CODE_LETTERS: &str = "BCDFGHJKLMNPQRSTVWXZ";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The base URL is not https (or http to this computer), or has a path, a query or a user in it.
    BadUrl(String),
    /// Not one of [`CLIENTS`].
    UnknownClient(String),
    /// The request did not reach the server, or no answer came.
    Network(String),
    /// The server answered something this client does not understand. Never holds a token.
    Protocol(String),
    /// The server refused, with its error code (RFC 6749 shape).
    Refused { status: u16, error: String },
    /// The person said no.
    Denied,
    /// The device code expired before the person approved. Start again.
    Expired,
    /// The keychain (or other store) failed.
    Store(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::BadUrl(u) => write!(f, "the account address is not usable: {u}"),
            Error::UnknownClient(c) => write!(f, "unknown app: {c}"),
            Error::Network(e) => write!(f, "could not reach the account service: {e}"),
            Error::Protocol(e) => write!(f, "the account service answered something unexpected: {e}"),
            Error::Refused { status, error } => write!(f, "the account service said no ({status} {error})"),
            Error::Denied => f.write_str("sign-in was denied in the browser"),
            Error::Expired => f.write_str("the sign-in code expired; start again"),
            Error::Store(e) => write!(f, "could not use the keychain: {e}"),
        }
    }
}

impl std::error::Error for Error {}

/// An HTTP answer: status and body text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub body: String,
}

/// How requests leave the app. The `http` feature has one over HTTPS ([`crate::signin::http::HttpTransport`]);
/// tests use a fake.
pub trait Transport {
    /// POSTs `form` as `application/x-www-form-urlencoded`, with `Authorization: Bearer` when `bearer` is given.
    /// Must not follow redirects. A 4xx or 5xx is a [`Reply`], not an error.
    fn post_form(&self, url: &str, form: &[(&str, &str)], bearer: Option<&str>) -> Result<Reply, Error>;
    /// GETs `url`, with `Authorization: Bearer` when `bearer` is given. Same rules as `post_form`.
    fn get(&self, url: &str, bearer: Option<&str>) -> Result<Reply, Error> {
        let _ = (url, bearer);
        Err(Error::Network("this transport cannot GET".into()))
    }
}

/// Where the app token is kept: the OS keychain in an app (feature `keychain`), memory in tests.
pub trait SecretStore {
    fn load(&self) -> Result<Option<String>, Error>;
    fn save(&self, secret: &str) -> Result<(), Error>;
    /// Removing what is not there is not an error.
    fn clear(&self) -> Result<(), Error>;
}

/// A store in memory, for tests. Never touches a file.
#[derive(Default)]
pub struct MemoryStore(Mutex<Option<String>>);

impl SecretStore for MemoryStore {
    fn load(&self) -> Result<Option<String>, Error> {
        Ok(self.0.lock().unwrap_or_else(PoisonError::into_inner).clone())
    }
    fn save(&self, secret: &str) -> Result<(), Error> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(secret.to_owned());
        Ok(())
    }
    fn clear(&self) -> Result<(), Error> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = None;
        Ok(())
    }
}

impl<S: SecretStore + ?Sized> SecretStore for &S {
    fn load(&self) -> Result<Option<String>, Error> {
        (**self).load()
    }
    fn save(&self, secret: &str) -> Result<(), Error> {
        (**self).save(secret)
    }
    fn clear(&self) -> Result<(), Error> {
        (**self).clear()
    }
}

impl<T: Transport + ?Sized> Transport for &T {
    fn post_form(&self, url: &str, form: &[(&str, &str)], bearer: Option<&str>) -> Result<Reply, Error> {
        (**self).post_form(url, form, bearer)
    }
    fn get(&self, url: &str, bearer: Option<&str>) -> Result<Reply, Error> {
        (**self).get(url, bearer)
    }
}

/// A device code from [`Account::start`]. Show `user_code` and `verification_uri`; keep the rest for polling.
#[derive(Clone, PartialEq, Eq)]
pub struct DeviceCode {
    device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub verification_uri_complete: Option<String>,
    /// Seconds the code lives.
    pub expires_in: u64,
    /// Seconds to wait between polls. Grows on `slow_down`.
    pub interval: u64,
}

impl fmt::Debug for DeviceCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeviceCode")
            .field("device_code", &"(hidden)")
            .field("user_code", &self.user_code)
            .field("verification_uri", &self.verification_uri)
            .field("expires_in", &self.expires_in)
            .field("interval", &self.interval)
            .finish()
    }
}

/// What one poll found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Poll {
    /// Not approved yet. Wait `interval` and poll again.
    Pending,
    /// Polled too fast. The interval was raised; wait that long.
    SlowDown,
    /// Approved. The token is in the store.
    SignedIn,
}

#[derive(Deserialize)]
struct CodeAnswer {
    device_code: String,
    user_code: String,
    verification_uri: String,
    verification_uri_complete: Option<String>,
    expires_in: u64,
    #[serde(default = "five")]
    interval: u64,
}

fn five() -> u64 {
    5
}

#[derive(Deserialize)]
struct TokenAnswer {
    access_token: String,
    token_type: String,
}

#[derive(Deserialize)]
struct MeAnswer {
    user: MeUser,
}

#[derive(Deserialize)]
struct MeUser {
    email: String,
}

#[derive(Deserialize)]
struct ErrorAnswer {
    error: String,
}

/// The account of one app on this computer.
pub struct Account<T: Transport, S: SecretStore> {
    base: String,
    client_id: String,
    transport: T,
    store: S,
}

/// `https://host[:port]`, or `http://localhost[:port]` / `http://127.0.0.1[:port]` for a service on this computer.
/// No path, query, fragment or user. A trailing slash is dropped.
pub fn check_base_url(url: &str) -> Result<String, Error> {
    let bad = || Error::BadUrl(url.chars().take(100).collect());
    let u = url.strip_suffix('/').unwrap_or(url);
    let (scheme, rest) = u.split_once("://").ok_or_else(bad)?;
    if rest.is_empty() || rest.contains(['/', '?', '#', '@', '\\', ' ']) || !rest.is_ascii() {
        return Err(bad());
    }
    let host = match rest.rsplit_once(':') {
        Some((h, port)) if !port.is_empty() && port.len() <= 5 && port.bytes().all(|b| b.is_ascii_digit()) => h,
        Some(_) => return Err(bad()),
        None => rest,
    };
    let host_ok = !host.is_empty() && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
    let local = host == "localhost" || host == "127.0.0.1";
    match scheme {
        "https" if host_ok => Ok(u.to_owned()),
        "http" if local => Ok(u.to_owned()),
        _ => Err(bad()),
    }
}

fn is_app_token(t: &str) -> bool {
    t.len() == 47 && t.starts_with("qat_") && t[4..].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn is_user_code(c: &str) -> bool {
    let b = c.as_bytes();
    b.len() == 9 && b[4] == b'-' && c.chars().enumerate().all(|(i, ch)| i == 4 || USER_CODE_LETTERS.contains(ch))
}

fn error_code(reply: &Reply) -> String {
    serde_json::from_str::<ErrorAnswer>(&reply.body)
        .map(|e| e.error.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(64).collect())
        .unwrap_or_else(|_| "unknown".to_owned())
}

impl<T: Transport, S: SecretStore> Account<T, S> {
    /// Checks the address and the app name. Makes no request.
    pub fn new(base_url: &str, client_id: &str, transport: T, store: S) -> Result<Self, Error> {
        let base = check_base_url(base_url)?;
        if !CLIENTS.contains(&client_id) {
            return Err(Error::UnknownClient(client_id.chars().take(40).collect()));
        }
        Ok(Self { base, client_id: client_id.to_owned(), transport, store })
    }

    /// Whether a token is kept for this service. Looks only at the store; the token may since have been revoked on
    /// the server.
    pub fn is_signed_in(&self) -> Result<bool, Error> {
        Ok(self.token()?.is_some())
    }

    /// The kept token, for an `Authorization: Bearer` header to this service. Looks only at the store. A token kept
    /// for another service address is never returned, so it is never sent anywhere else (review L7).
    pub fn token(&self) -> Result<Option<String>, Error> {
        Ok(self.store.load()?.and_then(|kept| match kept.split_once(' ') {
            Some((base, token)) if base == self.base && is_app_token(token) => Some(token.to_owned()),
            _ => None,
        }))
    }

    /// Asks the service for a device code. The first request this module ever makes.
    pub fn start(&self) -> Result<DeviceCode, Error> {
        let reply = self.transport.post_form(&format!("{}/device/code", self.base), &[("client_id", &self.client_id)], None)?;
        if reply.status != 200 {
            return Err(Error::Refused { status: reply.status, error: error_code(&reply) });
        }
        let a: CodeAnswer = serde_json::from_str(&reply.body).map_err(|_| Error::Protocol("the device code answer is not the expected JSON".into()))?;
        if a.device_code.is_empty() || a.device_code.len() > 256 || !a.device_code.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(Error::Protocol("the device code is not usable".into()));
        }
        if !is_user_code(&a.user_code) {
            return Err(Error::Protocol("the user code is not in the expected form".into()));
        }
        // The page the person is sent to must be on the service they chose, never another site.
        let page = format!("{}/device", self.base);
        if a.verification_uri != page {
            return Err(Error::Protocol("the verification page is not on the account service".into()));
        }
        let complete = a.verification_uri_complete.filter(|c| *c == format!("{page}?user_code={}", a.user_code));
        if a.expires_in == 0 || a.expires_in > MAX_EXPIRES {
            return Err(Error::Protocol("the code's lifetime is out of range".into()));
        }
        Ok(DeviceCode {
            device_code: a.device_code,
            user_code: a.user_code,
            verification_uri: a.verification_uri,
            verification_uri_complete: complete,
            expires_in: a.expires_in,
            interval: a.interval.clamp(1, MAX_INTERVAL),
        })
    }

    /// Polls once. On `slow_down` raises `code.interval` by 5 seconds. On success keeps the token in the store.
    pub fn poll(&self, code: &mut DeviceCode) -> Result<Poll, Error> {
        let reply = self.transport.post_form(
            &format!("{}/device/token", self.base),
            &[("grant_type", DEVICE_GRANT), ("device_code", &code.device_code), ("client_id", &self.client_id)],
            None,
        )?;
        if reply.status == 200 {
            let a: TokenAnswer = serde_json::from_str(&reply.body).map_err(|_| Error::Protocol("the token answer is not the expected JSON".into()))?;
            if !a.token_type.eq_ignore_ascii_case("bearer") || !is_app_token(&a.access_token) {
                return Err(Error::Protocol("the token is not in the expected form".into()));
            }
            // Kept with the address of the service it belongs to.
            self.store.save(&format!("{} {}", self.base, a.access_token))?;
            return Ok(Poll::SignedIn);
        }
        match error_code(&reply).as_str() {
            "authorization_pending" => Ok(Poll::Pending),
            "slow_down" => {
                code.interval = (code.interval + SLOW_DOWN_STEP).min(MAX_INTERVAL);
                Ok(Poll::SlowDown)
            }
            "access_denied" => Err(Error::Denied),
            "expired_token" => Err(Error::Expired),
            other => Err(Error::Refused { status: reply.status, error: other.to_owned() }),
        }
    }

    /// Polls until the person decides or the code expires. `sleep` waits; tests pass one that only counts.
    /// Each wait is the current interval, so a `slow_down` makes every later wait longer.
    pub fn wait(&self, code: &mut DeviceCode, sleep: &mut dyn FnMut(Duration)) -> Result<(), Error> {
        let mut waited = 0;
        loop {
            if waited >= code.expires_in {
                return Err(Error::Expired);
            }
            sleep(Duration::from_secs(code.interval));
            waited += code.interval;
            match self.poll(code)? {
                Poll::SignedIn => return Ok(()),
                Poll::Pending | Poll::SlowDown => {}
            }
        }
    }

    /// The email of the person signed in, asked of the service with the kept token. Without a token, no request.
    pub fn me(&self) -> Result<Option<String>, Error> {
        let Some(token) = self.token()? else { return Ok(None) };
        let reply = self.transport.get(&format!("{}/api/me", self.base), Some(&token))?;
        if reply.status != 200 {
            return Err(Error::Refused { status: reply.status, error: error_code(&reply) });
        }
        let a: MeAnswer = serde_json::from_str(&reply.body).map_err(|_| Error::Protocol("the answer about you is not the expected JSON".into()))?;
        Ok(Some(a.user.email.chars().filter(|c| !c.is_control()).take(254).collect()))
    }

    /// Revokes the token on the service, then removes it here. The local token is removed even when the service
    /// cannot be reached: signing out on this computer never depends on the network. Without a token, no request.
    pub fn sign_out(&self) -> Result<(), Error> {
        let Some(token) = self.token()? else { return Ok(()) };
        let revoked = self.transport.post_form(&format!("{}/api/tokens/current/revoke", self.base), &[], Some(&token));
        self.store.clear()?;
        match revoked {
            Ok(r) if r.status == 204 || r.status == 401 => Ok(()),
            Ok(r) => Err(Error::Refused { status: r.status, error: error_code(&r) }),
            Err(e) => Err(e),
        }
    }
}

/// The token in the OS keychain: Keychain Services on macOS, Credential Manager on Windows, the Secret Service on
/// Linux. Through the `keyring` crate.
#[cfg(feature = "keychain")]
pub mod keychain {
    use super::{Error, KEYCHAIN_SERVICE, SecretStore};

    pub struct Keychain {
        entry: keyring::Entry,
    }

    impl Keychain {
        /// One entry per app and service address (`voltage@account.quarter.so`), so signing out of one app leaves
        /// the others signed in, and a token for one service is never read for another (review L7).
        pub fn new(client_id: &str, base_url: &str) -> Result<Self, Error> {
            let base = super::check_base_url(base_url)?;
            let host = base.split_once("://").map_or(base.as_str(), |(_, h)| h);
            let entry = keyring::Entry::new(KEYCHAIN_SERVICE, &format!("{client_id}@{host}")).map_err(|e| Error::Store(e.to_string()))?;
            Ok(Self { entry })
        }
    }

    impl SecretStore for Keychain {
        fn load(&self) -> Result<Option<String>, Error> {
            match self.entry.get_password() {
                Ok(s) => Ok(Some(s)),
                Err(keyring::Error::NoEntry) => Ok(None),
                Err(e) => Err(Error::Store(e.to_string())),
            }
        }
        fn save(&self, secret: &str) -> Result<(), Error> {
            self.entry.set_password(secret).map_err(|e| Error::Store(e.to_string()))
        }
        fn clear(&self) -> Result<(), Error> {
            match self.entry.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(e) => Err(Error::Store(e.to_string())),
            }
        }
    }
}

/// Requests through `ureq`: HTTPS with rustls (aws-lc-rs) and the webpki roots under `http`, plain HTTP to this computer
/// only under `http-local`. No redirects, 15 second limit.
#[cfg(any(feature = "http", feature = "http-local"))]
pub mod http {
    use std::time::Duration;

    use super::{Error, Reply, Transport};

    pub struct HttpTransport {
        agent: ureq::Agent,
    }

    impl Default for HttpTransport {
        fn default() -> Self {
            Self::new()
        }
    }

    impl HttpTransport {
        pub fn new() -> Self {
            let agent = ureq::Agent::config_builder()
                .http_status_as_error(false)
                .max_redirects(0)
                .timeout_global(Some(Duration::from_secs(15)))
                .user_agent("quarter-account/0")
                .build()
                .new_agent();
            Self { agent }
        }
    }

    impl Transport for HttpTransport {
        fn post_form(&self, url: &str, form: &[(&str, &str)], bearer: Option<&str>) -> Result<Reply, Error> {
            let mut req = self.agent.post(url).header("Accept", "application/json");
            if let Some(t) = bearer {
                req = req.header("Authorization", format!("Bearer {t}"));
            }
            let mut res = req.send_form(form.iter().copied()).map_err(|e| Error::Network(e.to_string()))?;
            let status = res.status().as_u16();
            let body = res.body_mut().with_config().limit(64 * 1024).read_to_string().map_err(|e| Error::Network(e.to_string()))?;
            Ok(Reply { status, body })
        }

        fn get(&self, url: &str, bearer: Option<&str>) -> Result<Reply, Error> {
            let mut req = self.agent.get(url).header("Accept", "application/json");
            if let Some(t) = bearer {
                req = req.header("Authorization", format!("Bearer {t}"));
            }
            let mut res = req.call().map_err(|e| Error::Network(e.to_string()))?;
            let status = res.status().as_u16();
            let body = res.body_mut().with_config().limit(64 * 1024).read_to_string().map_err(|e| Error::Network(e.to_string()))?;
            Ok(Reply { status, body })
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;

    use super::*;

    const BASE: &str = "https://account.quarter.example";
    const TOKEN: &str = "qat_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

    /// How a token for BASE is kept in the store.
    fn kept() -> String {
        format!("{BASE} {TOKEN}")
    }

    /// Fails the test on any request: proves a code path stays off the network.
    struct NoNetwork;
    impl Transport for NoNetwork {
        fn post_form(&self, url: &str, _: &[(&str, &str)], _: Option<&str>) -> Result<Reply, Error> {
            panic!("a request was made without the person signing in: {url}");
        }
        fn get(&self, url: &str, _: Option<&str>) -> Result<Reply, Error> {
            panic!("a request was made without the person signing in: {url}");
        }
    }

    /// One request: URL, form fields, bearer token.
    type Asked = (String, Vec<(String, String)>, Option<String>);

    /// Answers from a script and records what was asked.
    #[derive(Default)]
    struct Script {
        answers: RefCell<VecDeque<Result<Reply, Error>>>,
        asked: RefCell<Vec<Asked>>,
    }
    impl Script {
        fn with(answers: Vec<(u16, &str)>) -> Self {
            let s = Self::default();
            for (status, body) in answers {
                s.answers.borrow_mut().push_back(Ok(Reply { status, body: body.to_owned() }));
            }
            s
        }
        fn urls(&self) -> Vec<String> {
            self.asked.borrow().iter().map(|a| a.0.clone()).collect()
        }
    }
    impl Transport for Script {
        fn post_form(&self, url: &str, form: &[(&str, &str)], bearer: Option<&str>) -> Result<Reply, Error> {
            self.asked.borrow_mut().push((
                url.to_owned(),
                form.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect(),
                bearer.map(str::to_owned),
            ));
            self.answers.borrow_mut().pop_front().expect("no scripted answer left")
        }
        fn get(&self, url: &str, bearer: Option<&str>) -> Result<Reply, Error> {
            self.post_form(url, &[], bearer)
        }
    }

    fn code_json() -> String {
        format!(
            r#"{{"device_code":"dc_123","user_code":"BCDF-GHJK","verification_uri":"{BASE}/device","verification_uri_complete":"{BASE}/device?user_code=BCDF-GHJK","expires_in":600,"interval":5}}"#
        )
    }

    fn token_json() -> String {
        format!(r#"{{"access_token":"{TOKEN}","token_type":"Bearer","expires_in":7776000}}"#)
    }

    const PENDING: &str = r#"{"error":"authorization_pending","error_description":"Waiting"}"#;
    const SLOW: &str = r#"{"error":"slow_down","error_description":"Slower"}"#;

    #[test]
    fn with_no_account_nothing_reaches_the_network() {
        let store = MemoryStore::default();
        let a = Account::new(BASE, "voltage", NoNetwork, &store).unwrap();
        assert!(!a.is_signed_in().unwrap());
        assert_eq!(a.token().unwrap(), None);
        a.sign_out().unwrap();
        assert!(!a.is_signed_in().unwrap());
    }

    #[test]
    fn a_kept_token_is_read_without_the_network() {
        let store = MemoryStore::default();
        store.save(&kept()).unwrap();
        let a = Account::new(BASE, "pilot", NoNetwork, &store).unwrap();
        assert!(a.is_signed_in().unwrap());
        assert_eq!(a.token().unwrap().as_deref(), Some(TOKEN));
    }

    #[test]
    fn start_poll_and_keep_the_token() {
        let store = MemoryStore::default();
        let net = Script::with(vec![(200, &code_json()), (400, PENDING), (200, &token_json())]);
        let a = Account::new(BASE, "statics", &net, &store).unwrap();
        let mut code = a.start().unwrap();
        assert_eq!(code.user_code, "BCDF-GHJK");
        assert_eq!(code.verification_uri, format!("{BASE}/device"));
        assert_eq!(code.verification_uri_complete.as_deref(), Some(&*format!("{BASE}/device?user_code=BCDF-GHJK")));
        assert!(!format!("{code:?}").contains("dc_123"), "the device code stays out of logs");
        let mut slept = Vec::new();
        a.wait(&mut code, &mut |d| slept.push(d.as_secs())).unwrap();
        assert_eq!(slept, vec![5, 5]);
        assert_eq!(store.load().unwrap(), Some(kept()));
        assert_eq!(net.urls(), vec![format!("{BASE}/device/code"), format!("{BASE}/device/token"), format!("{BASE}/device/token")]);
        let asked = net.asked.borrow();
        assert_eq!(asked[0].1, vec![("client_id".to_owned(), "statics".to_owned())]);
        assert_eq!(asked[1].1[0], ("grant_type".to_owned(), DEVICE_GRANT.to_owned()));
        assert_eq!(asked[1].1[1], ("device_code".to_owned(), "dc_123".to_owned()));
        assert!(asked.iter().all(|a| a.2.is_none()), "no bearer before there is a token");
    }

    #[test]
    fn slow_down_adds_five_seconds_to_every_later_wait() {
        let store = MemoryStore::default();
        let net = Script::with(vec![(200, &code_json()), (400, SLOW), (400, PENDING), (400, SLOW), (200, &token_json())]);
        let a = Account::new(BASE, "kernel", &net, &store).unwrap();
        let mut code = a.start().unwrap();
        let mut slept = Vec::new();
        a.wait(&mut code, &mut |d| slept.push(d.as_secs())).unwrap();
        assert_eq!(slept, vec![5, 10, 10, 15]);
        assert_eq!(code.interval, 15);
    }

    #[test]
    fn denied_and_expired_end_the_wait_without_a_token() {
        for (body, want) in [(r#"{"error":"access_denied"}"#, Error::Denied), (r#"{"error":"expired_token"}"#, Error::Expired)] {
            let store = MemoryStore::default();
            let net = Script::with(vec![(200, &code_json()), (400, PENDING), (400, body)]);
            let a = Account::new(BASE, "entropy", &net, &store).unwrap();
            let mut code = a.start().unwrap();
            assert_eq!(a.wait(&mut code, &mut |_| {}), Err(want));
            assert_eq!(store.load().unwrap(), None);
        }
    }

    #[test]
    fn the_wait_ends_when_the_code_runs_out_even_if_the_server_keeps_saying_pending() {
        let store = MemoryStore::default();
        let mut answers = vec![(200, code_json())];
        answers.extend((0..200).map(|_| (400, PENDING.to_owned())));
        let net = Script::with(answers.iter().map(|(s, b)| (*s, b.as_str())).collect());
        let a = Account::new(BASE, "voltage", &net, &store).unwrap();
        let mut code = a.start().unwrap();
        let mut polls = 0;
        assert_eq!(a.wait(&mut code, &mut |_| polls += 1), Err(Error::Expired));
        assert_eq!(polls, 600 / 5);
    }

    #[test]
    fn a_revoked_or_unknown_code_is_reported() {
        let store = MemoryStore::default();
        let net = Script::with(vec![(200, &code_json()), (400, r#"{"error":"invalid_grant"}"#)]);
        let a = Account::new(BASE, "voltage", &net, &store).unwrap();
        let mut code = a.start().unwrap();
        assert_eq!(a.poll(&mut code), Err(Error::Refused { status: 400, error: "invalid_grant".into() }));
    }

    #[test]
    fn sign_out_revokes_on_the_server_and_forgets_the_token() {
        let store = MemoryStore::default();
        store.save(&kept()).unwrap();
        let net = Script::with(vec![(204, "")]);
        let a = Account::new(BASE, "voltage", &net, &store).unwrap();
        a.sign_out().unwrap();
        assert_eq!(store.load().unwrap(), None);
        let asked = net.asked.borrow();
        assert_eq!(asked[0].0, format!("{BASE}/api/tokens/current/revoke"));
        assert_eq!(asked[0].2.as_deref(), Some(TOKEN));
    }

    #[test]
    fn sign_out_forgets_the_token_even_offline_or_when_it_was_revoked_already() {
        let store = MemoryStore::default();
        store.save(&kept()).unwrap();
        let net = Script::default();
        net.answers.borrow_mut().push_back(Err(Error::Network("offline".into())));
        let a = Account::new(BASE, "voltage", &net, &store).unwrap();
        assert_eq!(a.sign_out(), Err(Error::Network("offline".into())));
        assert_eq!(store.load().unwrap(), None);

        store.save(&kept()).unwrap();
        let net = Script::with(vec![(401, r#"{"error":"invalid_token"}"#)]);
        Account::new(BASE, "voltage", &net, &store).unwrap().sign_out().unwrap();
        assert_eq!(store.load().unwrap(), None);
    }

    #[test]
    fn refuses_a_verification_page_on_another_site() {
        let evil = code_json().replace(&format!("\"verification_uri\":\"{BASE}/device\""), "\"verification_uri\":\"https://evil.example/device\"");
        let net = Script::with(vec![(200, &evil)]);
        let a = Account::new(BASE, "voltage", &net, MemoryStore::default()).unwrap();
        assert!(matches!(a.start(), Err(Error::Protocol(_))));
    }

    #[test]
    fn drops_a_complete_uri_that_does_not_match() {
        let odd = code_json().replace("?user_code=BCDF-GHJK", "?user_code=ZZZZ-ZZZZ");
        let net = Script::with(vec![(200, &odd)]);
        let a = Account::new(BASE, "voltage", &net, MemoryStore::default()).unwrap();
        assert_eq!(a.start().unwrap().verification_uri_complete, None);
    }

    #[test]
    fn refuses_odd_answers() {
        for body in [
            "not json".to_owned(),
            code_json().replace("BCDF-GHJK", "AEIO-UAEI"),
            code_json().replace("\"expires_in\":600", "\"expires_in\":999999"),
            code_json().replace("\"device_code\":\"dc_123\"", "\"device_code\":\"\""),
        ] {
            let net = Script::with(vec![(200, &body)]);
            let a = Account::new(BASE, "voltage", &net, MemoryStore::default()).unwrap();
            assert!(matches!(a.start(), Err(Error::Protocol(_))), "{body}");
        }
        let store = MemoryStore::default();
        let net = Script::with(vec![(200, &code_json()), (200, r#"{"access_token":"not-a-token","token_type":"Bearer"}"#)]);
        let a = Account::new(BASE, "voltage", &net, &store).unwrap();
        let mut code = a.start().unwrap();
        assert!(matches!(a.poll(&mut code), Err(Error::Protocol(_))));
        assert_eq!(store.load().unwrap(), None);
    }

    #[test]
    fn a_refusal_of_the_start_is_reported() {
        let net = Script::with(vec![(429, r#"{"error":"rate_limited"}"#)]);
        let a = Account::new(BASE, "voltage", &net, MemoryStore::default()).unwrap();
        assert_eq!(a.start().unwrap_err(), Error::Refused { status: 429, error: "rate_limited".into() });
    }

    #[test]
    fn the_interval_from_a_server_is_kept_in_range() {
        let net = Script::with(vec![(200, &code_json().replace("\"interval\":5", "\"interval\":0"))]);
        let a = Account::new(BASE, "voltage", &net, MemoryStore::default()).unwrap();
        assert_eq!(a.start().unwrap().interval, 1);
        let net = Script::with(vec![(200, &code_json().replace(",\"interval\":5", ""))]);
        let a = Account::new(BASE, "voltage", &net, MemoryStore::default()).unwrap();
        assert_eq!(a.start().unwrap().interval, 5);
    }

    #[test]
    fn base_urls() {
        for ok in ["https://account.quarter.so", "https://account.quarter.so/", "https://a.b:8443", "http://localhost:8787", "http://127.0.0.1:8787"] {
            assert!(check_base_url(ok).is_ok(), "{ok}");
        }
        for bad in [
            "http://account.quarter.so",
            "ftp://x.y",
            "https://",
            "https://a.b/path",
            "https://a.b?x=1",
            "https://user@a.b",
            "https://a.b:port",
            "http://localhost.evil.example",
            "https://a b",
            "account.quarter.so",
        ] {
            assert!(check_base_url(bad).is_err(), "{bad}");
        }
        assert_eq!(check_base_url("https://a.b/").unwrap(), "https://a.b");
    }

    #[test]
    fn unknown_apps_are_refused() {
        assert!(matches!(Account::new(BASE, "photoshop", NoNetwork, MemoryStore::default()), Err(Error::UnknownClient(_))));
    }

    #[test]
    fn a_token_kept_for_another_service_is_never_sent_there() {
        let store = MemoryStore::default();
        let net = Script::with(vec![(200, &code_json()), (200, &token_json())]);
        let a = Account::new(BASE, "voltage", &net, &store).unwrap();
        let mut code = a.start().unwrap();
        a.wait(&mut code, &mut |_| {}).unwrap();
        assert!(a.is_signed_in().unwrap());

        let b = Account::new("https://other.example", "voltage", NoNetwork, &store).unwrap();
        assert!(!b.is_signed_in().unwrap());
        assert_eq!(b.token().unwrap(), None);
        b.sign_out().unwrap();
        assert_eq!(a.token().unwrap().as_deref(), Some(TOKEN), "signing out of another service leaves this one alone");
    }

    #[test]
    fn asking_who_is_signed_in_makes_no_request_without_a_token() {
        let store = MemoryStore::default();
        let a = Account::new(BASE, "kernel", NoNetwork, &store).unwrap();
        assert_eq!(a.me().unwrap(), None);
    }

    #[test]
    fn asking_who_is_signed_in_sends_the_token_only_to_its_own_service() {
        let store = MemoryStore::default();
        store.save(&kept()).unwrap();
        let s = Script::with(vec![(200, r#"{"user":{"id":"u1","email":"a@b.example"},"via":"token","client_id":"kernel"}"#)]);
        let a = Account::new(BASE, "kernel", &s, &store).unwrap();
        assert_eq!(a.me().unwrap().as_deref(), Some("a@b.example"));
        assert_eq!(s.urls(), vec![format!("{BASE}/api/me")]);
        assert_eq!(s.asked.borrow()[0].2.as_deref(), Some(TOKEN));
    }

    #[test]
    fn a_revoked_token_is_a_refusal_not_a_name() {
        let store = MemoryStore::default();
        store.save(&kept()).unwrap();
        let s = Script::with(vec![(401, r#"{"error":"unauthorized"}"#)]);
        let a = Account::new(BASE, "kernel", &s, &store).unwrap();
        assert!(matches!(a.me(), Err(Error::Refused { status: 401, .. })));
    }
}
