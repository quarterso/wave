//! The licence of a person on this computer: one small file beside the settings, the same for all apps. Everything here
//! works without a network, and nothing here ever stops an app from opening a file.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{Clock, Keyring, Plan, Policy, Status, TokenError, UnixTime, check, covers};

const FILE: &str = "licence.json";
const DEVICE: &str = "device";

#[derive(Debug, Default, Serialize, Deserialize)]
struct Kept {
    token: String,
    /// The time of the server when it was asked last.
    #[serde(default)]
    checked: Option<UnixTime>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    None,
    /// It holds. `days` are left until the app wants to ask the server again.
    Good { plan: String, apps: String, until: UnixTime, days: u64 },
    GoOnline { plan: String },
    Ended { plan: String },
    ClockWrong,
    Bad(String),
}

impl Standing {
    /// One sentence for the person.
    pub fn say(&self) -> String {
        match self {
            Standing::None => "There is no licence on this computer.".into(),
            Standing::Good { plan, apps, days, .. } => format!("{plan}, for {apps}. It works for {days} more {} without a network.", if *days == 1 { "day" } else { "days" }),
            Standing::GoOnline { plan } => format!("{plan}. It was not checked for a while: go online once."),
            Standing::Ended { plan } => format!("{plan} has ended. Your files open as before."),
            Standing::ClockWrong => "The clock of this computer is behind. Set it right, and the licence holds again.".into(),
            Standing::Bad(e) => format!("The licence cannot be used: {e}."),
        }
    }
}

fn plan(id: &str) -> String {
    Plan::of(id).map_or_else(|| id.to_string(), |p| p.name().to_string())
}

fn read(status: Status) -> Standing {
    match status {
        Status::Active { claims, offline_days_left } => {
            let apps: Vec<&str> = crate::APPS.into_iter().filter(|a| covers(&claims, a)).collect();
            let apps = if apps.len() == crate::APPS.len() { "every app".into() } else if apps.is_empty() { "no app".into() } else { apps.join(" and ") };
            Standing::Good { plan: plan(&claims.plan), apps, until: claims.expires, days: offline_days_left }
        }
        Status::NeedsOnlineCheck { claims } => Standing::GoOnline { plan: plan(&claims.plan) },
        Status::Expired { claims } => Standing::Ended { plan: plan(&claims.plan) },
        Status::ClockBehind { .. } => Standing::ClockWrong,
        Status::Invalid(TokenError::UnknownKey(_)) => Standing::Bad("it is not one of Quarter, or the app is too old for it".into()),
        Status::Invalid(TokenError::BadSignature) => Standing::Bad("it was changed after it was signed".into()),
        Status::Invalid(_) => Standing::Bad("a part of it is missing".into()),
    }
}

/// What is on this computer. `dir` is the folder of the settings.
pub fn standing(dir: &Path, keys: &Keyring, clock: &dyn Clock) -> Standing {
    let Ok(text) = std::fs::read_to_string(dir.join(FILE)) else { return Standing::None };
    let Ok(k) = serde_json::from_str::<Kept>(&text) else { return Standing::Bad("its file is damaged".into()) };
    read(check(&k.token, keys, clock, k.checked, &Policy::default()))
}

/// Takes a licence that a person pasted. One that does not hold is refused, and what was there stays.
pub fn put(dir: &Path, token: &str, keys: &Keyring, clock: &dyn Clock) -> Result<Standing, String> {
    let token: String = token.split_whitespace().collect();
    let s = read(check(&token, keys, clock, None, &Policy::default()));
    if !matches!(s, Standing::Good { .. }) {
        return Err(s.say());
    }
    let text = serde_json::to_string(&Kept { token, checked: None }).map_err(|e| e.to_string())?;
    let (f, new) = (dir.join(FILE), dir.join(format!("{FILE}.new")));
    std::fs::create_dir_all(dir).and_then(|_| std::fs::write(&new, text)).and_then(|_| std::fs::rename(&new, &f)).map_err(|e| format!("It was not kept: {e}"))?;
    Ok(s)
}

pub fn remove(dir: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(dir.join(FILE)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// A number for this computer, so that a person can see and remove their devices. It is made by chance and says nothing
/// about the machine.
pub fn device(dir: &Path) -> std::io::Result<String> {
    let f = dir.join(DEVICE);
    if let Some(d) = std::fs::read_to_string(&f).ok().map(|d| d.trim().to_string()).filter(|d| d.len() == 32 && d.bytes().all(|b| b.is_ascii_hexdigit())) {
        return Ok(d);
    }
    let mut b = [0u8; 16];
    getrandom::getrandom(&mut b).map_err(|e| std::io::Error::other(e.to_string()))?;
    let d: String = b.iter().map(|b| format!("{b:02x}")).collect();
    std::fs::create_dir_all(dir)?;
    std::fs::write(f, &d)?;
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Claims, DAY, FixedClock, issue};

    #[test]
    fn a_licence_is_kept_and_read_without_a_network() {
        let dir = std::env::temp_dir().join(format!("quarter-licence-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut seed = [0u8; 32];
        getrandom::getrandom(&mut seed).unwrap();
        let key = ed25519_dalek::SigningKey::from_bytes(&seed);
        let mut keys = Keyring::default();
        keys.add("t", key.verifying_key());
        let t = 1_800_000_000;
        let make = |plan: Plan, app: Option<&str>| issue(&Claims { sub: "p1".into(), plan: plan.id().into(), features: plan.features(app), devices: 3, issued: t, expires: t + 365 * DAY, key_id: "t".into() }, &key);
        assert_eq!(standing(&dir, &keys, &FixedClock(t)), Standing::None);
        // Line breaks come along when somebody copies it from a mail.
        let token = make(Plan::App, Some("pilot"));
        let (a, b) = token.split_at(40);
        let s = put(&dir, &format!(" {a}\r\n{b}\n"), &keys, &FixedClock(t + DAY)).unwrap();
        assert_eq!(s.say(), "One app, for pilot. It works for 13 more days without a network.");
        assert_eq!(standing(&dir, &keys, &FixedClock(t + 20 * DAY)).say(), "One app. It was not checked for a while: go online once.");
        assert!(matches!(standing(&dir, &keys, &FixedClock(t + 400 * DAY)), Standing::Ended { .. }));
        assert_eq!(standing(&dir, &keys, &FixedClock(t - DAY)), Standing::ClockWrong);
        // Something else does not take its place.
        assert!(put(&dir, "nonsense", &keys, &FixedClock(t)).is_err());
        assert!(put(&dir, &make(Plan::All, None), &Keyring::default(), &FixedClock(t)).unwrap_err().contains("not one of Quarter"));
        assert!(matches!(standing(&dir, &keys, &FixedClock(t)), Standing::Good { .. }));
        remove(&dir).and_then(|_| remove(&dir)).unwrap();
        assert_eq!(standing(&dir, &keys, &FixedClock(t)), Standing::None);
        let d = device(&dir).unwrap();
        assert_eq!((d.len(), device(&dir).unwrap()), (32, d));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
