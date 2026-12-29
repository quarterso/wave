//! Settings for every Quarter app. What a person sets once for all of them (light or dark, text size, keys) is in
//! one shared file; what only one app has is in that app's own. Both are plain JSON that a person can edit, and
//! what Kernel or Voltage does not know in them is kept.
//!
//! The list of settings is data. The settings window, the command line and the help page all read the same list.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// The same in every Quarter app.
    Suite,
    App,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Control {
    Switch { on: bool },
    /// The value that is written, and what a person reads. The first is the one used until something is picked.
    Choice(&'static [(&'static str, &'static str)]),
    Number { start: i64, least: i64, most: i64, unit: &'static str },
    /// Empty until something is written. The text is the hint in the empty box.
    Text { hint: &'static str },
    /// Not a value: a button, with the name of what it does.
    Button { label: &'static str, action: &'static str },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Item {
    /// "terminal.shell". A button has one too, to be found by.
    pub key: &'static str,
    pub title: &'static str,
    pub about: &'static str,
    pub scope: Scope,
    pub control: Control,
}

impl Item {
    /// Does it hold for every Quarter app? The settings window marks such a one. The size of code text and the preset
    /// of keys are in the shared file, and Kernel alone reads them.
    pub fn for_all_apps(&self) -> bool {
        self.scope == Scope::Suite && !matches!(self.key, "text.size" | "keys")
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Section {
    pub title: &'static str,
    pub items: &'static [Item],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Page {
    pub id: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    pub sections: &'static [Section],
}

const fn item(key: &'static str, title: &'static str, about: &'static str, control: Control) -> Item {
    Item { key, title, about, scope: Scope::Suite, control }
}

const THEME: Section = Section { title: "Theme", items: &[item("look", "Light or dark", "The same in every Quarter app.", Control::Choice(&[("light", "Light"), ("dark", "Dark"), ("system", "Like this computer")]))] };
const TEXT: Section = Section { title: "Text", items: &[item("text.size", "Size of code and terminal text", "In pixels. Menus keep their size.", Control::Number { start: 13, least: 9, most: 28, unit: "px" })] };
const MOTION: Section = Section { title: "Motion", items: &[item("motion", "Moving panels", "Less motion opens them at once.", Control::Choice(&[("system", "Like this computer"), ("less", "Less"), ("full", "Full")]))] };
const PRESET: Section = Section { title: "Shortcuts", items: &[item("keys", "The shortcuts your hands know", "Cursor and Windsurf use those of VS Code. Yours, below, come first.", Control::Choice(&[("kernel", "Quarter"), ("vscode", "VS Code"), ("jetbrains", "JetBrains")]))] };

const fn look(sections: &'static [Section]) -> Page {
    Page { id: "look", title: "Appearance", icon: "palette", sections }
}

/// The page of the keys. Every app has it: under its sections stands each command with its keys.
const fn keys(sections: &'static [Section]) -> Page {
    Page { id: "keys", title: "Keys", icon: "keyboard", sections }
}

/// The pages of Kernel, which reads every one of these.
pub const SHARED: &[Page] = &[look(&[THEME, TEXT, MOTION]), keys(&[PRESET])];

/// The pages of every other app. It has no size of code text and no preset of keys, so it does not offer them.
const OTHERS: &[Page] = &[look(&[THEME, MOTION]), keys(&[])];

/// The values: what is in the two files, over what each setting starts as.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Settings {
    pub pages: Vec<Page>,
    suite: Store,
    app: Store,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Store {
    file: Option<PathBuf>,
    values: Map<String, Value>,
    /// The file is there and cannot be used: why. It is left as it is, so nothing a person wrote is lost.
    broken: Option<&'static str>,
}

impl Store {
    fn read(file: Option<PathBuf>) -> Store {
        let (values, broken) = match file.as_ref().map(std::fs::read_to_string) {
            None => (Map::new(), None),
            Some(Ok(t)) if t.trim().is_empty() => (Map::new(), None),
            Some(Ok(t)) => serde_json::from_str(&t).map_or_else(|_| (Map::new(), Some("is not valid JSON")), |v| (v, None)),
            // Only a file that is not there counts as empty. Any other one holds something, and the next change would write over it.
            Some(Err(e)) => (Map::new(), why_unread(e.kind())),
        };
        Store { file, values, broken }
    }

    /// Reads the file again first, so a change that another app just made stays.
    fn set(&mut self, key: &str, value: Option<Value>) -> Result<(), String> {
        if let Some(f) = self.file.clone() {
            *self = Store::read(Some(f));
        }
        match value {
            Some(v) => self.values.insert(key.into(), v),
            None => self.values.shift_remove(key),
        };
        let Some(f) = &self.file else { return Ok(()) };
        if let Some(why) = self.broken {
            return Err(format!("{} {why}, so nothing was written to it. Fix or delete it first.", f.display()));
        }
        write(f, &format!("{:#}\n", Value::Object(self.values.clone()))).map_err(|e| format!("{}: {e}", f.display()))
    }
}

/// Why a settings file that could not be read is not used. None when there is none.
fn why_unread(e: std::io::ErrorKind) -> Option<&'static str> {
    match e {
        std::io::ErrorKind::NotFound => None,
        std::io::ErrorKind::InvalidData => Some("is not saved as UTF-8"),
        _ => Some("cannot be read now"),
    }
}

/// A reader sees the old file or the new one, never half of one.
fn write(file: &Path, text: &str) -> std::io::Result<()> {
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d)?;
    }
    let half = file.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&half, text)?;
    std::fs::rename(&half, file)
}

impl Settings {
    /// `dir` is the Quarter folder; the app's own folder is in it. Without one, nothing is kept.
    pub fn open(dir: Option<&Path>, app: &str, own: &[Page]) -> Settings {
        let suite = dir.map(|d| d.join("settings.json"));
        let mine = dir.map(|d| d.join(app).join("settings.json"));
        let shared = if app == "Kernel" { SHARED } else { OTHERS };
        Settings { pages: shared.iter().chain(own).copied().collect(), suite: Store::read(suite), app: Store::read(mine) }
    }

    /// What another app or a person changed in the files. True when something is different now.
    pub fn reload(&mut self) -> bool {
        let now = Settings { pages: self.pages.clone(), suite: Store::read(self.suite.file.clone()), app: Store::read(self.app.file.clone()) };
        let differs = now != *self;
        *self = now;
        differs
    }

    pub fn find(&self, key: &str) -> Option<&Item> {
        self.pages.iter().flat_map(|p| p.sections).flat_map(|s| s.items).find(|i| i.key == key)
    }

    fn raw(&self, key: &str) -> Option<&Value> {
        match self.find(key)?.scope {
            Scope::Suite => self.suite.values.get(key),
            Scope::App => self.app.values.get(key),
        }
    }

    pub fn on(&self, key: &str) -> bool {
        match self.find(key).map(|i| i.control) {
            Some(Control::Switch { on }) => self.raw(key).and_then(Value::as_bool).unwrap_or(on),
            _ => false,
        }
    }

    /// The picked choice. One that is not on the list is the first.
    pub fn choice(&self, key: &str) -> &'static str {
        match self.find(key).map(|i| i.control) {
            Some(Control::Choice(all)) => {
                let set = self.raw(key).and_then(Value::as_str);
                all.iter().find(|(v, _)| Some(*v) == set).or(all.first()).map_or("", |(v, _)| v)
            }
            _ => "",
        }
    }

    pub fn number(&self, key: &str) -> i64 {
        match self.find(key).map(|i| i.control) {
            Some(Control::Number { start, least, most, .. }) => self.raw(key).and_then(Value::as_i64).map_or(start, |n| n.clamp(least, most)),
            _ => 0,
        }
    }

    pub fn text(&self, key: &str) -> String {
        self.raw(key).and_then(Value::as_str).map(|s| s.trim().to_string()).unwrap_or_default()
    }

    /// Is it other than what it starts as?
    pub fn changed(&self, key: &str) -> bool {
        self.raw(key).is_some()
    }

    /// Writes a setting. What is the same as at the start is taken out, so a later better start reaches this person.
    pub fn set(&mut self, key: &str, value: Value) -> Result<(), String> {
        let item = self.find(key).copied().ok_or_else(|| format!("there is no setting {key}"))?;
        let ok = match item.control {
            Control::Switch { .. } => value.is_boolean(),
            Control::Choice(all) => value.as_str().is_some_and(|v| all.iter().any(|(x, _)| *x == v)),
            Control::Number { least, most, .. } => value.as_i64().is_some_and(|n| (least..=most).contains(&n)),
            Control::Text { .. } => value.is_string(),
            Control::Button { .. } => false,
        };
        if !ok {
            return Err(format!("{value} is not something {key} can be"));
        }
        let start = match item.control {
            Control::Switch { on } => value == on,
            Control::Choice(all) => all.first().is_some_and(|(v, _)| value == *v),
            Control::Number { start, .. } => value == start,
            Control::Text { .. } => value.as_str().is_some_and(|s| s.trim().is_empty()),
            Control::Button { .. } => false,
        };
        self.store(item.scope).set(key, (!start).then_some(value))
    }

    pub fn reset(&mut self, key: &str) -> Result<(), String> {
        let scope = self.find(key).ok_or_else(|| format!("there is no setting {key}"))?.scope;
        self.store(scope).set(key, None)
    }

    fn store(&mut self, s: Scope) -> &mut Store {
        match s {
            Scope::Suite => &mut self.suite,
            Scope::App => &mut self.app,
        }
    }

    /// The person's own keys in this app: the command, and the keys for it. No keys means none, also not the preset's.
    pub fn own_keys(&self) -> Vec<(String, String)> {
        let all = self.app.values.get("keys.own").and_then(Value::as_object);
        all.into_iter().flatten().filter_map(|(c, k)| Some((c.clone(), k.as_str()?.to_string()))).collect()
    }

    /// `None` goes back to the preset's keys.
    pub fn set_key(&mut self, command: &str, keys: Option<&str>) -> Result<(), String> {
        let mut own: Map<String, Value> = self.own_keys().into_iter().filter(|(c, _)| c != command).map(|(c, k)| (c, k.into())).collect();
        if let Some(k) = keys {
            own.insert(command.into(), k.into());
        }
        self.app.set("keys.own", (!own.is_empty()).then_some(Value::Object(own)))
    }

    /// The pages with only the settings that all the words are in, for the search box.
    pub fn search(&self, words: &str) -> Vec<(&Page, &'static str, &Item)> {
        let words: Vec<String> = words.to_lowercase().split_whitespace().map(String::from).collect();
        let mut out = vec![];
        for p in &self.pages {
            for s in p.sections {
                for i in s.items {
                    let options = if let Control::Choice(all) = i.control { all.iter().map(|(_, l)| *l).collect::<Vec<_>>().join(" ") } else { String::new() };
                    let text = format!("{} {} {} {} {} {options}", p.title, s.title, i.title, i.about, i.key).to_lowercase();
                    if words.iter().all(|w| text.contains(w)) {
                        out.push((p, s.title, i));
                    }
                }
            }
        }
        out
    }

    /// The settings files that are there and cannot be used. Nothing in them counts, and nothing is written to them.
    pub fn broken(&self) -> Vec<&Path> {
        [&self.suite, &self.app].into_iter().filter(|s| s.broken.is_some()).filter_map(|s| s.file.as_deref()).collect()
    }

    /// The same files, each with the reason: "/a/settings.json is not valid JSON".
    pub fn why_broken(&self) -> Vec<String> {
        [&self.suite, &self.app].into_iter().filter_map(|s| Some(format!("{} {}", s.file.as_ref()?.display(), s.broken?))).collect()
    }

    pub fn file(&self, s: Scope) -> Option<&Path> {
        match s {
            Scope::Suite => self.suite.file.as_deref(),
            Scope::App => self.app.file.as_deref(),
        }
    }
}

/// Does the name say it holds secrets? Only used to mark it: no content is ever shown.
pub fn is_secret(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    [".npmrc", ".netrc", "_netrc", ".pgpass", ".git-credentials", ".pypirc", ".htpasswd"].contains(&name.as_str()) || name == ".env" || name.starts_with(".env.") || name.ends_with(".env") || [".pem", ".key", ".p12", ".pfx", ".keystore"].iter().any(|e| name.ends_with(e)) || name.starts_with("id_") || name.contains("secret") || name.contains("credential")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const OWN: &[Page] = &[Page {
        id: "terminal",
        title: "Terminal",
        icon: "terminal",
        sections: &[Section { title: "Shell", items: &[
            Item { key: "terminal.shell", title: "Shell", about: "", scope: Scope::App, control: Control::Text { hint: "" } },
            Item { key: "terminal.bell", title: "Bell", about: "", scope: Scope::App, control: Control::Switch { on: true } },
        ] }],
    }];

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("quarter-settings-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn what_one_app_sets_for_all_the_others_see() {
        let d = folder("shared");
        let (mut kernel, mut voltage) = (Settings::open(Some(&d), "Kernel", OWN), Settings::open(Some(&d), "Voltage", &[]));
        assert_eq!((kernel.choice("look"), kernel.number("text.size"), kernel.on("terminal.bell")), ("light", 13, true));
        kernel.set("look", json!("dark")).unwrap();
        kernel.set("terminal.bell", json!(false)).unwrap();
        assert_eq!(voltage.choice("look"), "light");
        assert!(voltage.reload() && !voltage.reload());
        assert_eq!(voltage.choice("look"), "dark");
        voltage.set("motion", json!("less")).unwrap();
        kernel.set("text.size", json!(15)).unwrap();
        assert_eq!((kernel.choice("motion"), kernel.number("text.size"), kernel.on("terminal.bell")), ("less", 15, false), "what the other app wrote stays");
        assert_eq!(std::fs::read_to_string(d.join("Voltage/settings.json")).ok(), None);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn what_we_do_not_know_stays_and_what_is_broken_is_not_written_over() {
        let d = folder("broken");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("settings.json"), r#"{"look":"purple","from_the_future":[1]}"#).unwrap();
        let mut s = Settings::open(Some(&d), "Kernel", &[]);
        assert_eq!(s.choice("look"), "light", "a look we do not have is the first one");
        s.set("look", json!("dark")).unwrap();
        assert!(std::fs::read_to_string(d.join("settings.json")).unwrap().contains("from_the_future"));
        s.set("look", json!("light")).unwrap();
        assert!(!std::fs::read_to_string(d.join("settings.json")).unwrap().contains("look"), "the start value is not kept");
        std::fs::write(d.join("settings.json"), "{ my notes").unwrap();
        assert!(s.broken().is_empty() && s.reload(), "broken while the app runs");
        assert_eq!(s.broken(), vec![d.join("settings.json").as_path()]);
        assert!(s.set("look", json!("dark")).unwrap_err().contains("not valid JSON"));
        assert_eq!(std::fs::read_to_string(d.join("settings.json")).unwrap(), "{ my notes");
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Windows PowerShell writes UTF-16, and an old editor writes a name with an umlaut in one byte. Such a file counted as missing, and
    /// the next change wrote a new one over all settings and keys.
    #[test]
    fn a_file_that_is_not_utf_8_is_named_and_not_written_over() {
        let d = folder("not-utf-8");
        std::fs::create_dir_all(d.join("Kernel")).unwrap();
        let mut utf16 = vec![0xff, 0xfe];
        utf16.extend(r#"{"keys.own":{"file.save":"ctrl-s"}}"#.encode_utf16().flat_map(u16::to_le_bytes));
        for bytes in [b"{\"look\":\"dark\",\"folder\":\"J\xfcrgen\"}".to_vec(), utf16] {
            for (file, app) in [(d.join("settings.json"), false), (d.join("Kernel").join("settings.json"), true)] {
                std::fs::write(&file, &bytes).unwrap();
                let mut s = Settings::open(Some(&d), "Kernel", OWN);
                assert_eq!(s.broken(), [file.as_path()]);
                assert_eq!(s.why_broken(), [format!("{} is not saved as UTF-8", file.display())]);
                let done = if app { s.set_key("file.save", Some("ctrl-k")) } else { s.set("look", json!("system")) };
                let told = done.unwrap_err();
                assert!(told.contains("is not saved as UTF-8, so nothing was written to it"), "{told}");
                assert_eq!(std::fs::read(&file).unwrap(), bytes);
                std::fs::remove_file(&file).unwrap();
                // Once it is gone there is nothing to lose.
                s.set("look", json!("dark")).unwrap();
                s.set_key("file.save", Some("ctrl-k")).unwrap();
                assert!(s.broken().is_empty() && s.why_broken().is_empty());
                std::fs::remove_file(d.join("settings.json")).unwrap();
                std::fs::remove_file(d.join("Kernel/settings.json")).unwrap();
            }
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Something is there and cannot be read: here a folder of that name, as a stand-in for a file that another program keeps closed.
    #[test]
    fn what_cannot_be_read_does_not_count_as_missing() {
        let d = folder("closed");
        std::fs::create_dir_all(d.join("settings.json")).unwrap();
        let mut s = Settings::open(Some(&d), "Kernel", OWN);
        assert_eq!(s.broken(), [d.join("settings.json").as_path()]);
        assert!(s.set("look", json!("dark")).unwrap_err().contains("so nothing was written to it"));
        assert!(d.join("settings.json").is_dir());
        assert_eq!((why_unread(std::io::ErrorKind::NotFound), why_unread(std::io::ErrorKind::PermissionDenied)), (None, Some("cannot be read now")));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_setting_takes_only_what_it_can_be() {
        let mut s = Settings::open(None, "Kernel", OWN);
        for (k, v) in [("look", json!("purple")), ("text.size", json!(200)), ("terminal.bell", json!("yes")), ("no.such", json!(1))] {
            assert!(s.set(k, v).is_err(), "{k}");
        }
        s.set("terminal.shell", json!("fish")).unwrap();
        assert_eq!((s.text("terminal.shell"), s.changed("terminal.shell")), ("fish".into(), true));
        s.reset("terminal.shell").unwrap();
        assert!(!s.changed("terminal.shell"));
    }

    #[test]
    fn keys_are_the_persons_own_and_settings_are_found_by_any_word() {
        let mut s = Settings::open(None, "Kernel", OWN);
        s.set_key("file.save", Some("ctrl-alt-s")).unwrap();
        s.set_key("edit.cut", Some("")).unwrap();
        s.set_key("file.save", Some("f2")).unwrap();
        assert_eq!(s.own_keys(), vec![("edit.cut".into(), "".into()), ("file.save".into(), "f2".into())]);
        s.set_key("edit.cut", None).unwrap();
        assert_eq!(s.own_keys().len(), 1);
        let found = |w: &str| s.search(w).iter().map(|f| f.2.key).collect::<Vec<_>>();
        assert_eq!(found("dark"), ["look"]);
        assert_eq!(found("jetbrains keys"), ["keys"]);
        assert_eq!(found("BELL"), ["terminal.bell"]);
        assert_eq!(s.search("").len(), 6);
    }

    /// Only Kernel reads the preset of keys and the size of code text, so no other app offers them.
    #[test]
    fn an_app_offers_only_the_settings_that_it_reads() {
        let kernel = Settings::open(None, "Kernel", OWN);
        for key in ["keys", "text.size"] {
            assert!(kernel.find(key).is_some_and(|i| !i.for_all_apps()), "{key} is Kernel's alone");
            for app in ["Voltage", "Control", "Entropy", "Pilot", "Statics", "Wavefront", "Hub"] {
                let s = Settings::open(None, app, &[]);
                assert!(s.find(key).is_none(), "{app} offers {key}, which does nothing there");
            }
        }
        let voltage = Settings::open(None, "Voltage", &[]);
        assert!(voltage.search("jetbrains").is_empty());
        // The page of the keys stays: a person's own keys work in every app.
        assert!(voltage.pages.iter().any(|p| p.id == "keys"));
        assert!(["look", "motion"].iter().all(|k| voltage.find(k).is_some_and(|i| i.for_all_apps())));
    }
}
