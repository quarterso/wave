//! The person's own Git settings hold when a project is read, such as core.autocrlf and core.longpaths, which Git for
//! Windows puts into its own settings. A test program of its own, because it sets the person's settings file for the
//! whole program, and other tests would see it.

use quarter_engine::git::{reads, works};

#[test]
fn the_persons_own_settings_hold_when_a_project_is_read() {
    let d = std::env::temp_dir().join(format!("quarter-door-person-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("p")).unwrap();
    let person = d.join("person.gitconfig");
    std::fs::write(&person, "[core]\n\tautocrlf = true\n\tlongpaths = true\n[user]\n\tname = Ann\n").unwrap();
    std::env::set_var("GIT_CONFIG_GLOBAL", &person);
    std::env::set_var("GIT_CONFIG_NOSYSTEM", "1");
    let p = d.join("p");
    assert!(works(&p).run(&["init", "-q"]).is_ok_and(|s| s.code == 0));
    let g = reads(&p);
    for (key, value) in [("core.autocrlf", "true"), ("core.longpaths", "true"), ("user.name", "Ann")] {
        assert_eq!(g.text(&["config", key]).map(|t| t.trim().to_string()), Ok(value.to_string()), "{key}");
    }
    // The project's own value comes after the person's, as in a terminal, and it is one that is known.
    assert!(works(&p).run(&["config", "core.autocrlf", "input"]).is_ok_and(|s| s.code == 0));
    assert!(works(&p).run(&["config", "core.longpaths", "false"]).is_ok_and(|s| s.code == 0));
    assert_eq!(g.text(&["config", "core.autocrlf"]).map(|t| t.trim().to_string()), Ok("input".to_string()));
    assert_eq!(g.text(&["config", "core.longpaths"]).map(|t| t.trim().to_string()), Ok("false".to_string()));
    assert!(g.run(&["status"]).is_ok_and(|s| s.code == 0));
    std::fs::remove_dir_all(d).unwrap();
}
