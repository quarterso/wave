//! The whole device sign-in against a running account service (`wrangler dev --local --env dev` in services/account).
//! Skipped unless QUARTER_ACCOUNT_URL names it, for example http://localhost:8787. It plays both sides: the app
//! (through the real HTTP transport) and the person in the browser (email link from the dev outbox, then Approve).
#![cfg(feature = "http")]

use quarter_account::signin::http::HttpTransport;
use quarter_account::signin::{Account, Error, MemoryStore, SecretStore};

struct Browser {
    base: String,
    agent: ureq::Agent,
    cookie: String,
    csrf: String,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).build().new_agent()
}

fn text(res: &mut ureq::http::Response<ureq::Body>) -> String {
    res.body_mut().read_to_string().unwrap()
}

impl Browser {
    /// Signs in by email link, as a person would, reading the link from the dev outbox.
    fn sign_in(base: &str, email: &str) -> Self {
        let agent = agent();
        let mut r = agent
            .post(&format!("{base}/auth/email/request"))
            .header("Content-Type", "application/json")
            .send(format!(r#"{{"email":"{email}"}}"#))
            .unwrap();
        assert_eq!(r.status(), 202, "{}", text(&mut r));
        let outbox: serde_json::Value = serde_json::from_str(&text(&mut agent.get(&format!("{base}/dev/outbox")).call().unwrap())).unwrap();
        let mail = outbox["outbox"].as_array().unwrap().iter().find(|m| m["to_addr"] == email).expect("the link was mailed");
        let body = mail["body"].as_str().unwrap();
        let token = &body[body.find("token=").unwrap() + 6..][..43];

        let r = agent
            .post(&format!("{base}/auth/verify"))
            .header("Origin", base)
            .send_form([("token", token)])
            .unwrap();
        assert_eq!(r.status(), 303);
        let cookie = r.headers().get("set-cookie").unwrap().to_str().unwrap().split(';').next().unwrap().to_owned();
        let me: serde_json::Value =
            serde_json::from_str(&text(&mut agent.get(&format!("{base}/api/me")).header("Cookie", &cookie).call().unwrap())).unwrap();
        let csrf = me["csrf_token"].as_str().unwrap().to_owned();
        Self { base: base.to_owned(), agent, cookie, csrf }
    }

    fn decide(&self, user_code: &str, action: &str) -> u16 {
        self.agent
            .post(&format!("{}/device/verify", self.base))
            .header("Origin", &self.base)
            .header("Cookie", &self.cookie)
            .send_form([("csrf", self.csrf.as_str()), ("user_code", user_code), ("action", action)])
            .unwrap()
            .status()
            .as_u16()
    }
}

fn base() -> Option<String> {
    std::env::var("QUARTER_ACCOUNT_URL").ok().filter(|u| !u.is_empty())
}

fn bearer_status(base: &str, token: &str) -> u16 {
    agent().get(&format!("{base}/api/me")).header("Authorization", &format!("Bearer {token}")).call().unwrap().status().as_u16()
}

#[test]
fn sign_in_use_and_sign_out_against_the_local_service() {
    let Some(base) = base() else {
        eprintln!("skipped: QUARTER_ACCOUNT_URL is not set");
        return;
    };
    let store = MemoryStore::default();
    let app = Account::new(&base, "voltage", HttpTransport::new(), &store).unwrap();
    assert!(!app.is_signed_in().unwrap());

    let mut code = app.start().unwrap();
    let person = Browser::sign_in(&base, "live-approve@example.com");
    assert_eq!(person.decide(&code.user_code, "approve"), 200);
    // Real seconds: the service counts the interval itself.
    app.wait(&mut code, &mut |d| std::thread::sleep(d)).unwrap();

    let token = app.token().unwrap().expect("the token is kept");
    assert_eq!(bearer_status(&base, &token), 200);

    app.sign_out().unwrap();
    assert_eq!(store.load().unwrap(), None);
    assert_eq!(bearer_status(&base, &token), 401, "the token was revoked on the service");
}

#[test]
fn a_denied_sign_in_keeps_nothing() {
    let Some(base) = base() else { return };
    let store = MemoryStore::default();
    let app = Account::new(&base, "pilot", HttpTransport::new(), &store).unwrap();
    let mut code = app.start().unwrap();
    let person = Browser::sign_in(&base, "live-deny@example.com");
    assert_eq!(person.decide(&code.user_code, "deny"), 200);
    assert_eq!(app.wait(&mut code, &mut |d| std::thread::sleep(d)), Err(Error::Denied));
    assert_eq!(store.load().unwrap(), None);
}

#[test]
fn polling_too_fast_is_told_to_slow_down() {
    let Some(base) = base() else { return };
    let app = Account::new(&base, "kernel", HttpTransport::new(), MemoryStore::default()).unwrap();
    let mut code = app.start().unwrap();
    let before = code.interval;
    assert_eq!(app.poll(&mut code).unwrap(), quarter_account::signin::Poll::Pending);
    assert_eq!(app.poll(&mut code).unwrap(), quarter_account::signin::Poll::SlowDown);
    assert_eq!(code.interval, before + 5);
}
