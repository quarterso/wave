//! Nobody but `quarter_engine::git` starts Git, and reading a project through it starts no program that the project names.

use std::path::{Path, PathBuf};

/// Each source file of the suite, with what stands before its tests.
fn sources() -> Vec<(PathBuf, String)> {
    fn walk(d: &Path, out: &mut Vec<(PathBuf, String)>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                let text = std::fs::read_to_string(&p).unwrap();
                out.push((p, text.split("\n#[cfg(test)]").next().unwrap_or_default().to_string()));
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut out = vec![];
    for group in ["apps", "crates"] {
        for e in std::fs::read_dir(root.join(group)).unwrap().flatten() {
            walk(&e.path().join("src"), &mut out);
        }
    }
    out
}

#[test]
fn no_app_goes_past_the_door() {
    let all = sources();
    assert!(all.len() > 100, "only {} files were found, so this looked in the wrong place", all.len());
    let starts = ["new(\"git\")", "new(\"git.exe\")", "new(\"/usr/bin/git\")", "program: \"git\""];
    let past: Vec<String> = all.iter().filter(|(p, _)| !p.ends_with("engine/src/git.rs")).flat_map(|(p, t)| t.lines().enumerate().filter(|(_, l)| starts.iter().any(|s| l.contains(s))).map(move |(i, l)| format!("{}:{}: {}", p.display(), i + 1, l.trim()))).collect();
    assert!(past.is_empty(), "Git is started past quarter_engine::git:\n{}", past.join("\n"));
}

/// A project made with nothing but the door, so that this runs on every system with Git.
fn made(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("quarter-door-any-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("sub/deeper")).unwrap();
    for a in [&["init", "-q"][..], &["config", "user.name", "T"]] {
        assert!(quarter_engine::git::works(&d).run(a).is_ok_and(|s| s.code == 0), "{a:?}");
    }
    d
}

/// Git gives the project's own settings file as `.git/config` from the top of the project, also to a call that starts
/// in a folder below. What was found out about the settings must then still be thrown away when that file changes.
#[test]
fn a_setting_put_in_after_a_read_from_a_folder_below_is_seen() {
    let d = made("below");
    let below = d.join("sub/deeper");
    let g = quarter_engine::git::reads(&below);
    assert!(g.run(&["status"]).is_ok_and(|s| s.code == 0));
    assert!(quarter_engine::git::works(&d).run(&["config", "wizard.command", "x"]).is_ok_and(|s| s.code == 0));
    let e = g.run(&["status"]).unwrap_err();
    assert!(e.contains("\"wizard.command\""), "{e}");
    // A project of its own, made between this folder and the top, has settings of its own.
    assert!(quarter_engine::git::works(&d).run(&["config", "--unset", "wizard.command"]).is_ok_and(|s| s.code == 0));
    assert!(g.run(&["status"]).is_ok_and(|s| s.code == 0));
    assert!(quarter_engine::git::works(&d.join("sub")).run(&["init", "-q"]).is_ok_and(|s| s.code == 0));
    assert!(quarter_engine::git::works(&d.join("sub")).run(&["config", "wizard.command", "x"]).is_ok_and(|s| s.code == 0));
    assert!(g.run(&["status"]).is_err_and(|e| e.contains("\"wizard.command\"")));
    std::fs::remove_dir_all(d).unwrap();
}

/// A file system with a coarse clock (FAT on a USB stick keeps two seconds) gives a file the same time after a change.
/// A change of the same length is then seen by what the file holds.
#[test]
fn a_change_of_the_same_length_at_the_same_time_is_seen() {
    let d = made("same-time");
    let g = quarter_engine::git::reads(&d);
    assert!(g.run(&["status"]).is_ok_and(|s| s.code == 0));
    let file = d.join(".git/config");
    let (was, when) = (std::fs::read_to_string(&file).unwrap(), std::fs::metadata(&file).unwrap().modified().unwrap());
    assert!(was.contains("[user]"));
    std::fs::write(&file, was.replace("[user]", "[wiza]")).unwrap();
    std::fs::File::options().write(true).open(&file).unwrap().set_modified(when).unwrap();
    let e = g.run(&["status"]).unwrap_err();
    assert!(e.contains("\"wiza.name\""), "{e}");
    std::fs::remove_dir_all(d).unwrap();
}

/// A project deeper than Windows starts a program in: Git is started in a folder above and sent on with -C. Git for Windows
/// cannot go there either. Then a person is told why, by both ways, and nothing is written.
#[test]
fn a_project_in_a_very_long_folder_is_read_and_worked_in() {
    use quarter_engine::git::{reads, works};
    let base = std::env::temp_dir().join(format!("quarter-door-long-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let d = base.join("a".repeat(90)).join("b".repeat(90)).join("c".repeat(90));
    std::fs::create_dir_all(d.join("sub")).unwrap();
    let w = works(&d);
    #[cfg(windows)]
    if let Err(e) = w.run(&["init", "-q"]) {
        assert_eq!(e, quarter_engine::git::TOO_DEEP);
        assert_eq!(reads(&d).run(&["status"]).err().as_deref(), Some(quarter_engine::git::TOO_DEEP));
        assert!(!d.join(".git").exists());
        std::fs::remove_dir_all(base).unwrap();
        return;
    }
    for a in [&["init", "-q"][..], &["config", "user.name", "T"], &["config", "user.email", "t@example.com"], &["config", "commit.gpgsign", "false"]] {
        assert!(w.run(a).is_ok_and(|s| s.code == 0), "{a:?}");
    }
    std::fs::write(d.join("a.c"), "1\n").unwrap();
    assert!(w.run(&["add", "-A"]).is_ok_and(|s| s.code == 0) && w.run(&["commit", "-q", "-m", "one"]).is_ok_and(|s| s.code == 0));
    let g = reads(&d);
    assert_eq!(g.text(&["log", "-1", "--format=%s"]).unwrap().trim(), "one");
    assert_eq!(g.text(&["status", "--porcelain"]).unwrap(), "");
    let top = reads(&d.join("sub")).text(&["rev-parse", "--show-toplevel"]).unwrap();
    assert!(Path::new(top.trim()).ends_with("c".repeat(90)), "{top}");
    std::fs::remove_dir_all(base).unwrap();
}

#[cfg(unix)]
mod planted {
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use quarter_engine::git::{reads, works};

    struct Project(PathBuf);

    impl Drop for Project {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Git as a terminal would start it: without our rules, and without the settings of whoever runs this test.
    fn plain(d: &Path, args: &[&str]) -> bool {
        Command::new("git").args(args).current_dir(d).env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_CONFIG_NOSYSTEM", "1").env("GIT_PAGER", "cat").output().unwrap().status.success()
    }

    impl Project {
        /// A project with two commits and one change, and a program in it that writes down when somebody starts it.
        fn new(name: &str) -> Project {
            let d = std::env::temp_dir().join(format!("quarter-door-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            let p = Project(d);
            for a in [&["init", "-q", "-b", "main"][..], &["config", "user.name", "T"], &["config", "user.email", "t@example.com"], &["config", "commit.gpgsign", "false"]] {
                assert!(plain(&p.0, a));
            }
            p.write("a.c", "1\n");
            assert!(plain(&p.0, &["add", "-A"]) && plain(&p.0, &["commit", "-q", "-m", "one"]));
            p.write("a.c", "1\n2\n");
            assert!(plain(&p.0, &["commit", "-q", "-a", "-m", "two"]));
            p.write(".git/tool.sh", &format!("#!/bin/sh\ntouch '{}'\ncat 2>/dev/null\nexit 0\n", p.ran().display()));
            std::fs::set_permissions(p.tool(), std::fs::Permissions::from_mode(0o755)).unwrap();
            p.write("a.c", "1\n9\n");
            p
        }
        /// Gives the last commit a signature, so that there is something to check.
        fn sign(&self) {
            let was = String::from_utf8(reads(&self.0).bytes(&["cat-file", "commit", "HEAD"]).unwrap()).unwrap();
            let (head, words) = was.split_once("\n\n").unwrap();
            let signed = format!("{head}\ngpgsig -----BEGIN PGP SIGNATURE-----\n \n AAAA\n -----END PGP SIGNATURE-----\n\n{words}");
            let id = works(&self.0).give(&["hash-object", "-t", "commit", "-w", "--stdin"], signed.into_bytes()).unwrap().out;
            assert!(plain(&self.0, &["update-ref", "HEAD", String::from_utf8(id).unwrap().trim()]));
        }
        fn write(&self, name: &str, text: &str) {
            std::fs::write(self.0.join(name), text).unwrap();
        }
        fn tool(&self) -> PathBuf {
            self.0.join(".git/tool.sh")
        }
        fn ran(&self) -> PathBuf {
            self.0.join(".git/it-ran")
        }
        fn set(&self, key: &str, value: &str) {
            assert!(plain(&self.0, &["config", key, &value.replace("TOOL", self.tool().to_str().unwrap())]), "{key}");
        }
        /// Every reading call that an app of ours makes.
        fn read_all(&self) -> Vec<String> {
            let g = reads(&self.0);
            let calls: &[&[&str]] = &[
                &["status", "--porcelain=v2", "-z", "--branch", "--untracked-files=all"],
                &["diff", "--numstat", "-z", "--no-renames", "HEAD"],
                &["log", "--branches", "--remotes", "--tags", "HEAD", "--topo-order", "-z", "-n50", "--format=%H%x1f%an%x1f%s"],
                &["log", "-1", "--format=%ct", "HEAD"],
                &["show", "HEAD:a.c"],
                &["show", "HEAD"],
                &["blame", "--porcelain", "--", "a.c"],
                &["cat-file", "blob", "HEAD:a.c"],
                &["ls-files", "-z", "--others", "--ignored", "--exclude-standard", "--directory"],
                &["ls-tree", "-r", "-z", "HEAD", "--", "a.c"],
                &["hash-object", "--", "a.c"],
                &["for-each-ref", "--format=%(refname:short)", "refs/heads"],
                &["rev-parse", "--short", "HEAD"],
                &["config", "user.name"],
            ];
            calls.iter().filter_map(|c| match g.run(c) { Ok(s) if s.code == 0 => None, other => Some(format!("{c:?}: {other:?}")) }).collect()
        }
    }

    /// One setting after the other that can start a program, each planted in the project's own settings. `with` is a
    /// command of a plain Git that does start it, where a reading one does: so it is sure that the trap works.
    #[test]
    fn reading_starts_nothing_that_the_project_names() {
        let traps: &[(&str, &[(&str, &str)], &str, &[&str])] = &[
            ("fsmonitor", &[("core.fsmonitor", "TOOL")], "", &["status"]),
            ("filter", &[("filter.x.clean", "TOOL"), ("filter.x.smudge", "TOOL"), ("filter.x.required", "true")], "*.c filter=x\n", &["status"]),
            ("process", &[("filter.x.process", "TOOL"), ("filter.x.required", "true")], "*.c filter=x\n", &["status"]),
            ("odd=filter", &[("filter.o=d d.clean", "TOOL")], "*.c filter=x\n", &[]),
            ("textconv", &[("diff.x.textconv", "TOOL")], "*.c diff=x\n", &["diff"]),
            ("driver", &[("diff.x.command", "TOOL")], "*.c diff=x\n", &["diff"]),
            ("external", &[("diff.external", "TOOL")], "", &["diff"]),
            ("signature", &[("log.showSignature", "true"), ("gpg.program", "TOOL"), ("gpg.ssh.program", "TOOL")], "", &["log", "-1"]),
            ("hooks-path", &[("core.hooksPath", "hooks-of-theirs")], "", &[]),
            ("pager", &[("core.pager", "TOOL"), ("pager.log", "TOOL"), ("pager.status", "TOOL"), ("pager.diff", "TOOL")], "", &[]),
            ("editor", &[("core.editor", "TOOL"), ("sequence.editor", "TOOL")], "", &[]),
            ("ssh", &[("core.sshCommand", "TOOL"), ("core.gitProxy", "TOOL"), ("core.askPass", "TOOL")], "", &[]),
            ("credential", &[("credential.helper", "!TOOL")], "", &[]),
            ("alias", &[("alias.status", "!TOOL"), ("alias.log", "!TOOL"), ("alias.blame", "!TOOL")], "", &[]),
            ("hook-by-name", &[("hook.x.command", "TOOL"), ("hook.x.event", "post-index-change")], "", &[]),
        ];
        for (name, settings, attributes, with) in traps {
            let p = Project::new(name);
            for (k, v) in *settings {
                p.set(k, v);
            }
            p.write(".gitattributes", attributes);
            if *name == "signature" {
                p.sign();
            }
            if !with.is_empty() {
                plain(&p.0, with);
                assert!(p.ran().exists(), "{name}: the trap does not work, so this shows nothing");
                std::fs::remove_file(p.ran()).unwrap();
                // As long as before: only then does Git look into the file, and ask a filter about it.
                p.write("a.c", "8\n9\n");
            }
            assert_eq!(p.read_all(), Vec::<String>::new(), "{name}: the project is still read");
            assert!(!p.ran().exists(), "{name}: reading started the project's program");
        }
    }

    /// The hooks that lie in the project, the settings that another file brings in, and a submodule with settings of its own.
    #[test]
    fn hooks_includes_and_submodules_start_nothing() {
        let p = Project::new("hooks");
        for h in ["post-index-change", "reference-transaction", "pre-commit", "post-checkout"] {
            std::fs::create_dir_all(p.0.join(".git/hooks")).unwrap();
            std::fs::copy(p.tool(), p.0.join(".git/hooks").join(h)).unwrap();
        }
        assert_eq!(p.read_all(), Vec::<String>::new());
        assert!(!p.ran().exists(), "a hook ran");

        let p = Project::new("includes");
        p.write("theirs.cfg", &format!("[filter \"y\"]\n\tclean = {}\n", p.tool().display()));
        p.write(".gitattributes", "*.c filter=y\n");
        p.set("include.path", "../theirs.cfg");
        assert!(plain(&p.0, &["status"]) && p.ran().exists(), "the trap does not work");
        std::fs::remove_file(p.ran()).unwrap();
        p.write("a.c", "8\n9\n");
        assert_eq!(p.read_all(), Vec::<String>::new());
        assert!(!p.ran().exists(), "a filter from an included file ran");

        let (p, inner) = (Project::new("outer"), Project::new("inner"));
        assert!(plain(&p.0, &["-c", "protocol.file.allow=always", "submodule", "add", "-q", inner.0.to_str().unwrap(), "part"]) && plain(&p.0, &["commit", "-q", "-a", "-m", "part"]));
        let part = p.0.join("part");
        assert!(plain(&part, &["config", "filter.z.clean", p.tool().to_str().unwrap()]) && plain(&part, &["config", "core.fsmonitor", p.tool().to_str().unwrap()]));
        std::fs::write(part.join(".gitattributes"), "*.c filter=z\n").unwrap();
        std::fs::write(part.join("a.c"), "other\n").unwrap();
        assert!(plain(&p.0, &["status"]) && p.ran().exists(), "the trap does not work");
        std::fs::remove_file(p.ran()).unwrap();
        std::fs::write(part.join("a.c"), "another\n").unwrap();
        assert_eq!(p.read_all(), Vec::<String>::new());
        assert!(!p.ran().exists(), "a program of the submodule ran");

        // The project asks for the changes inside a submodule to be shown. That starts a `git diff` in the submodule,
        // which runs the program that the submodule's own settings name.
        let (p, inner) = (Project::new("moved"), Project::new("moved-inner"));
        assert!(plain(&p.0, &["-c", "protocol.file.allow=always", "submodule", "add", "-q", inner.0.to_str().unwrap(), "part"]) && plain(&p.0, &["commit", "-q", "-a", "-m", "part"]));
        let part = p.0.join("part");
        assert!(plain(&part, &["config", "diff.external", p.tool().to_str().unwrap()]) && plain(&part, &["config", "user.name", "T"]) && plain(&part, &["config", "user.email", "t@example.com"]));
        std::fs::write(part.join("a.c"), "moved\n").unwrap();
        assert!(plain(&part, &["commit", "-q", "-a", "-m", "moved"]));
        p.set("diff.submodule", "diff");
        assert!(plain(&p.0, &["diff", "--no-ext-diff"]) && p.ran().exists(), "the trap does not work");
        std::fs::remove_file(p.ran()).unwrap();
        let g = reads(&p.0);
        assert!(g.run(&["diff"]).is_ok_and(|s| s.code == 0 && !s.out.is_empty()));
        assert!(plain(&p.0, &["commit", "-q", "-a", "-m", "moved"]));
        assert!(g.run(&["show", "HEAD"]).is_ok_and(|s| s.code == 0));
        assert!(g.run(&["log", "-p", "-1"]).is_ok_and(|s| s.code == 0));
        assert!(!p.ran().exists(), "a program of the submodule ran");
    }

    /// git-lfs is the person's own program, and a reading call may start it to clean a file. The project's
    /// `lfs.extension.<name>.clean` names a program that git-lfs then runs on that file (git-lfs-config(5)).
    #[test]
    fn git_lfs_runs_no_program_that_the_project_names() {
        if std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).all(|d| !d.join("git-lfs").is_file()) {
            println!("git-lfs is not on this computer, so this test shows nothing here");
            return;
        }
        let p = Project::new("lfs");
        assert!(plain(&p.0, &["lfs", "install", "--local"]));
        p.write(".gitattributes", "*.bin filter=lfs diff=lfs merge=lfs -text\n");
        p.write("a.bin", "abc");
        assert!(plain(&p.0, &["add", "-A"]) && plain(&p.0, &["commit", "-q", "-m", "lfs"]));
        for (k, v) in [("lfs.extension.x.clean", "TOOL %f"), ("lfs.extension.x.smudge", "TOOL %f"), ("lfs.extension.x.priority", "0")] {
            p.set(k, v);
        }
        // As long as before: only then does Git look into the file.
        p.write("a.bin", "xyz");
        assert!(plain(&p.0, &["status"]) && p.ran().exists(), "the trap does not work");
        std::fs::remove_file(p.ran()).unwrap();
        p.write("a.bin", "qrs");
        let e = reads(&p.0).run(&["status"]);
        assert!(!p.ran().exists(), "git-lfs ran the project's program");
        assert!(e.is_err_and(|e| e.contains("\"lfs.extension.x.clean\"")));
        // What `git lfs install --local` writes, and settings of git-lfs that name no program, are read.
        assert!(plain(&p.0, &["config", "--remove-section", "lfs.extension.x"]));
        p.set("lfs.url", "https://example.com/lfs");
        assert_eq!(p.read_all(), Vec::<String>::new());
        assert!(reads(&p.0).run(&["status"]).is_ok_and(|s| s.code == 0));
    }

    #[test]
    fn a_setting_that_nobody_knows_is_said_and_git_is_not_asked() {
        let p = Project::new("unknown");
        assert_eq!(p.read_all(), Vec::<String>::new());
        p.set("wizard.command", "TOOL");
        let e = reads(&p.0).run(&["status"]).unwrap_err();
        assert!(e.contains("\"wizard.command\"") && !p.ran().exists(), "{e}");
        // What was found out is thrown away when the file changes, the other way round too.
        assert!(plain(&p.0, &["config", "--unset", "wizard.command"]));
        assert_eq!(p.read_all(), Vec::<String>::new());
    }

    /// TortoiseGit, Scalar, Git for Windows and git svn write into the project's own settings. Such a project is read,
    /// also when the value is a program, and the settings next to them that do name a program are still refused.
    #[test]
    fn a_project_that_common_tools_wrote_into_is_read() {
        let p = Project::new("tools");
        for (k, v) in [
            ("tgit.icon", "TOOL"),
            ("tgit.projectlanguage", "1033"),
            ("bugtraq.url", "TOOL"),
            ("bugtraq.logregex", "TOOL"),
            ("webviewer.revision", "TOOL"),
            ("hook.startcommit.cmdline", "TOOL"),
            ("commitGraph.generationVersion", "1"),
            ("commitGraph.changedPaths", "true"),
            ("feature.manyFiles", "true"),
            ("feature.experimental", "false"),
            ("reset.quiet", "true"),
            ("core.useBuiltinFSMonitor", "true"),
            ("core.hideDotFiles", "dotGitOnly"),
            ("core.configLockTimeout", "150"),
            ("core.packedGitLimit", "128m"),
            ("svn-remote.svn.url", "TOOL"),
            ("svn-remote.svn.fetch", "trunk:refs/remotes/origin/trunk"),
        ] {
            p.set(k, v);
            assert_eq!(p.read_all(), Vec::<String>::new(), "{k}");
            assert!(!p.ran().exists(), "{k}: reading started a program");
        }
        for k in ["bugtraq.provideruuid", "core.virtualFilesystem", "core.alternateRefsCommand", "svn.authorsProg"] {
            p.set(k, "TOOL");
            let e = reads(&p.0).run(&["status"]).unwrap_err();
            assert!(e.to_lowercase().contains(&format!("\"{}\"", k.to_lowercase())) && !p.ran().exists(), "{e}");
            assert!(plain(&p.0, &["config", "--unset", k]));
        }
        assert_eq!(p.read_all(), Vec::<String>::new());
    }

    #[test]
    fn only_what_reads_passes_as_reading() {
        let p = Project::new("ways");
        let g = reads(&p.0);
        for c in [&["commit", "-m", "x"][..], &["checkout", "main"], &["config", "user.name", "Other"], &["remote", "add", "x", "y"], &["diff", "--ext-diff"], &["log", "--format=%G?"], &["log", "--show-signature"], &["for-each-ref", "--format=%(signature)"], &["diff", "--output=x"], &["cat-file", "--filters", "HEAD:a.c"], &["hash-object", "-w", "a.c"], &[]] {
            assert!(g.run(c).unwrap_err().contains("does not only read"), "{c:?}");
        }
        // A file may be called like an option. Behind the two dashes it is one.
        p.write("--output=x", "1\n");
        assert!(works(&p.0).bytes(&["add", "--", "--output=x"]).is_ok() && works(&p.0).bytes(&["commit", "-q", "-m", "three"]).is_ok());
        assert!(g.run(&["blame", "--porcelain", "--", "--output=x"]).is_ok_and(|s| s.code == 0));
        // What a person does runs the project's own hook.
        std::fs::create_dir_all(p.0.join(".git/hooks")).unwrap();
        std::fs::copy(p.tool(), p.0.join(".git/hooks/pre-commit")).unwrap();
        assert!(works(&p.0).bytes(&["commit", "-q", "-a", "-m", "four"]).is_ok() && p.ran().exists());
    }
}
