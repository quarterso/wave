//! The one door to Git, for every app of the suite. No other file may start it (`tests/git_door.rs` looks).
//!
//! A folder that came from somebody else can bring its own `.git/config`, and that file can name programs: for
//! watching files, for filters, hooks, signatures and more. Git starts them while it only reads. So there are three
//! ways through here:
//!
//! - [`reads`]: looks at a project. Nothing that the project's own settings name is started, nothing is fetched, nothing
//!   is written. Settings of the project that are not known here are not passed over: the call says no, and why.
//! - [`works`]: what a person pressed, such as a commit. The project's own hooks and filters run, because they belong to
//!   it. Only for a project that the person trusts: that question is for the app to ask, before, with [`trusted`].
//! - [`clones`]: fetches a project, with the person's own sign-in.
//!
//! The person's own settings, in their home folder, hold in all three. The rules are those of the undo engine
//! (`quarter_cli/programs.py` in the repository of the engine).

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::place;
use crate::reach::near;

/// Put in front of each reading call. What stands on the command line beats what stands in the project. The path for
/// hooks is added where Git is started: it is the Git program itself.
const SAFE: &[(&str, &str)] = &[
    ("core.fsmonitor", "false"),
    ("core.untrackedCache", "false"),
    ("core.quotepath", "off"),
    ("color.ui", "false"),
    ("log.showSignature", "false"),
    ("diff.autoRefreshIndex", "false"),
    ("submodule.recurse", "false"),
    ("gc.auto", "0"),
    ("maintenance.auto", "false"),
    ("safe.bareRepository", "explicit"),
];

/// No question in a window that nobody sees, no lock, no network, and nothing fetched that is missing.
const QUIET: &[(&str, &str)] = &[("GIT_TERMINAL_PROMPT", "0"), ("GIT_OPTIONAL_LOCKS", "0"), ("GIT_ADVICE", "0")];
/// A name of a file is that file, and not a pattern.
const OFFLINE: &[(&str, &str)] = &[("GIT_NO_LAZY_FETCH", "1"), ("GIT_ALLOW_PROTOCOL", "none"), ("GIT_LITERAL_PATHSPECS", "1")];

/// Of the variables that begin with GIT_, only these of the person reach a reading call.
const KEEP: &[&str] = &["GIT_CONFIG_GLOBAL", "GIT_CONFIG_SYSTEM", "GIT_CONFIG_NOSYSTEM", "GIT_EXEC_PATH"];

/// The commands that only read.
const READS: &[&str] = &["blame", "cat-file", "config", "diff", "for-each-ref", "hash-object", "log", "ls-files", "ls-tree", "remote", "rev-parse", "show", "status"];

/// Options that start a program, or walk into a submodule, which has settings of its own that nobody looked at.
const STARTS: &[&str] = &["--ext-diff", "--textconv", "--filters", "--show-signature", "--output", "--submodule", "--recurse-submodules"];

/// Sections that a reading call never acts on, or that SAFE and the flags below have already answered.
const SECTIONS: &[&str] = &[
    "advice", "alias", "am", "apply", "author", "blame", "branch", "checkout", "clean", "color", "column", "commit", "committer", "credential", "diff", "difftool", "fetch", "format", "gc", "gitflow", "github", "gpg",
    "gui", "help", "http", "i18n", "include", "includeif", "index", "init", "interactive", "lfs", "log", "mailinfo", "mailmap", "maintenance", "merge", "mergetool", "notes", "pack", "pager", "protocol", "pull", "push",
    "rebase", "receive", "remote", "repack", "rerere", "revert", "safe", "sendemail", "sequence", "showbranch", "ssh", "stash", "status", "submodule", "tag", "trailer", "transfer", "url", "user", "versionsort",
];
const CORE: &[&str] = &[
    "abbrev", "askpass", "attributesfile", "autocrlf", "bare", "bigfilethreshold", "checkroundtripencoding", "checkstat", "commentchar", "commentstring", "commitgraph", "compression", "editor", "eol", "excludesfile",
    "filemode", "fscache", "fsmonitor", "fsync", "fsyncmethod", "fsyncobjectfiles", "gitproxy", "hookspath", "ignorecase", "ignorestat", "logallrefupdates", "longpaths", "loosecompression", "multipackindex", "notesref",
    "pager", "precomposeunicode", "preloadindex", "protecthfs", "protectntfs", "quotepath", "repositoryformatversion", "safecrlf", "sharedrepository", "sparsecheckout", "sparsecheckoutcone", "splitindex", "sshcommand",
    "symlinks", "trustctime", "untrackedcache", "usereplacerefs", "warnambiguousrefs", "whitespace", "worktree",
];
/// Numbers and yes or no, which a person or a tool sets for speed (git-config(1)): `hideDotFiles` is for Windows only, and
/// `configLockTimeout` is written by the Scalar of Microsoft's own Git. Not here: `alternateRefsCommand` and
/// `virtualFilesystem` (Microsoft's Git), which name a program, and `unsetEnvVars`, which takes variables away.
const CORE_NUMBERS: &[&str] = &[
    "configlocktimeout", "createobject", "deltabasecachelimit", "filesreflocktimeout", "fsmonitorhookversion", "hidedotfiles", "lockfilepid", "maxtreedepth", "packedgitlimit", "packedgitwindowsize", "packedrefstimeout",
    "prefersymlinkrefs",
];
/// What other common programs write into a project's own settings, one by one and not whole sections: next to them
/// the same program can have a setting that names something to run, and that one has to stay unknown.
const WRITTEN: &[(&str, &[&str])] = &[
    // TortoiseGit, for its own windows (its ProjectProperties.h). Git acts on none of them. Not here:
    // bugtraq.providerUuid, providerUuid64 and providerParams, which name a plug-in that it loads.
    ("bugtraq", &["append", "label", "logregex", "message", "number", "url", "warnifnoissue"]),
    ("tgit", &["icon", "logminsize", "logwidthmarker", "projectlanguage", "warnnosignedoffby"]),
    ("tsvn", &["logfilelistenglish"]),
    ("webviewer", &["pathrevision", "revision"]),
    // Scalar, which comes with Git and with Git for Windows (git's scalar.c). reset.quiet is from the one in
    // Microsoft's own Git (v2.35.0.vfs.0.0). People set feature.manyFiles by hand too.
    ("commitgraph", &["changedpaths", "changedpathsversion", "generationversion", "maxnewfilters", "readchangedpaths"]),
    ("feature", &["experimental", "manyfiles"]),
    ("reset", &["quiet"]),
    // Git itself: `git sparse-checkout`, `git worktree` and the split index.
    ("sparse", &["expectfilesoutsideofpatterns"]),
    ("splitindex", &["maxpercentchange", "sharedindexexpire"]),
    ("worktree", &["guessremote", "userelativepaths"]),
];
/// `git svn init` and `git svn clone`, as svn-remote.NAME.url (git-svn(1)). Its svn.authorsProg names a program.
const SVN_REMOTE: &[&str] = &["branches", "fetch", "tags", "url"];
const EXTENSIONS: &[&str] = &["compatobjectformat", "noop", "noop-v1", "objectformat", "partialclone", "preciousobjects", "refstorage", "relativeworktrees", "worktreeconfig"];
/// What `git lfs install --local` writes. It starts the person's own git-lfs.
const LFS: &[(&str, &str)] = &[("clean", "git-lfs clean -- %f"), ("smudge", "git-lfs smudge -- %f"), ("process", "git-lfs filter-process"), ("required", "true")];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Reads,
    Works,
    Clones,
}

/// A way through the door, for one folder.
#[derive(Debug, Clone)]
pub struct Git {
    folder: PathBuf,
    way: Way,
    limit: Duration,
}

/// What Git answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub code: i32,
    pub out: Vec<u8>,
    pub err: String,
}

/// Only looks. See the top of this file.
pub fn reads(folder: &Path) -> Git {
    Git { folder: folder.into(), way: Way::Reads, limit: Duration::from_secs(120) }
}

/// Does what a person pressed, with the project's own hooks and filters. A hook may take its time.
pub fn works(folder: &Path) -> Git {
    Git { folder: folder.into(), way: Way::Works, limit: Duration::from_secs(1800) }
}

/// Fetches a project into this folder.
pub fn clones(into: &Path) -> Git {
    Git { folder: into.into(), way: Way::Clones, limit: Duration::from_secs(3600) }
}

impl Git {
    pub fn within(mut self, limit: Duration) -> Git {
        self.limit = limit;
        self
    }

    /// Runs a command. An error is one of ours: no Git, no time, or a setting that is not known. What Git itself says
    /// against it stands in the answer.
    pub fn run(&self, args: &[&str]) -> Result<Said, String> {
        self.give(args, vec![])
    }

    /// The same, with something for Git to read.
    pub fn give(&self, args: &[&str], input: Vec<u8>) -> Result<Said, String> {
        let exe = find(&self.folder).ok_or("Git was not found on this computer.")?;
        let own = match self.way {
            Way::Reads => {
                may_read(args)?;
                stays(&top(&self.folder))?;
                settled(&exe, &self.folder)?
            }
            _ => vec![],
        };
        self.start(&exe, args, &own, input)
    }

    /// What a command printed, when it went well. Otherwise what Git said.
    pub fn bytes(&self, args: &[&str]) -> Result<Vec<u8>, String> {
        let s = self.run(args)?;
        if s.code == 0 { Ok(s.out) } else { Err(s.err.trim().to_string()) }
    }

    pub fn text(&self, args: &[&str]) -> Result<String, String> {
        self.bytes(args).map(|b| String::from_utf8_lossy(&b).into_owned())
    }

    fn start(&self, exe: &Path, args: &[&str], own: &[(String, String)], input: Vec<u8>) -> Result<Said, String> {
        let mut c = Command::new(exe);
        let (at, far) = place(&self.folder);
        c.current_dir(at);
        if let Some(far) = &far {
            // A project as deep as this has files whose paths Git for Windows refuses without the setting.
            c.arg("-C").arg(far).args(["-c", "core.longpaths=true"]);
        }
        c.arg("--no-pager");
        if no_search_here(exe, self.way) {
            c.env("NoDefaultCurrentDirectoryInExePath", "1");
        }
        for (k, v) in QUIET {
            c.env(k, v);
        }
        if self.way == Way::Reads {
            for (k, _) in std::env::vars_os() {
                if !kept(&k) {
                    c.env_remove(&k);
                }
            }
            for (k, v) in QUIET.iter().chain(OFFLINE) {
                c.env(k, v);
            }
            for (k, v) in SAFE {
                c.arg("-c").arg(format!("{k}={v}"));
            }
            // A file, so that no hook can lie below it. A relative path such as "NUL" would be read from the top of the
            // project, where the project itself can have a folder of that name.
            let mut hooks = OsString::from("core.hooksPath=");
            hooks.push(exe);
            c.arg("-c").arg(hooks);
            // Here a name may hold any sign. Behind -c the first "=" would end it.
            c.env("GIT_CONFIG_COUNT", own.len().to_string());
            for (i, (k, v)) in own.iter().enumerate() {
                c.env(format!("GIT_CONFIG_KEY_{i}"), k).env(format!("GIT_CONFIG_VALUE_{i}"), v);
            }
            c.arg(args[0]).args(flags(args[0])).args(&args[1..]);
        } else {
            // Git finds what changed without it, only slower. The rest of the project's settings hold here.
            c.args(["-c", "core.fsmonitor=false"]).args(args);
        }
        let said = finish(c, input, self.limit)?;
        // Git for Windows (2.54, tried on 2026-12-24) cannot go to such a folder at all, with the setting or without.
        if far.is_some() && said.code != 0 && said.err.contains("cannot change to") && said.err.contains("Filename too long") {
            return Err(TOO_DEEP.into());
        }
        Ok(said)
    }
}

/// Said of a project that lies deeper than Git for Windows can go.
pub const TOO_DEEP: &str = "The path of this project's folder is too long for Git on Windows, which stops at about 260 signs. Move the project to a shorter path, such as C:\\work, and Git works in it.";

/// The words of a small file of Git. Signs that are no UTF-8 are marked and do not hide the rest.
fn words(p: &Path) -> Option<String> {
    std::fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
}

fn away() -> String {
    "The .git of this folder leads to another computer or another drive, so Git is not asked here.".to_string()
}

/// The folder that Git keeps this project in, and the one that it shares with other working folders, which is most often
/// the same. `.git` is that folder, or a file that names it, and in both cases a file `commondir` in it can name the shared
/// one. None when `.git` is a file that names nothing. An error when a name leads to another computer or drive.
fn kept_in(top: &Path) -> Result<Option<(PathBuf, PathBuf)>, String> {
    let dot = top.join(".git");
    let dir = if dot.is_file() {
        let Some(to) = words(&dot).and_then(|t| t.strip_prefix("gitdir:").map(|x| x.trim().to_string())) else { return Ok(None) };
        near(top, &to).ok_or_else(away)?
    } else {
        dot
    };
    let shared = match words(&dir.join("commondir")) {
        Some(c) => near(&dir, c.trim()).ok_or_else(away)?,
        None => dir.clone(),
    };
    Ok(Some((dir, shared)))
}

/// Refuses a project whose Git folder, or a store of objects that it borrows from, is on another computer or drive. Git
/// would go there only to look, and on Windows that signs this person in at that computer.
fn stays(top: &Path) -> Result<(), String> {
    let Some((_, shared)) = kept_in(top)? else { return Ok(()) };
    // Each store can borrow from others, and Git follows them five deep (gitrepository-layout(5), objects/info/alternates).
    let (mut next, mut seen) = (vec![(shared.join("objects"), 0)], 0);
    while let Some((store, deep)) = next.pop() {
        seen += 1;
        for l in words(&store.join("info/alternates")).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            // A name in quotes can hide its first signs behind numbers. Git itself writes none here.
            let to = near(&store, l).filter(|_| !l.starts_with('"') && seen < 200).ok_or_else(away)?;
            if deep < 5 {
                next.push((to, deep + 1));
            }
        }
    }
    Ok(())
}

/// The longest path of a folder that a program is started in. Windows takes no more than MAX_PATH there, 260 with
/// the closing backslash and the zero, whatever the setting for long paths says.
const ROOM: usize = 240;

/// The folder Git is started in, and the one it is sent on to with -C when the first is too long for Windows. The same
/// on every system, so that the way with -C is tested everywhere. Counted as Windows counts, in UTF-16.
fn place(folder: &Path) -> (PathBuf, Option<PathBuf>) {
    let long = |p: &Path| {
        let s = p.to_string_lossy();
        s.strip_prefix(r"\\?\").unwrap_or(&s).encode_utf16().count() > ROOM
    };
    if !long(folder) {
        return (folder.into(), None);
    }
    match folder.ancestors().skip(1).find(|a| !a.as_os_str().is_empty() && !long(a)) {
        Some(at) => (at.into(), Some(folder.into())),
        None => (folder.into(), None),
    }
}

/// cmd.exe, which runs a git.cmd, first looks in the folder it runs in for each program that the script names, such
/// as git.exe. With NoDefaultCurrentDirectoryInExePath set it does not. Always for a batch file, because a clone runs
/// in a folder such as Downloads. For a reading call too, which runs no hook. Not otherwise: a hook of a project the
/// person trusts may start a tool of the project by its name through cmd.exe. Other systems do not read it.
fn no_search_here(exe: &Path, way: Way) -> bool {
    way == Way::Reads || exe.extension().is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"))
}

/// Whether a variable of the person reaches a reading call. Windows does not tell `Git_Dir` from `GIT_DIR`, and
/// neither does Git there, so the case of the letters does not count.
fn kept(name: &OsStr) -> bool {
    let name = name.to_string_lossy().to_uppercase();
    !name.starts_with("GIT_") || KEEP.contains(&name.as_str())
}

/// Keeps a reading command from starting a program to show a file, and from walking into submodules, which have
/// settings of their own that nobody looked at. A project's `diff.submodule=diff` would start a `git diff` in the
/// submodule, and that one runs what the submodule names.
fn flags(command: &str) -> &'static [&'static str] {
    match command {
        "diff" => &["--no-ext-diff", "--no-textconv", "--ignore-submodules=dirty", "--submodule=short"],
        "log" | "show" => &["--no-ext-diff", "--no-textconv", "--no-show-signature", "--submodule=short"],
        "blame" => &["--no-textconv"],
        "status" => &["--ignore-submodules=dirty"],
        _ => &[],
    }
}

fn may_read(args: &[&str]) -> Result<(), String> {
    let no = |what: &str| Err(format!("\"git {what}\" does not only read."));
    let Some(command) = args.first().filter(|a| READS.contains(a)) else { return no(&args.join(" ")) };
    if let Some(a) = args.iter().take_while(|a| **a != "--").find(|a| starts(command, a)) {
        return no(&format!("{command} {a}"));
    }
    match *command {
        "config" if args.len() != 2 || args[1].starts_with('-') => no(&args.join(" ")),
        "remote" if args.get(1) != Some(&"get-url") => no(&args.join(" ")),
        "hash-object" if args.iter().take_while(|a| **a != "--").any(|a| a.starts_with("-w")) => no("hash-object -w"),
        _ => Ok(()),
    }
}

/// Whether one word before "--" would start a program or walk into a submodule.
fn starts(command: &str, a: &str) -> bool {
    // A sign for a signature starts the program that checks it, in a format and in the order of for-each-ref. The
    // format may also stand in a word of its own, behind "--format".
    if a.contains("%G") || a.contains("%(signature") || (command == "for-each-ref" && a.contains("signature")) {
        return true;
    }
    if !a.starts_with("--") {
        return false;
    }
    let (name, value) = a.split_once('=').unwrap_or((a, ""));
    // Most commands also take the start of a long option for all of it: "--textc" is "--textconv" to cat-file.
    let short_for = |o: &str| name.starts_with(o) || (name.len() > 2 && o.starts_with(name));
    if STARTS.iter().any(|o| short_for(o)) {
        return true;
    }
    // Only these keep Git out of the work of a submodule.
    short_for("--ignore-submodules") && name.len() > "--ignore".len() && !(a == name || ["all", "dirty"].contains(&value))
}

/// The person's Git: the first on PATH, by its whole path, and never one that lies in the project itself.
fn find(folder: &Path) -> Option<PathBuf> {
    let names = names(cfg!(windows), std::env::var_os("PATHEXT").as_deref());
    find_in(&std::env::var_os("PATH")?, &names, folder)
}

/// The names Git is looked for by, in each folder of PATH, in this order. On Windows those are the endings of PATHEXT
/// that a program can be started with, as a terminal there does: a git.cmd that an older installer left runs through
/// cmd.exe. Rust's `Command` quotes the words for it.
fn names(windows: bool, pathext: Option<&OsStr>) -> Vec<String> {
    if !windows {
        return vec!["git".into()];
    }
    let given = pathext.map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut v: Vec<String> = vec![];
    for e in given.split(';').map(str::trim).filter(|e| [".com", ".exe", ".bat", ".cmd"].contains(e)) {
        if !v.contains(&format!("git{e}")) {
            v.push(format!("git{e}"));
        }
    }
    if v.is_empty() {
        v = [".com", ".exe", ".bat", ".cmd"].iter().map(|e| format!("git{e}")).collect();
    }
    v
}

fn find_in(path: &OsStr, names: &[String], folder: &Path) -> Option<PathBuf> {
    let inside = folder.canonicalize().ok();
    std::env::split_paths(path)
        .filter(|d| d.is_absolute())
        .flat_map(|d| names.iter().map(move |n| d.join(n)))
        .find(|p| p.is_file() && !inside.as_ref().is_some_and(|i| p.canonicalize().is_ok_and(|p| p.starts_with(i))))
}

/// The folder that Git takes the project's relative paths from: the nearest one, from here up, with a `.git` in it.
fn top(folder: &Path) -> PathBuf {
    folder.ancestors().find(|a| a.join(".git").symlink_metadata().is_ok()).unwrap_or(folder).to_path_buf()
}

/// What a file holds, or that something is there that cannot be read, or nothing.
fn seen(p: &Path) -> Option<Vec<u8>> {
    std::fs::read(p).ok().or_else(|| p.symlink_metadata().ok().map(|_| vec![]))
}

type Seen = Vec<(PathBuf, Option<Vec<u8>>)>;

/// One entry of `git config --list --show-scope --show-origin -z`.
#[derive(Debug, PartialEq, Eq)]
struct Entry<'a> {
    scope: &'a str,
    origin: &'a str,
    name: &'a str,
    value: &'a str,
}

/// Each entry is scope, origin and "name\nvalue", ended by a zero. A name without "=" in the file has no "\n".
fn entries(text: &str) -> Vec<Entry<'_>> {
    let mut parts = text.split('\0');
    let mut out = vec![];
    while let (Some(scope), Some(origin), Some(entry)) = (parts.next(), parts.next(), parts.next()) {
        let (name, value) = entry.split_once('\n').unwrap_or((entry, ""));
        out.push(Entry { scope, origin, name, value });
    }
    out
}

/// The file an entry came from. Git gives `.git/config` from the top of the project, also when it was started in a
/// folder below, and a whole path for others: `C:/Users/...` on Windows.
fn origin_file(top: &Path, origin: &str) -> Option<PathBuf> {
    origin.strip_prefix("file:").filter(|f| !f.is_empty()).map(|f| top.join(f))
}

/// The settings that have to stand against those of the project, or why the project is not read. Asked of Git itself,
/// which starts nothing for this question, and kept for as long as the files it came from hold the same.
fn settled(exe: &Path, folder: &Path) -> Result<Vec<(String, String)>, String> {
    static KNOWN: Mutex<Option<HashMap<PathBuf, (Seen, Vec<(String, String)>)>>> = Mutex::new(None);
    let key = folder.to_path_buf();
    if let Ok(mut known) = KNOWN.lock() {
        if let Some((files, own)) = known.get_or_insert_with(HashMap::new).get(&key) {
            if files.iter().all(|(p, was)| seen(p) == *was) {
                return Ok(own.clone());
            }
        }
    }
    let ask = Git { folder: folder.into(), way: Way::Reads, limit: Duration::from_secs(30) };
    let s = ask.start(exe, &["config", "--list", "--includes", "--show-scope", "--show-origin", "-z"], &[], vec![])?;
    if s.code != 0 {
        return Err(s.err.trim().to_string());
    }
    let text = String::from_utf8_lossy(&s.out).into_owned();
    let top = top(folder);
    let (mut own, mut files, mut sure) = (vec![], vec![], true);
    for e in entries(&text).into_iter().filter(|e| e.scope == "local" || e.scope == "worktree") {
        match origin_file(&top, e.origin) {
            Some(f) if f.is_file() => {
                if !files.contains(&f) {
                    files.push(f);
                }
            }
            // Git read a file that is not where it is looked for. Then nothing is kept, and Git is asked each time.
            _ => sure = false,
        }
        // A file that is named by another one and is not there yet can come later, so then Git is asked each time.
        sure &= !(e.name.starts_with("include.") || e.name.starts_with("includeif."));
        for pair in against(e.name, e.value)? {
            if !own.contains(&pair) {
                own.push(pair);
            }
        }
    }
    if sure && !files.is_empty() {
        let beside: Vec<PathBuf> = files.iter().map(|f| f.with_file_name("config.worktree")).filter(|f| !files.contains(f)).collect();
        // A project that is made below this folder and above the top would have settings of its own.
        let below: Vec<PathBuf> = folder.ancestors().take_while(|a| *a != top.as_path()).map(|a| a.join(".git")).collect();
        let files: Seen = files.into_iter().chain(beside).chain(below).map(|p| (seen(&p), p)).map(|(s, p)| (p, s)).collect();
        if let Ok(mut known) = KNOWN.lock() {
            known.get_or_insert_with(HashMap::new).insert(key, (files, own.clone()));
        }
    }
    Ok(own)
}

/// What has to be set against one setting of the project. Nothing for one that is known and harmless.
fn against(name: &str, value: &str) -> Result<Vec<(String, String)>, String> {
    let (section, rest) = name.split_once('.').unwrap_or((name, ""));
    let (middle, last) = rest.rsplit_once('.').unwrap_or(("", rest));
    let (section, last) = (section.to_lowercase(), last.to_lowercase());
    let pairs = |keys: &[(&str, &str)]| Ok(keys.iter().map(|(k, v)| (format!("{section}.{middle}.{k}"), v.to_string())).collect());
    let unknown = || Err(format!("The Git settings of this project have \"{name}\", which Quarter does not know. So Git is not asked here. If the project is yours, take it out of .git/config or put it into your own settings."));
    match section.as_str() {
        // git-lfs, which the person's own filter starts, runs the programs that these name (git-lfs-config(5)). It
        // takes neither from the project's .lfsconfig, only from .git/config.
        "lfs" if ["extension.", "customtransfer."].iter().any(|m| middle.to_lowercase().starts_with(m)) => unknown(),
        "filter" if middle == "lfs" && LFS.contains(&(last.as_str(), value)) => Ok(vec![]),
        // Without a program, Git takes the file as it is.
        "filter" => pairs(&[("clean", ""), ("smudge", ""), ("process", ""), ("required", "false")]),
        "hook" => pairs(&[("event", ""), ("enabled", "false")]),
        "core" if middle.is_empty() && (CORE.contains(&last.as_str()) || CORE_NUMBERS.contains(&last.as_str())) => Ok(vec![]),
        // Scalar in Microsoft's own Git (v2.35.0.vfs.0.0), before core.fsmonitor could be "true". Yes starts Git's own
        // watcher, which would stay after a reading call.
        "core" if middle.is_empty() && last == "usebuiltinfsmonitor" => Ok(vec![("core.useBuiltinFSMonitor".into(), "false".into())]),
        "svn-remote" if SVN_REMOTE.contains(&last.as_str()) => Ok(vec![]),
        s if middle.is_empty() && WRITTEN.iter().any(|(section, keys)| *section == s && keys.contains(&last.as_str())) => Ok(vec![]),
        "extensions" if middle.is_empty() && EXTENSIONS.contains(&last.as_str()) => Ok(vec![]),
        s if SECTIONS.contains(&s) => Ok(vec![]),
        _ => unknown(),
    }
}

/// Runs to the end, or until the time is over. Pipes that something else still holds do not hold us.
fn finish(mut c: Command, input: Vec<u8>, limit: Duration) -> Result<Said, String> {
    // A window app must not flash a console for each call: CREATE_NO_WINDOW.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    c.stdin(if input.is_empty() { Stdio::null() } else { Stdio::piped() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| format!("Git did not start: {e}."))?;
    if let Some(mut to) = child.stdin.take() {
        thread::spawn(move || _ = to.write_all(&input));
    }
    fn all(from: Option<impl Read + Send + 'static>) -> thread::JoinHandle<Vec<u8>> {
        thread::spawn(move || {
            let mut b = vec![];
            if let Some(mut f) = from {
                let _ = f.read_to_end(&mut b);
            }
            b
        })
    }
    let (out, err) = (all(child.stdout.take()), all(child.stderr.take()));
    let (start, late) = (Instant::now(), || format!("Git took longer than {} seconds and was ended.", limit.as_secs()));
    let code = loop {
        match child.try_wait().map_err(|e| format!("Git was lost: {e}."))? {
            Some(s) => break s.code().unwrap_or(-1),
            None if start.elapsed() >= limit => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(late());
            }
            None => thread::sleep(Duration::from_millis(5)),
        }
    };
    let until = (start + limit).max(Instant::now() + Duration::from_secs(2));
    while !(out.is_finished() && err.is_finished()) {
        if Instant::now() >= until {
            return Err(late());
        }
        thread::sleep(Duration::from_millis(5));
    }
    Ok(Said { code, out: out.join().unwrap_or_default(), err: String::from_utf8_lossy(&err.join().unwrap_or_default()).into_owned() })
}

/// Whether the person said yes to this project's own programs: its hooks, its filters, its builds. Never asked, said
/// no, or no settings folder: no. An app asks before the first thing in a project that goes through [`works`].
pub fn trusted(folder: &Path) -> bool {
    Answers::mine().is_some_and(|a| a.answer(folder) == Some(true))
}

/// The person's answers to "may this project run its own programs?". They are kept in the person's own settings
/// folder, `Quarter/trusted-projects.json`, and never in a project, so that no project can say yes for itself. One
/// answer holds for the whole project: the nearest folder from here up with a `.git` in it, because Git runs that
/// project's hooks from any folder below it.
///
/// A yes is kept with the first commit of the project's repository, see [`first_commit`], and with the `.git` itself, see
/// [`mark`]. A folder that was replaced by another project under the same name asks again, and so does a fork or a second
/// clone, which begins with the same first commit. Commits, pulls and Git's own cleaning do not. A yes from before one of
/// the two was kept (`true` and nothing else, or the first commit alone) asks once more: nobody can say which copy it was
/// for. A no holds for whatever stands there.
///
/// A repository whose first commit cannot be read, most often because it has none yet, has nothing that tells it from the
/// next one. A yes to it is kept with what stands in the folder at that moment. While the app that asked is open, a change of
/// the files does not ask again, as long as it is the same `.git`.
///
/// Without a repository nothing tells one project from the next, so a yes is for what stands in the folder at that
/// moment, see [`contents`], and any change asks again. An app that runs one file asks about that file alone, with
/// [`Answers::answer_file`]: another file that lands beside it is another question. A yes to a folder where anything
/// lands is never kept, see [`never_kept`].
#[derive(Debug, Clone)]
pub struct Answers {
    file: PathBuf,
}

/// Waits for its turn to read, change and write a list, and keeps it until this is dropped. Without it, two that change the
/// list at one moment, in one program or in two, each write what they read: one answer is lost, and a trust that was just taken
/// back is there again. The folder of the list has to exist. None after five seconds, or on a disk that locks nothing: then it
/// goes on without, since a list that nobody can change is worse. The system lets go when a program ends.
pub fn turn(list: &Path) -> Option<std::fs::File> {
    let mut name = list.file_name()?.to_os_string();
    name.push(".lock");
    let f = std::fs::File::options().create(true).read(true).append(true).open(list.with_file_name(name)).ok()?;
    let begun = std::time::Instant::now();
    loop {
        match f.try_lock() {
            Ok(()) => return Some(f),
            Err(std::fs::TryLockError::WouldBlock) if begun.elapsed().as_secs() < 5 => std::thread::sleep(std::time::Duration::from_millis(5)),
            Err(_) => return None,
        }
    }
}

impl Answers {
    /// Where this person's answers are kept. Nothing when the settings folder is not known.
    pub fn mine() -> Option<Answers> {
        Some(Answers { file: settings_dir()?.join("trusted-projects.json") })
    }

    /// Answers kept in another file. For tests.
    pub fn at(file: &Path) -> Answers {
        Answers { file: file.into() }
    }

    /// The folder an answer for this one is about, to name in the question.
    pub fn project(folder: &Path) -> Option<PathBuf> {
        Some(top(&place::real(folder).ok()?))
    }

    /// What the person said about this project, or nothing when they were not asked, or were asked about another
    /// project that stood in this folder.
    pub fn answer(&self, folder: &Path) -> Option<bool> {
        let all = self.all().ok()?;
        let kept = match all.get(&key(folder)?)? {
            Value::Bool(false) => return Some(false),
            Value::Object(kept) => kept,
            _ => return None,
        };
        if !kept.get("trusted")?.as_bool()? {
            return Some(false);
        }
        let project = Answers::project(folder)?;
        let first = first_of(&project);
        if first == Some(None) && self.said_here(&key(folder)?, &project) {
            return Some(true);
        }
        // Each of them, also one that an older version did not keep yet.
        bound(&project, first).ok()?.iter().all(|(name, now)| kept.get(name) == Some(now)).then_some(true)
    }

    /// Whether the yes was given since this program was started, to a project that still has the same `.git`.
    fn said_here(&self, key: &str, project: &Path) -> bool {
        let was = SAID.lock().ok().and_then(|s| s.as_ref()?.get(&(self.file.clone(), key.to_string())).copied());
        was.is_some() && was == made(project)
    }

    /// The same about one file that is a program, such as a notebook or a pipeline, with what stands in it. In a
    /// repository the answer is that of the project. Without one it is for this file with these contents.
    pub fn answer_file(&self, file: &Path, text: &[u8]) -> Option<bool> {
        let dir = folder_of(file);
        if !in_repository(dir) && !never_kept(dir) {
            let all = self.all().ok()?;
            let kept = file_key(file).and_then(|k| all.get(&k)?.get("contents").cloned());
            if kept == Some(Value::String(text_sum(text))) {
                return Some(true);
            }
        }
        self.answer(dir)
    }

    /// Keeps a yes to one file with these contents, or to its project when it lies in a repository. False when the file
    /// lies where no yes is kept: then the yes is for this one time.
    pub fn trust_file(&self, file: &Path, text: &[u8]) -> Result<bool, String> {
        let dir = folder_of(file);
        if in_repository(dir) {
            return self.say(dir, true).map(|()| true);
        }
        if never_kept(dir) {
            return Ok(false);
        }
        let key = file_key(file).ok_or_else(|| format!("{} cannot be found, or its name cannot be kept.", file.display()))?;
        self.put(key, Value::Object(Map::from_iter([("trusted".to_string(), Value::Bool(true)), ("contents".to_string(), Value::String(text_sum(text)))]))).map(|()| true)
    }

    /// Keeps an answer. A list that could not be read is not written over.
    pub fn say(&self, folder: &Path, yes: bool) -> Result<(), String> {
        let key = key(folder).ok_or_else(|| format!("{} cannot be found, or its name cannot be kept.", folder.display()))?;
        let project = place::plain(Path::new(&key));
        let mut here = None;
        let said = if yes {
            let first = first_of(&project);
            let mut said = bound(&project, first)?;
            if said.contains_key(UNCOMMITTED) {
                here = made(&project);
            }
            said.insert("trusted".to_string(), Value::Bool(true));
            Value::Object(said)
        } else {
            Value::Bool(false)
        };
        self.put(key.clone(), said)?;
        if let Ok(mut all) = SAID.lock() {
            let all = all.get_or_insert_with(HashMap::new);
            let at = (self.file.clone(), key);
            match here {
                Some(it) => _ = all.insert(at, it),
                None => _ = all.remove(&at),
            }
        }
        Ok(())
    }

    fn put(&self, key: String, said: Value) -> Result<(), String> {
        let failed = |e: std::io::Error| format!("The answer was not kept in {}: {e}.", self.file.display());
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir).map_err(failed)?;
        }
        let _turn = turn(&self.file);
        let mut all = self.all()?;
        all.insert(key, said);
        // A reader sees the old list or the new one, never half of one.
        let half = self.file.with_extension(format!("{}.tmp", std::process::id()));
        std::fs::write(&half, format!("{:#}\n", Value::Object(all))).map_err(failed)?;
        std::fs::rename(&half, &self.file).map_err(|e| {
            let _ = std::fs::remove_file(&half);
            failed(e)
        })
    }

    fn all(&self) -> Result<Map<String, Value>, String> {
        let bytes = match std::fs::read(&self.file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Map::new()),
            Err(e) => return Err(format!("{} could not be read, so it is not written over: {e}.", self.file.display())),
            Ok(b) => b,
        };
        match serde_json::from_slice(&bytes) {
            Ok(Value::Object(all)) => Ok(all),
            _ => Err(format!("{} is not a list of answers, so it is not written over.", self.file.display())),
        }
    }
}

/// The name under which a yes to a repository without a readable first commit is kept.
const UNCOMMITTED: &str = "uncommitted";

/// Which folder `.git` is, for as long as this program runs: when it was made, and its number on the disk where the system
/// has one. See [`made`].
pub type Made = (Option<std::time::SystemTime>, u64);

/// The yes to a repository without a readable first commit that was given since this program was started, by the list of
/// answers and the project in it.
static SAID: Mutex<Option<HashMap<(PathBuf, String), Made>>> = Mutex::new(None);

/// The `.git` of this project as it is now, to know it again later in the same run of a program. None when the system tells
/// neither: then the folder cannot be told from another one. Not for a list on the disk: a number is given again.
pub fn made(project: &Path) -> Option<Made> {
    let m = project.join(".git").symlink_metadata().ok()?;
    #[cfg(unix)]
    let number = std::os::unix::fs::MetadataExt::ino(&m);
    #[cfg(not(unix))]
    let number = 0;
    let when = m.created().ok();
    (when.is_some() || number != 0).then_some((when, number))
}

/// The first commit of the repository that this folder is in, which tells a project from another one that was put in its
/// place. Asked through [`reads`], so nothing that the project names is started. None without a repository, without a
/// commit, and when Git cannot or may not read it: two such folders cannot be told apart, so None is never a match.
pub fn first_commit(folder: &Path) -> Option<String> {
    let top = top(&place::real(folder).ok()?);
    // Git passes over a .git that is not whole and looks further up. The commit it finds there is of another project.
    let (dir, shared) = kept_in(&top).ok()??;
    let head = words(&dir.join("HEAD"))?;
    let head = head.trim_end();
    let on = head.strip_prefix("ref:").map_or(head.len() >= 40 && head.bytes().all(|b| b.is_ascii_hexdigit()), |r| r.trim_start().starts_with("refs/"));
    if !on || !shared.join("objects").is_dir() || !shared.join("refs").is_dir() {
        return None;
    }
    // The "--" is for a project that has a file named HEAD.
    let said = reads(&top).text(&["log", "--max-parents=0", "--format=%H", "HEAD", "--"]).ok()?;
    said.lines().last().map(|l| l.trim().to_string()).filter(|l| !l.is_empty())
}

/// The first commit of a project that is a repository. None without a repository, and `Some(None)` for one whose first commit
/// cannot be read.
fn first_of(project: &Path) -> Option<Option<String>> {
    has_git(project).then(|| first_commit(project))
}

/// What a yes to this project is bound to: names, and the values that all have to be the same later. `first` is from
/// [`first_of`]. An error says why no yes can be kept.
fn bound(project: &Path, first: Option<Option<String>>) -> Result<Map<String, Value>, String> {
    if never_kept(project) {
        return Err(format!("Anything can land in {}, so a yes to it is never kept. Put the project into a folder of its own, or make it a Git repository of its own there.", project.display()));
    }
    match first {
        Some(Some(c)) => {
            let git = mark(project).ok_or_else(|| format!("Whether the .git of {} is that of a different copy cannot be determined, so a yes cannot be kept. Its folder cannot be read, or the disk keeps neither a time nor a number for it.", project.display()))?;
            Ok(Map::from_iter([("first_commit".to_string(), Value::String(c)), ("git".to_string(), Value::String(git))]))
        }
        Some(None) => uncommitted(project).map(|c| Map::from_iter([(UNCOMMITTED.to_string(), Value::String(c))])),
        None => contents(project).map(|c| Map::from_iter([("contents".to_string(), Value::String(c))])),
    }
}

/// Which `.git` a repository has, to know it again: when the folder that Git keeps it in was made and its number on the
/// disk, and the same of the `objects` in it. Git makes these two once and never again, while a clone, a fork or an unpacked
/// copy brings its own. The number alone is what is left on a disk that keeps no such time; a system can give a number again,
/// so there a repository that was deleted and cloned anew may not be told from the old one. None when the disk tells neither.
/// Kernel, which keeps a list of its own, asks it too: the words may not change, or every kept yes asks once more.
pub fn mark(repo: &Path) -> Option<String> {
    let dot = repo.join(".git");
    // In a worktree and in a submodule .git is a file that names the folder.
    let (mut dir, mut leads) = (dot.clone(), String::new());
    if dot.is_file() {
        let text = std::fs::read_to_string(&dot).ok()?;
        let to = text.strip_prefix("gitdir:")?.trim();
        match near(repo, to) {
            Some(d) => dir = d,
            // On a different drive or computer, which is not asked: the file itself and where it leads have to stay.
            None => leads = format!(" {to}"),
        }
    }
    let one = |p: &Path| {
        let m = p.metadata().ok()?;
        #[cfg(unix)]
        let number = std::os::unix::fs::MetadataExt::ino(&m);
        #[cfg(not(unix))]
        let number = 0u64;
        let when = m.created().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
        (when != 0 || number != 0).then(|| format!("{when}.{number}"))
    };
    // A worktree has no objects of its own. Windows can give a folder that takes the name of a deleted one the time of that
    // one, for a few seconds, and does not do so for what is in it.
    Some(format!("{} {}{leads}", one(&dir)?, one(&dir.join("objects")).unwrap_or_default()))
}

/// What tells a repository without a readable first commit from the next one: one SHA-256 over what stands in its folder,
/// with the hooks and the settings in its `.git`. Kernel, which keeps a list of its own, asks it too. An error says why no yes
/// can be kept.
pub fn uncommitted(project: &Path) -> Result<String, String> {
    // A .git that lies elsewhere has its hooks and settings elsewhere, where a change is not seen from here.
    if !project.join(".git").symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return Err(format!("The first commit of {} cannot be read, and its .git lies in another folder, so a yes cannot be kept. Make a first commit, or see with git status why Git does not read it.", project.display()));
    }
    contents(project)
}

fn has_git(folder: &Path) -> bool {
    folder.join(".git").symlink_metadata().is_ok()
}

/// Whether a yes can be bound to the repository that this folder is in. Not to one that is the home folder itself, as
/// some people keep their settings: it would be a yes to everything below.
fn in_repository(folder: &Path) -> bool {
    Answers::project(folder).is_some_and(|p| has_git(&p) && !never_kept(&p))
}

/// The folder of a file that was named without one is "", which is the current folder.
fn folder_of(file: &Path) -> &Path {
    file.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."))
}

fn file_key(file: &Path) -> Option<String> {
    file.canonicalize().ok()?.to_str().map(String::from)
}

/// A text by its SHA-256. The line ends and the mark at the beginning do not count: an editor shows the text without them.
fn text_sum(text: &[u8]) -> String {
    let text = text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(text);
    let plain: Vec<u8> = text.iter().enumerate().filter(|(i, b)| !(**b == b'\r' && text.get(i + 1) == Some(&b'\n'))).map(|x| *x.1).collect();
    hex(&Sha256::digest(plain))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A folder of at most this many files and bytes can be held against a yes. Each question reads them all.
const MOST_FILES: usize = 5_000;
const MOST_BYTES: u64 = 64 * 1024 * 1024;
/// Not counted as contents: what the system and Quarter itself leave in a folder, and the reports and tables that a run
/// writes, which are no code. Everything else counts, also what a name with a dot in front hides.
const ASIDE: &[&str] = &[".DS_Store", "Thumbs.db", "desktop.ini", ".entropy", ".out"];
const RESULTS: &[&str] = &["csv", "html", "xlsx", "xml"];
/// Of the project's own .git: what Git writes by itself while a person works. Its settings and its hooks count.
const GIT_OWN: &[&str] = &["index", "logs", "objects"];

/// Everything that stands in a folder without a first commit to know it by, as one SHA-256 over the names and the bytes. A
/// link counts with where it leads and with the file behind it; a folder behind a link is not walked into.
fn contents(folder: &Path) -> Result<String, String> {
    let failed = |p: &Path, e: std::io::Error| format!("{} could not be read, so a yes cannot be kept: {e}.", p.display());
    let dot = folder.join(".git");
    let large = || {
        let (why, way) = if has_git(folder) { ("has no first commit that can be read", "Make a first commit, or see with git status why Git does not read it.") } else { ("is not in Git", "Make it a Git repository.") };
        format!("{} {why} and is too large to look through each time (more than {MOST_FILES} files or {} MB), so a yes cannot be kept. {way}", folder.display(), MOST_BYTES / 1024 / 1024)
    };
    let (mut all, mut next) = (vec![], vec![folder.to_path_buf()]);
    while let Some(d) = next.pop() {
        for e in std::fs::read_dir(&d).map_err(|e| failed(&d, e))? {
            let e = e.map_err(|e| failed(&d, e))?;
            let (p, kind) = (e.path(), e.file_type().map_err(|x| failed(&d, x))?);
            if ASIDE.iter().any(|n| e.file_name() == *n) || (d == dot && GIT_OWN.iter().any(|n| e.file_name() == *n)) {
                continue;
            }
            if kind.is_dir() {
                next.push(p);
            } else if d.starts_with(&dot) || !(kind.is_file() && p.extension().is_some_and(|x| RESULTS.iter().any(|r| x.eq_ignore_ascii_case(r)))) {
                all.push(p);
            }
            if all.len() + next.len() > MOST_FILES {
                return Err(large());
            }
        }
    }
    all.sort();
    let (mut sum, mut left) = (Sha256::new(), MOST_BYTES);
    // Each part with its length in front, so that no two folders give the same row of bytes.
    let mut add = |part: &[u8]| {
        sum.update((part.len() as u64).to_le_bytes());
        sum.update(part);
    };
    for p in &all {
        add(p.strip_prefix(folder).unwrap_or(p).as_os_str().as_encoded_bytes());
        add(std::fs::read_link(p).map(|to| to.into_os_string().into_encoded_bytes()).unwrap_or_default().as_slice());
        // Neither a pipe, which would never end, nor a link that leads nowhere.
        if !p.metadata().is_ok_and(|m| m.is_file()) {
            add(b"no file");
            continue;
        }
        let mut bytes = vec![];
        std::fs::File::open(p).and_then(|f| f.take(left + 1).read_to_end(&mut bytes)).map_err(|e| failed(p, e))?;
        left = left.checked_sub(bytes.len() as u64).ok_or_else(large)?;
        add(&bytes);
    }
    Ok(hex(&sum.finalize()))
}

/// Whether this is a folder where anything can land: home, Downloads, Desktop or the temporary folder, or one that holds
/// one of these. A yes to it would be a yes to files that are not there yet, so none is kept.
pub fn never_kept(folder: &Path) -> bool {
    let Ok(real) = folder.canonicalize() else { return false };
    landings(&|k| std::env::var_os(k), std::env::temp_dir()).iter().filter_map(|p| p.canonicalize().ok()).any(|p| p.starts_with(&real))
}

fn landings(var: &dyn Fn(&str) -> Option<OsString>, temp: PathBuf) -> Vec<PathBuf> {
    let var = |k: &str| var(k).map(PathBuf::from);
    let mut all = vec![temp];
    if cfg!(unix) {
        all.extend(["/tmp", "/var/tmp"].map(PathBuf::from));
    }
    for home in ["HOME", "USERPROFILE"].iter().filter_map(|k| var(*k)) {
        all.extend([home.join("Downloads"), home.join("Desktop")]);
        // On Linux these two have a name in the person's language: XDG_DOWNLOAD_DIR="$HOME/T\u{e9}l\u{e9}chargements".
        let named = std::fs::read_to_string(home.join(".config/user-dirs.dirs")).unwrap_or_default();
        for to in named.lines().filter_map(|l| ["XDG_DOWNLOAD_DIR=", "XDG_DESKTOP_DIR="].iter().find_map(|k| l.trim().strip_prefix(*k))) {
            let to = to.trim_matches('"');
            all.push(to.strip_prefix("$HOME").map_or_else(|| PathBuf::from(to), |r| home.join(r.trim_start_matches('/'))));
        }
        all.push(home);
    }
    // Windows can keep the desktop in OneDrive.
    all.extend(["OneDrive", "OneDriveConsumer", "OneDriveCommercial"].iter().filter_map(|k| var(*k)).map(|d| d.join("Desktop")));
    all.retain(|p| p.is_absolute());
    all
}

/// The whole path of the project, as the system gives it back (on Windows with its `\\?\`, as the answers have always been
/// kept). A name that is not Unicode is never trusted.
fn key(folder: &Path) -> Option<String> {
    top(&folder.canonicalize().ok()?).to_str().map(String::from)
}

/// The folder of Quarter in this person's own settings, for an answer that belongs to them and not to a project.
pub fn settings_dir() -> Option<PathBuf> {
    quarter_dir(&|k| std::env::var_os(k), std::env::consts::OS)
}

/// `Quarter` in the person's own settings folder, the same place as `quarter_kit::settings::quarter_dir`. Only a whole
/// path counts, so that a variable that is empty or relative never puts the answers into the folder of a project.
fn quarter_dir(var: &dyn Fn(&str) -> Option<OsString>, os: &str) -> Option<PathBuf> {
    let var = |k: &str| var(k).map(PathBuf::from).filter(|p| p.is_absolute());
    let base = match os {
        "windows" => var("APPDATA")?,
        "macos" => var("HOME")?.join("Library/Application Support"),
        _ => var("XDG_CONFIG_HOME").or_else(|| Some(var("HOME")?.join(".config")))?,
    };
    Some(base.join("Quarter"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("quarter-git-unit-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_calls_of_the_apps_read_and_the_rest_does_not() {
        let fine: &[&[&str]] = &[
            &["status", "--porcelain=v2", "-z", "--branch", "--untracked-files=all"],
            &["status", "--ignore-submodules"],
            &["status", "--ignore-submodules=all"],
            &["diff", "--numstat", "-z", "--no-renames", "HEAD"],
            &["diff", "--no-ext-diff", "--no-textconv"],
            &["log", "--branches", "--remotes", "--tags", "HEAD", "--topo-order", "-z", "-n50", "--format=%H%x1f%P%x1f%an%x1f%aI%x1f%D%x1f%s"],
            &["log", "-1", "--format=%ct", "HEAD"],
            &["log", "--max-parents=0", "--format=%H", "HEAD", "--"],
            &["show", "HEAD:a.c"],
            &["blame", "--porcelain", "--", "a.c"],
            &["blame", "--porcelain", "--", "--output=x"],
            &["cat-file", "--batch"],
            &["cat-file", "blob", "HEAD:a.c"],
            &["ls-files", "-z", "--others", "--ignored", "--exclude-standard", "--directory"],
            &["ls-tree", "-r", "-z", "HEAD", "--", "a.c"],
            &["hash-object", "--", "a.c"],
            &["hash-object", "--", "-w"],
            &["for-each-ref", "--sort=-committerdate", "--format=%(refname:short)", "refs/heads"],
            &["rev-parse", "--short", "HEAD"],
            &["config", "user.name"],
            &["remote", "get-url", "origin"],
        ];
        for c in fine {
            assert_eq!(may_read(c), Ok(()), "{c:?}");
        }
        let refused: &[&[&str]] = &[
            &[],
            &["commit", "-m", "x"],
            &["checkout", "main"],
            &["-c", "core.fsmonitor=x", "status"],
            &["config", "user.name", "Other"],
            &["config", "--unset", "user.name"],
            &["remote", "add", "x", "y"],
            &["hash-object", "-w", "a.c"],
            &["diff", "--ext-diff"],
            &["diff", "--output=x"],
            &["log", "--format=%G?"],
            &["log", "--pretty=tformat:%GS"],
            &["log", "--show-signature"],
            &["cat-file", "--filters", "HEAD:a.c"],
            // The start of a long option is all of it to cat-file, for-each-ref, status and ls-files.
            &["cat-file", "--textc", "HEAD:a.c"],
            &["cat-file", "--filt", "HEAD:a.c"],
            &["for-each-ref", "--format=%(signature)"],
            &["for-each-ref", "--format", "%(signature:grade)"],
            &["for-each-ref", "--form", "%(signature)"],
            &["for-each-ref", "--sort=signature:grade"],
            &["for-each-ref", "--sort", "signature"],
            // Into a submodule, whose settings nobody looked at.
            &["diff", "--submodule=diff"],
            &["log", "-p", "--submodule"],
            &["status", "--ignore-submodules=none"],
            &["status", "--ignore-submodules=untracked"],
            &["status", "--ignore-sub=none"],
            &["ls-files", "--recurse-submodules"],
            &["ls-files", "--recurse"],
        ];
        for c in refused {
            assert!(may_read(c).is_err_and(|e| e.contains("does not only read")), "{c:?}");
        }
    }

    #[test]
    fn each_setting_of_a_project_is_known_or_said() {
        let none: Vec<(String, String)> = vec![];
        for (name, value) in [
            ("core.repositoryformatversion", "0"),
            ("core.autocrlf", "true"),
            ("core.longpaths", "true"),
            ("core.symlinks", "false"),
            ("core.ignorecase", "true"),
            ("core.fscache", "true"),
            ("core.fsmonitor", "C:/Users/x/watch.exe"),
            ("core.hookspath", "NUL"),
            ("Core.AutoCRLF", "input"),
            ("extensions.worktreeconfig", "true"),
            ("remote.origin.url", "C:\\Users\\x\\theirs"),
            ("user.name", "T"),
            ("diff.x.textconv", "C:/tool.exe"),
            ("filter.lfs.clean", "git-lfs clean -- %f"),
            ("filter.lfs.process", "git-lfs filter-process"),
            ("include.path", "../theirs.cfg"),
            ("includeif.gitdir:C:/work/.path", "x"),
            ("lfs.url", "https://example.com/lfs"),
            ("lfs.https://example.com/lfs.access", "basic"),
            ("tgit.icon", "Resources/app.ico"),
            ("bugtraq.warnIfNoIssue", "true"),
            ("webviewer.revision", "https://example.com/%REVISION%"),
            ("commitGraph.generationVersion", "1"),
            ("feature.manyFiles", "true"),
            ("reset.quiet", "true"),
            ("core.hideDotFiles", "dotGitOnly"),
            ("core.configLockTimeout", "150"),
            ("svn-remote.svn.fetch", "trunk:refs/remotes/origin/trunk"),
        ] {
            assert_eq!(against(name, value), Ok(none.clone()), "{name}");
        }
        let blank = |d: &str| vec![(format!("filter.{d}.clean"), String::new()), (format!("filter.{d}.smudge"), String::new()), (format!("filter.{d}.process"), String::new()), (format!("filter.{d}.required"), "false".into())];
        assert_eq!(against("filter.x.clean", "C:\\tool.exe %f"), Ok(blank("x")));
        assert_eq!(against("filter.lfs.clean", "git-lfs.exe clean -- %f"), Ok(blank("lfs")));
        assert_eq!(against("filter.o=d d.clean", "x"), Ok(blank("o=d d")));
        assert_eq!(against("filter.a.b.smudge", "x"), Ok(blank("a.b")));
        assert_eq!(against("hook.x.command", "x"), Ok(vec![("hook.x.event".into(), String::new()), ("hook.x.enabled".into(), "false".into())]));
        assert_eq!(against("core.useBuiltinFSMonitor", "true"), Ok(vec![("core.useBuiltinFSMonitor".into(), "false".into())]));
        for name in ["wizard.command", "core.wizard", "core.x.fsmonitor", "extensions.wizard", "pretty.mine", "lfs.extension.x.clean", "lfs.Extension.x.smudge", "lfs.customtransfer.x.path"] {
            assert!(against(name, "x").is_err_and(|e| e.contains(&format!("\"{name}\""))), "{name}");
        }
        // Next to the settings that common programs write: those that name a program or a plug-in, those that nobody
        // has written yet, and a name in between that does not belong there.
        for name in [
            "bugtraq.providerUuid", "bugtraq.providerUuid64", "bugtraq.providerParams", "tgit.hook", "tgit.x.icon", "feature.wizard", "feature.x.manyFiles", "reset.wizard", "commitGraph.wizard", "core.virtualFilesystem",
            "core.alternateRefsCommand", "core.unsetEnvVars", "core.x.useBuiltinFSMonitor", "uploadpack.packObjectsHook", "svn.authorsProg", "svn-remote.svn.wizard",
        ] {
            assert!(against(name, "x").is_err_and(|e| e.contains(&format!("\"{name}\""))), "{name}");
        }
    }

    #[test]
    fn the_list_of_settings_is_read_as_git_writes_it() {
        // As Git for Windows writes it: the project's own file from the top of the project, other files by their
        // whole path with a drive letter and forward slashes, a name without a value, and a value over two lines.
        let text = "system\0file:C:/Program Files/Git/etc/gitconfig\0core.autocrlf\ntrue\0\
                    global\0file:C:/Users/Ann Lee/.gitconfig\0core.longpaths\ntrue\0\
                    local\0file:.git/config\0core.bare\nfalse\0\
                    local\0file:.git/config\0core.flag\0\
                    local\0file:.git/../theirs.cfg\0filter.y.clean\nx\0\
                    worktree\0file:C:/work/p/.git/worktrees/w/config.worktree\0core.sparsecheckout\ntrue\0\
                    local\0file:.git/config\0user.name\nTwo\nlines\0\
                    command\0command line:\0core.hooksPath\nC:/Program Files/Git/cmd/git.exe\0";
        let e = entries(text);
        assert_eq!(e.len(), 8);
        assert_eq!(e[0], Entry { scope: "system", origin: "file:C:/Program Files/Git/etc/gitconfig", name: "core.autocrlf", value: "true" });
        assert_eq!((e[3].name, e[3].value), ("core.flag", ""));
        assert_eq!((e[6].name, e[6].value), ("user.name", "Two\nlines"));
        assert_eq!((e[7].scope, e[7].origin, e[7].value), ("command", "command line:", "C:/Program Files/Git/cmd/git.exe"));
        assert!(entries("").is_empty() && entries("local\0file:.git/config").is_empty());

        let top = std::env::temp_dir().join("p");
        assert_eq!(origin_file(&top, "file:.git/config"), Some(top.join(".git/config")));
        assert_eq!(origin_file(&top, "file:.git/../theirs.cfg"), Some(top.join(".git/../theirs.cfg")));
        let whole = std::env::temp_dir().join("elsewhere/config");
        assert_eq!(origin_file(&top, &format!("file:{}", whole.display())), Some(whole));
        assert_eq!(origin_file(&top, "command line:"), None);
        assert_eq!(origin_file(&top, "blob:HEAD:.gitmodules"), None);
        assert_eq!(origin_file(&top, "file:"), None);
    }

    #[test]
    #[cfg(windows)]
    fn a_drive_letter_with_forward_slashes_is_a_whole_path() {
        let top = Path::new(r"D:\work\p");
        assert_eq!(origin_file(top, "file:C:/Users/Ann Lee/.gitconfig"), Some(PathBuf::from(r"C:\Users\Ann Lee\.gitconfig")));
        assert_eq!(origin_file(top, "file:.git/config"), Some(PathBuf::from(r"D:\work\p\.git\config")));
    }

    #[test]
    fn the_top_of_a_project_is_the_nearest_folder_with_a_git_in_it() {
        let d = temp("top");
        let deep = d.join("sub/deeper");
        std::fs::create_dir_all(&deep).unwrap();
        assert_eq!(top(&deep), deep, "without any .git the folder itself");
        std::fs::create_dir_all(d.join(".git")).unwrap();
        assert_eq!(top(&deep), d);
        // A worktree or a submodule has a file .git.
        std::fs::write(d.join("sub/.git"), "gitdir: ../.git/modules/sub\n").unwrap();
        assert_eq!(top(&deep), d.join("sub"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn git_is_not_sent_to_another_computer_by_a_git_file() {
        let d = temp("away");
        for (to, fine) in [("../main/.git/worktrees/p", true), ("//host/share/x", false), (r"\\host\share", false), ("Z:/x", false)] {
            std::fs::write(d.join(".git"), format!("gitdir: {to}\n")).unwrap();
            assert_eq!(stays(&d).is_ok(), fine, "{to}");
        }
        assert!(reads(&d).run(&["status"]).is_err_and(|e| e.contains("another computer")));
        std::fs::create_dir_all(d.join("own")).unwrap();
        std::fs::write(d.join(".git"), "gitdir: own\n").unwrap();
        std::fs::write(d.join("own/commondir"), "//host/share\n").unwrap();
        assert!(stays(&d).is_err(), "the second step");
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Only a `.git` that is a file was looked at. Git reads `commondir` in a folder `.git` as well.
    #[test]
    fn git_is_not_sent_to_another_computer_from_inside_a_git_folder() {
        let d = temp("away-folder");
        let git = d.join(".git");
        std::fs::create_dir_all(git.join("objects/info")).unwrap();
        assert_eq!(stays(&d), Ok(()));
        for (to, fine) in [("../main/.git\n", true), (".\n", true), ("//host/share\n", false), (r"\\host\share", false), ("Z:/x\n", false)] {
            std::fs::write(git.join("commondir"), to).unwrap();
            assert_eq!(stays(&d).is_ok(), fine, "{to}");
        }
        // Signs that are no UTF-8 do not hide where it leads.
        std::fs::write(git.join("commondir"), b"//host/share\xff\n").unwrap();
        assert!(stays(&d).is_err());
        std::fs::write(git.join("commondir"), "//host/share\n").unwrap();
        assert!(reads(&d).run(&["status"]).is_err_and(|e| e.contains("another computer")));
        assert_eq!(first_commit(&d), None);
        std::fs::remove_file(git.join("commondir")).unwrap();
        // The store of a shared clone, and one that such a store borrows from in turn.
        let list = git.join("objects/info/alternates");
        for (to, fine) in [("/srv/main/.git/objects\n", true), ("# //host/x\n\n../../main/objects\n", true), ("../x\n//host/share\n", false), (r"\\host\share\objects", false), ("\"\\057\\057host/share\"\n", false)] {
            std::fs::write(&list, to).unwrap();
            assert_eq!(stays(&d).is_ok(), fine, "{to}");
        }
        std::fs::create_dir_all(d.join("other/objects/info")).unwrap();
        std::fs::write(&list, "../../other/objects\n").unwrap();
        assert_eq!(stays(&d), Ok(()));
        std::fs::write(d.join("other/objects/info/alternates"), "//host/share\n").unwrap();
        assert!(stays(&d).is_err(), "the second store");
        // One that borrows from itself comes to an end.
        std::fs::write(&list, "../objects\n").unwrap();
        assert_eq!(stays(&d), Ok(()));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_folder_too_long_for_windows_is_reached_with_dash_c() {
        let base = std::env::temp_dir();
        assert_eq!(place(&base), (base.clone(), None));
        let long = base.join("a".repeat(100)).join("b".repeat(100)).join("c".repeat(100));
        let (at, far) = place(&long);
        assert_eq!(far.as_deref(), Some(long.as_path()));
        assert!(long.starts_with(&at) && at != long && at.to_string_lossy().encode_utf16().count() <= ROOM, "{}", at.display());
        // Windows counts in UTF-16: a sign outside the first plane counts twice. 130 of them are too long below any
        // temporary folder, also a short one such as /tmp, and would not be if each counted once.
        assert!(place(&Path::new("/tmp").join("\u{1F600}".repeat(130))).1.is_some());
        assert!(place(&Path::new("/tmp").join("\u{e9}".repeat(130))).1.is_none());
        assert!(place(&base.join("\u{e9}".repeat(150))).1.is_none() || base.to_string_lossy().encode_utf16().count() + 151 > ROOM);
    }

    #[test]
    fn cmd_exe_looks_for_programs_in_the_folder_only_where_that_is_wanted() {
        let (exe, cmd, bat) = (Path::new("C:/Git/cmd/git.exe"), Path::new("C:/Git/cmd/git.CMD"), Path::new("C:/Git/cmd/git.bat"));
        assert!(no_search_here(exe, Way::Reads) && no_search_here(cmd, Way::Reads));
        assert!(no_search_here(cmd, Way::Works) && no_search_here(cmd, Way::Clones) && no_search_here(bat, Way::Clones));
        assert!(!no_search_here(exe, Way::Works) && !no_search_here(exe, Way::Clones));
    }

    #[test]
    fn variables_of_the_person_that_begin_with_git_stay_out_in_any_case() {
        for name in ["GIT_DIR", "git_dir", "Git_Work_Tree", "GIT_CONFIG_COUNT", "Git_Config_Count", "GIT_CONFIG_KEY_0", "git_config_value_0", "GIT_CONFIG_PARAMETERS", "GIT_EXTERNAL_DIFF", "GIT_SSH_COMMAND"] {
            assert!(!kept(OsStr::new(name)), "{name}");
        }
        for name in ["GIT_CONFIG_GLOBAL", "Git_Config_Global", "git_config_nosystem", "GIT_EXEC_PATH", "PATH", "Path", "HOME", "APPDATA", "PATHEXT"] {
            assert!(kept(OsStr::new(name)), "{name}");
        }
    }

    #[test]
    fn git_is_looked_for_as_the_system_would() {
        assert_eq!(names(false, Some(OsStr::new(".COM;.EXE;.BAT;.CMD"))), ["git"]);
        assert_eq!(names(true, Some(OsStr::new(".COM;.EXE;.BAT;.CMD;.VBS;.VBE;.JS;.JSE;.WSF;.WSH;.MSC;.PY;.PYW;.PS1"))), ["git.com", "git.exe", "git.bat", "git.cmd"]);
        assert_eq!(names(true, Some(OsStr::new(" .Cmd ; .exe;;.EXE"))), ["git.cmd", "git.exe"]);
        assert_eq!(names(true, None), ["git.com", "git.exe", "git.bat", "git.cmd"]);
        assert_eq!(names(true, Some(OsStr::new(".PS1"))), ["git.com", "git.exe", "git.bat", "git.cmd"]);

        // An old installer's cmd\git.cmd comes before a later git.exe, as in a terminal. In one folder, the order of PATHEXT.
        let d = temp("find");
        let (old, new, both, project) = (d.join("old/cmd"), d.join("new/bin"), d.join("both"), d.join("project"));
        for (dir, file) in [(&old, "git.cmd"), (&new, "git.exe"), (&both, "git.cmd"), (&both, "git.exe"), (&project, "git.exe")] {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join(file), "").unwrap();
        }
        // A folder that is called git.exe is not Git.
        std::fs::create_dir_all(d.join("odd/git.exe")).unwrap();
        let windows = names(true, Some(OsStr::new(".COM;.EXE;.BAT;.CMD")));
        let path = |dirs: &[&Path]| std::env::join_paths(dirs).unwrap();
        assert_eq!(find_in(&path(&[&d.join("odd"), &old, &new]), &windows, &project), Some(old.join("git.cmd")));
        assert_eq!(find_in(&path(&[&new, &old]), &windows, &project), Some(new.join("git.exe")));
        assert_eq!(find_in(&path(&[&both]), &windows, &project), Some(both.join("git.exe")));
        // Not one that the project brings, and no folder that PATH names relative to where the app happens to be.
        assert_eq!(find_in(&path(&[&project, &new]), &windows, &project), Some(new.join("git.exe")));
        assert_eq!(find_in(&path(&[Path::new("project"), &new]), &windows, &project), Some(new.join("git.exe")));
        assert_eq!(find_in(&path(&[&old]), &names(false, None), &project), None);
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Even a command that runs hooks, under the rules of a reading call, runs none: not the project's own, and not one
    /// in a folder of the project named like the place the hooks are sent to.
    #[test]
    fn under_the_rules_of_reading_no_hook_runs() {
        let d = temp("hooks");
        let w = works(&d);
        for a in [&["init", "-q"][..], &["config", "user.name", "T"], &["config", "user.email", "t@example.com"], &["config", "commit.gpgsign", "false"]] {
            assert!(w.run(a).is_ok_and(|s| s.code == 0), "{a:?}");
        }
        let ran = d.join(".git/it-ran");
        let hook = format!("#!/bin/sh\necho x > '{}'\n", ran.display().to_string().replace('\\', "/"));
        for dir in [".git/hooks", "NUL", "nul", "dev/null"] {
            // On Windows no folder can have this name, so there is no trap to lay.
            if cfg!(windows) && dir.eq_ignore_ascii_case("nul") {
                continue;
            }
            std::fs::create_dir_all(d.join(dir)).unwrap();
            for h in ["pre-commit", "commit-msg", "post-commit", "reference-transaction"] {
                let f = d.join(dir).join(h);
                std::fs::write(&f, &hook).unwrap();
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
                }
            }
        }
        // The trap works: a plain commit runs the project's own hook.
        assert!(w.run(&["commit", "-q", "--allow-empty", "-m", "one"]).is_ok_and(|s| s.code == 0));
        assert!(ran.exists(), "the trap does not work, so this shows nothing");
        std::fs::remove_file(&ran).unwrap();
        let exe = find(&d).unwrap();
        let s = reads(&d).start(&exe, &["commit", "-q", "--allow-empty", "-m", "two"], &[], vec![]).unwrap();
        assert_eq!(s.code, 0, "{}", s.err);
        assert!(!ran.exists(), "a hook ran under the rules of reading");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_settings_folder_is_a_whole_path_or_none() {
        let home = std::env::temp_dir().join("home-of-ann");
        let vars = |pairs: Vec<(&'static str, OsString)>| move |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.clone());
        let with_home = vars(vec![("HOME", home.clone().into()), ("APPDATA", home.join("AppData/Roaming").into())]);
        assert_eq!(quarter_dir(&with_home, "macos"), Some(home.join("Library/Application Support/Quarter")));
        assert_eq!(quarter_dir(&with_home, "linux"), Some(home.join(".config/Quarter")));
        assert_eq!(quarter_dir(&with_home, "windows"), Some(home.join("AppData/Roaming/Quarter")));
        let xdg = vars(vec![("HOME", home.clone().into()), ("XDG_CONFIG_HOME", home.join("cfg").into())]);
        assert_eq!(quarter_dir(&xdg, "linux"), Some(home.join("cfg/Quarter")));
        // Empty or relative: the answers would land wherever the app runs, maybe in a project.
        let bad = vars(vec![("HOME", "".into()), ("APPDATA", "AppData".into()), ("XDG_CONFIG_HOME", "cfg".into())]);
        for os in ["macos", "linux", "windows"] {
            assert_eq!(quarter_dir(&bad, os), None, "{os}");
        }
        let relative_xdg = vars(vec![("HOME", home.clone().into()), ("XDG_CONFIG_HOME", "cfg".into())]);
        assert_eq!(quarter_dir(&relative_xdg, "linux"), Some(home.join(".config/Quarter")));
    }

    #[test]
    fn an_answer_is_kept_for_the_whole_project_and_outside_it() {
        let d = temp("answers");
        let (project, other) = (d.join("project"), d.join("other"));
        std::fs::create_dir_all(project.join(".git")).unwrap();
        std::fs::create_dir_all(project.join("src/deep")).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        let a = Answers::at(&d.join("settings/Quarter/trusted-projects.json"));
        assert_eq!((a.answer(&project), a.answer(&other)), (None, None), "never asked");
        a.say(&project.join("src/deep"), true).unwrap();
        assert_eq!(a.answer(&project), Some(true), "said from a folder below, it holds for the project");
        assert_eq!(a.answer(&project.join("src")), Some(true));
        assert_eq!(a.answer(&other), None);
        a.say(&other, false).unwrap();
        assert_eq!((a.answer(&project), a.answer(&other)), (Some(true), Some(false)));
        a.say(&project, false).unwrap();
        assert_eq!(a.answer(&project), Some(false), "the last answer counts");
        assert_eq!(Answers::project(&project.join("src")), Some(place::real(&project).unwrap()));
        // Nothing of it is in a project, and no half file is left. The empty lock stays: taking it away would break the turns.
        let mut names: Vec<_> = std::fs::read_dir(d.join("settings/Quarter")).unwrap().flatten().map(|e| e.file_name()).collect();
        names.sort();
        assert_eq!(names, ["trusted-projects.json", "trusted-projects.json.lock"]);
        assert!(std::fs::read_dir(&project).unwrap().flatten().all(|e| e.file_name() != "trusted-projects.json"));
        // A folder that is not there is never trusted.
        assert_eq!(a.answer(&d.join("gone")), None);
        assert!(a.say(&d.join("gone"), true).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }

    /// A repository with one commit, whose words make it another one than the next.
    fn repository(at: &Path, words: &str) {
        std::fs::create_dir_all(at).unwrap();
        std::fs::write(at.join("HEAD"), words).unwrap();
        for a in [&["init", "-q"][..], &["add", "-A"], &["-c", "user.name=T", "-c", "user.email=t@e.com", "-c", "commit.gpgsign=false", "commit", "-q", "-m", words]] {
            assert!(works(at).run(a).is_ok_and(|s| s.code == 0), "{a:?}");
        }
    }

    #[test]
    fn a_project_that_was_replaced_under_the_same_name_asks_again() {
        let d = temp("replaced");
        let p = d.join("p");
        let a = Answers::at(&d.join("trusted-projects.json"));
        repository(&p, "mine");
        let first = first_commit(&p);
        assert!(first.as_ref().is_some_and(|c| c.len() >= 40), "{first:?}");
        a.say(&p, true).unwrap();
        assert_eq!(a.answer(&p), Some(true));
        // More commits are the same project.
        assert!(works(&p).run(&["-c", "user.name=T", "-c", "user.email=t@e.com", "-c", "commit.gpgsign=false", "commit", "-q", "--allow-empty", "-m", "more"]).is_ok_and(|s| s.code == 0));
        assert_eq!((first_commit(&p), a.answer(&p)), (first, Some(true)));

        std::fs::rename(&p, d.join("away")).unwrap();
        repository(&p, "theirs");
        assert_eq!(a.answer(&p), None, "another repository");
        std::fs::rename(&p, d.join("theirs")).unwrap();
        std::fs::create_dir_all(&p).unwrap();
        assert_eq!(a.answer(&p), None, "a folder without a repository");
        std::fs::remove_dir_all(&p).unwrap();
        std::fs::rename(d.join("away"), &p).unwrap();
        assert_eq!(a.answer(&p), Some(true), "the project itself is back");

        // A no holds for whatever is put there.
        a.say(&p, false).unwrap();
        std::fs::rename(&p, d.join("away")).unwrap();
        std::fs::rename(d.join("theirs"), &p).unwrap();
        assert_eq!(a.answer(&p), Some(false));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn answers_that_are_given_at_one_moment_are_all_kept() {
        let d = temp("one-moment");
        let list = d.join("list/answers.json");
        std::thread::scope(|all| {
            for t in 0..8 {
                let (d, list) = (&d, &list);
                all.spawn(move || {
                    for n in 0..12 {
                        let p = d.join(format!("p{t}-{n}"));
                        std::fs::create_dir_all(&p).unwrap();
                        Answers::at(list).say(&p, false).unwrap();
                    }
                });
            }
        });
        assert_eq!(Answers::at(&list).all().unwrap().len(), 96, "one that wrote at the same moment took the others out");
        std::fs::remove_dir_all(d).unwrap();
    }

    /// A fork and a second clone begin with the same first commit, so the yes to the one fitted the other in its place, in
    /// every app that asks this list.
    #[test]
    fn a_fork_in_the_place_of_a_trusted_repository_asks_again_and_ordinary_work_does_not() {
        let d = temp("fork");
        let (p, fork, away) = (d.join("p"), d.join("fork"), d.join("away"));
        let a = Answers::at(&d.join("trusted-projects.json"));
        let commit = |at: &Path, words: &str| assert!(works(at).run(&["-c", "user.name=T", "-c", "user.email=t@e.com", "-c", "commit.gpgsign=false", "commit", "-q", "--allow-empty", "-m", words]).is_ok_and(|s| s.code == 0), "{words}");
        repository(&p, "mine");
        assert!(works(&d).run(&["clone", "-q", p.to_str().unwrap(), fork.to_str().unwrap()]).is_ok_and(|s| s.code == 0));
        commit(&fork, "theirs");
        a.say(&p, true).unwrap();
        // What a person does all day: a commit, the cleaning that Git does by itself, and a branch.
        commit(&p, "more");
        assert_eq!(a.answer(&p), Some(true), "a commit asked again");
        assert!(works(&p).run(&["gc", "-q", "--prune=now"]).is_ok_and(|s| s.code == 0));
        assert!(works(&p).run(&["checkout", "-q", "-b", "other"]).is_ok_and(|s| s.code == 0));
        assert_eq!(a.answer(&p), Some(true), "git gc or a branch asked again");

        // The second repository takes the place.
        std::fs::rename(&p, &away).unwrap();
        std::fs::rename(&fork, &p).unwrap();
        assert!(first_commit(&p).is_some());
        assert_eq!(first_commit(&p), first_commit(&away), "the test needs two with one first commit");
        assert_eq!(a.answer(&p), None, "the fork has the yes of the one before it");
        // And the one that was trusted is back.
        std::fs::rename(&p, &fork).unwrap();
        std::fs::rename(&away, &p).unwrap();
        assert_eq!(a.answer(&p), Some(true), "the trusted one itself asked again");
        std::fs::remove_dir_all(d).unwrap();
    }

    /// The lists that are on the disks now hold the first commit and no `.git`.
    #[test]
    fn a_yes_that_was_kept_with_the_first_commit_alone_asks_once_more() {
        let d = temp("first-alone");
        let p = d.join("p");
        let file = d.join("trusted-projects.json");
        let a = Answers::at(&file);
        repository(&p, "mine");
        for git in [None, Some(serde_json::json!(null)), Some(serde_json::json!(7)), Some(serde_json::json!(""))] {
            let mut old = serde_json::json!({"trusted": true, "first_commit": first_commit(&p).unwrap()});
            if let Some(git) = &git {
                old["git"] = git.clone();
            }
            std::fs::write(&file, Value::Object(Map::from_iter([(key(&p).unwrap(), old)])).to_string()).unwrap();
            assert_eq!(a.answer(&p), None, "{git:?}");
        }
        a.say(&p, true).unwrap();
        assert_eq!(a.answer(&p), Some(true), "one new yes is enough");
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Without a readable first commit a yes was bound to an empty text, which fitted every other repository of that kind.
    #[test]
    fn a_yes_to_a_repository_without_a_first_commit_fits_no_other_one() {
        let d = temp("uncommitted");
        let p = d.join("p");
        let file = d.join("trusted-projects.json");
        let a = Answers::at(&file);
        let make = |text: &str| {
            std::fs::create_dir_all(&p).unwrap();
            assert!(works(&p).run(&["init", "-q"]).is_ok_and(|s| s.code == 0));
            std::fs::write(p.join("a.c"), text).unwrap();
        };
        // What another run of the app knows: the list on the disk and nothing else.
        let later = || _ = SAID.lock().unwrap().as_mut().unwrap().remove(&(file.clone(), key(&p).unwrap()));
        make("mine");
        assert_eq!(first_commit(&p), None);
        a.say(&p, true).unwrap();
        assert_eq!(a.answer(&p), Some(true));
        std::fs::write(p.join("a.c"), "mine, and more").unwrap();
        assert_eq!(a.answer(&p), Some(true), "while the app is open, a change does not ask");
        later();
        assert_eq!(a.answer(&p), None, "later it does");
        std::fs::write(p.join("a.c"), "mine").unwrap();
        assert_eq!(a.answer(&p), Some(true), "the same files, also later");
        // What Git writes by itself is no change. A hook is one.
        std::fs::write(p.join(".git/index"), "x").unwrap();
        assert_eq!(a.answer(&p), Some(true));
        std::fs::create_dir_all(p.join(".git/hooks")).unwrap();
        std::fs::write(p.join(".git/hooks/pre-commit"), "#!/bin/sh\n").unwrap();
        assert_eq!(a.answer(&p), None, "a hook that came later");
        std::fs::remove_file(p.join(".git/hooks/pre-commit")).unwrap();
        assert_eq!(a.answer(&p), Some(true));

        // Another one in its place, in the same run of the app and later.
        a.say(&p, true).unwrap();
        std::fs::rename(&p, d.join("away")).unwrap();
        make("theirs");
        assert_eq!(a.answer(&p), None, "another repository without a commit");
        later();
        assert_eq!(a.answer(&p), None);
        // An old list has the empty text.
        std::fs::write(&file, Value::Object(Map::from_iter([(key(&p).unwrap(), serde_json::json!({"trusted": true, "first_commit": ""}))])).to_string()).unwrap();
        assert_eq!(a.answer(&p), None, "a yes from before this was kept");
        a.say(&p, true).unwrap();
        a.say(&p, false).unwrap();
        assert_eq!(a.answer(&p), Some(false), "a no ends the yes of this run too");
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Git passes over a `.git` that is not whole. The first commit of the project above it is not the one of this folder.
    #[test]
    fn a_broken_git_folder_has_no_first_commit() {
        let d = temp("hollow");
        repository(&d, "above");
        assert!(first_commit(&d).is_some());
        std::fs::create_dir_all(d.join("p/.git")).unwrap();
        assert_eq!(first_commit(&d.join("p")), None);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_yes_from_before_the_first_commit_was_kept_asks_again_and_a_no_holds() {
        let d = temp("older");
        let (yes, no) = (d.join("yes"), d.join("no"));
        std::fs::create_dir_all(&yes).unwrap();
        std::fs::create_dir_all(&no).unwrap();
        let file = d.join("trusted-projects.json");
        let a = Answers::at(&file);
        let old = Map::from_iter([(key(&yes).unwrap(), Value::Bool(true)), (key(&no).unwrap(), Value::Bool(false))]);
        std::fs::write(&file, Value::Object(old).to_string()).unwrap();
        assert_eq!((a.answer(&yes), a.answer(&no)), (None, Some(false)));
        // One new yes is enough, and the rest of the list stays.
        a.say(&yes, true).unwrap();
        assert_eq!((a.answer(&yes), a.answer(&no)), (Some(true), Some(false)));
        // A yes that lost what it was bound to is none.
        let cut = Map::from_iter([(key(&yes).unwrap(), serde_json::json!({"trusted": true}))]);
        std::fs::write(&file, Value::Object(cut).to_string()).unwrap();
        assert_eq!(a.answer(&yes), None);
        std::fs::remove_dir_all(d).unwrap();
    }

    /// A yes to a folder without a repository covered everything that was put there later.
    #[test]
    fn without_a_repository_a_yes_is_for_what_stands_there_now() {
        let d = temp("contents");
        let p = d.join("p");
        std::fs::create_dir_all(p.join("sub")).unwrap();
        std::fs::write(p.join("a.c"), "1").unwrap();
        let a = Answers::at(&d.join("trusted-projects.json"));
        a.say(&p, true).unwrap();
        assert_eq!(a.answer(&p), Some(true));
        // What Quarter and the system leave there, and the tables and reports of a run, are no code.
        std::fs::create_dir_all(p.join(".out/synth")).unwrap();
        for f in [".DS_Store", ".out/synth/x", "report.html", "sub/curves.csv"] {
            std::fs::write(p.join(f), "x").unwrap();
        }
        assert_eq!(a.answer(&p), Some(true));
        for f in ["later.flow", "sub/later.ipynb", ".hidden"] {
            std::fs::write(p.join(f), "x").unwrap();
            assert_eq!(a.answer(&p), None, "{f} came later");
            std::fs::remove_file(p.join(f)).unwrap();
            assert_eq!(a.answer(&p), Some(true), "{f} is gone again");
        }
        std::fs::write(p.join("a.c"), "2").unwrap();
        assert_eq!(a.answer(&p), None, "a file that changed");
        a.say(&p, true).unwrap();
        // A .git that is put there makes it another project.
        std::fs::create_dir_all(p.join(".git")).unwrap();
        assert_eq!(a.answer(&p), None);
        a.say(&p, true).unwrap();
        std::fs::write(p.join("a.c"), "3").unwrap();
        assert_eq!(a.answer(&p), Some(true), "in a repository a change does not ask while the app is open");
        // A yes from before contents were kept.
        std::fs::remove_dir_all(p.join(".git")).unwrap();
        std::fs::write(d.join("trusted-projects.json"), Value::Object(Map::from_iter([(key(&p).unwrap(), serde_json::json!({"trusted": true, "first_commit": null}))])).to_string()).unwrap();
        assert_eq!(a.answer(&p), None);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_yes_to_one_file_is_for_this_file_with_these_contents() {
        let d = temp("file");
        let (one, two) = (d.join("one.flow"), d.join("two.flow"));
        std::fs::write(&one, "x\ny\n").unwrap();
        std::fs::write(&two, "x\ny\n").unwrap();
        let list = temp("file-list");
        let a = Answers::at(&list.join("trusted-projects.json"));
        assert_eq!(a.answer_file(&one, b"x\ny\n"), None);
        assert_eq!(a.trust_file(&one, b"x\ny\n"), Ok(true));
        assert_eq!(a.answer_file(&one, b"x\ny\n"), Some(true));
        assert_eq!(a.answer_file(&one, b"\xef\xbb\xbfx\r\ny\r\n"), Some(true), "the same text with other line ends");
        assert_eq!(a.answer_file(&one, b"x\nz\n"), None, "it changed");
        assert_eq!(a.answer_file(&two, b"x\ny\n"), None, "another file with the same text");
        assert_eq!(a.answer(&d), None, "the folder is not trusted by it");
        // In a repository the answer is that of the project.
        std::fs::create_dir_all(d.join(".git")).unwrap();
        assert_eq!(a.answer_file(&one, b"x\ny\n"), None);
        assert_eq!(a.trust_file(&one, b"x\ny\n"), Ok(true));
        assert_eq!((a.answer(&d), a.answer_file(&two, b"other")), (Some(true), Some(true)));
        std::fs::remove_dir_all(d).unwrap();
        std::fs::remove_dir_all(list).unwrap();
    }

    #[test]
    fn a_yes_to_a_folder_where_anything_lands_is_never_kept() {
        let d = temp("landings");
        let home = d.join("home");
        std::fs::create_dir_all(home.join(".config")).unwrap();
        std::fs::write(home.join(".config/user-dirs.dirs"), "# x\nXDG_DESKTOP_DIR=\"$HOME/Schreibtisch\"\nXDG_DOWNLOAD_DIR=\"/data/loads\"\nXDG_MUSIC_DIR=\"$HOME/Musik\"\n").unwrap();
        let var = |k: &str| match k { "HOME" => Some(home.clone().into_os_string()), "OneDrive" => Some(home.join("OneDrive").into_os_string()), "USERPROFILE" => Some("relative".into()), _ => None };
        let all = landings(&var, d.join("tmp"));
        for want in [home.clone(), home.join("Downloads"), home.join("Desktop"), home.join("Schreibtisch"), home.join("OneDrive/Desktop"), d.join("tmp")] {
            assert!(all.contains(&want), "{} in {all:?}", want.display());
        }
        assert!(all.iter().all(|p| p.is_absolute() && !p.ends_with("Musik")), "{all:?}");
        if cfg!(unix) {
            assert!(all.contains(&PathBuf::from("/data/loads")));
        }
        // The real ones of this computer: the temporary folder, and what holds it.
        let temp = std::env::temp_dir();
        let a = Answers::at(&d.join("trusted-projects.json"));
        for f in [temp.clone(), temp.ancestors().last().unwrap().to_path_buf()] {
            assert!(never_kept(&f), "{}", f.display());
            assert!(a.say(&f, true).is_err_and(|e| e.contains("never kept")), "{}", f.display());
            assert_eq!(a.answer(&f), None);
        }
        assert!(!never_kept(&d), "a folder of its own below it");
        let file = temp.join(format!("quarter-loose-{}.flow", std::process::id()));
        std::fs::write(&file, "x").unwrap();
        assert_eq!(a.trust_file(&file, b"x"), Ok(false));
        assert_eq!(a.answer_file(&file, b"x"), None);
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_list_of_answers_that_cannot_be_read_is_not_written_over() {
        let d = temp("broken-answers");
        std::fs::create_dir_all(d.join("p/.git")).unwrap();
        let file = d.join("trusted-projects.json");
        let a = Answers::at(&file);
        for broken in ["{\"/x\": tru", "[\"/x\"]", ""] {
            std::fs::write(&file, broken).unwrap();
            assert_eq!(a.answer(&d.join("p")), None, "{broken}");
            assert!(a.say(&d.join("p"), true).is_err_and(|e| e.contains("not written over")), "{broken}");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), broken);
        }
        // A folder where the file should be.
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir_all(&file).unwrap();
        assert!(a.say(&d.join("p"), true).is_err());
        assert!(file.is_dir());
        std::fs::remove_dir_all(d).unwrap();
    }
}
