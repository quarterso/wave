//! The usage of one command, taken out of the help of a whole program.
//!
//! The whole help is a hundred lines and more. After a wrong word it pushed the answer out of a terminal that shows only the end, and
//! nobody saw which word was wrong. So a wrong or a missing argument is answered with one line that says what is wrong and the usage of that
//! command, and `APP COMMAND --help` shows that command alone.

/// Whether the help of a command is asked for. What stands behind `--` belongs to another program.
pub fn asks(args: &[String]) -> bool {
    own(args).iter().any(|a| a == "--help") || matches!(args, [one] if one == "-h")
}

fn own(args: &[String]) -> &[String] {
    args.split(|a| a == "--").next().unwrap_or_default()
}

/// The words of a line that begins with `app`, behind it. An explanation stands further in and may name the program too.
fn command_line<'a>(line: &'a str, app: &str) -> Option<&'a str> {
    let text = line.trim_start();
    if line.len() - text.len() > 7 {
        return None;
    }
    text.strip_prefix("usage: ").unwrap_or(text).strip_prefix(app)?.strip_prefix(' ')
}

/// The lines of `help` about one command: those that begin with its name, each with the explanation below it. True: a line that begins with
/// the name.
fn lines<'a>(help: &'a str, app: &str, command: &str) -> Vec<(bool, &'a str)> {
    let mut on = false;
    let mut out = vec![];
    for line in help.lines() {
        let begins = command_line(line, app);
        if let Some(rest) = begins {
            on = rest.split_whitespace().next() == Some(command);
        } else if line.trim().is_empty() {
            on = false;
        }
        if on {
            let text = line.trim();
            out.push((begins.is_some(), text.strip_prefix("usage: ").unwrap_or(text)));
        }
    }
    out
}

/// What `--help` prints for one command. None for a word that is no command of `help`.
pub fn of(help: &str, app: &str, command: &str) -> Option<String> {
    let all = lines(help, app, command);
    (!all.is_empty()).then(|| all.iter().enumerate().map(|(i, (begins, l))| format!("{}{l}\n", if i == 0 { "usage: " } else if *begins { "       " } else { "         " })).collect())
}

/// The answer to a wrong or a missing argument: what is wrong in one line, and the usage of that command without its explanation. `args` begins
/// with the command.
pub fn wrong(help: &str, app: &str, args: &[String]) -> String {
    let command = args.first().map_or("", String::as_str);
    let all = lines(help, app, command);
    if all.is_empty() {
        return format!("There is no command \"{command}\".\nusage: {app} COMMAND ...\nEvery command: {app} --help\n");
    }
    let mut out = format!("{}\n", reason(help, app, args));
    let mut cut = all.iter().any(|l| !l.0);
    for (i, line) in all.iter().filter(|l| l.0).map(|l| l.1).enumerate() {
        // Three spaces divide the words to type from what they do, or from a second way to type them.
        let short = line.split_once("   ").filter(|(_, more)| !more.trim_start().starts_with(app)).map_or(line, |x| x.0);
        cut |= short.len() < line.len();
        out += &format!("{}{short}\n", if i == 0 { "usage: " } else { "       " });
    }
    if cut {
        out += &format!("What it does: {app} {command} --help\n");
    }
    out
}

/// The one line that says what is wrong with the arguments, as far as the usage tells it. Nothing is said that is not known.
pub fn reason(help: &str, app: &str, args: &[String]) -> String {
    let (command, args) = args.split_first().map_or(("", args), |(c, a)| (c.as_str(), own(a)));
    let all = lines(help, app, command);
    let ways: Vec<&str> = all.iter().filter(|l| l.0).map(|l| l.1).collect();
    let name = format!("{app} {command}");
    // An option may stand in the explanation alone.
    if let Some(o) = args.iter().find(|a| a.len() > 2 && a.starts_with("--") && all.iter().all(|l| place(l.1, a).is_none())) {
        return format!("{name}: the option {o} is not in its usage.");
    }
    let valued = |o: &str| ways.iter().any(|w| place(w, o).is_some_and(|i| w[i + o.len()..].strip_prefix(' ').is_some_and(|r| !r.starts_with(['[', '|', '-', ' ', ')', '(']))));
    if let Some(o) = args.last().filter(|a| a.starts_with("--") && valued(a)) {
        return format!("{name}: {o} needs a value.");
    }
    let needed = ways.first().map(|w| needed(&w[name.len().min(w.len())..])).unwrap_or_default();
    if args.is_empty() && !needed.is_empty() {
        return format!("{name} needs {}.", needed.join(" "));
    }
    if let [_] = ways[..] {
        let (mut given, mut it) = (0, args.iter());
        while let Some(a) = it.next() {
            if !a.starts_with("--") {
                given += 1;
            } else if valued(a) {
                it.next();
            }
        }
        if given < needed.len() {
            return format!("{name} needs {}. {}", needed.join(" "), if given == 0 { "None of them is given.".into() } else { format!("Only {given} of these {} {} given.", needed.len(), if given == 1 { "is" } else { "are" }) });
        }
    }
    if args.is_empty() { format!("{name} needs more than its name.") } else { format!("{name}: a file or an option is missing, or one is too many.") }
}

/// Where an option stands in a usage, as a whole word.
fn place(usage: &str, option: &str) -> Option<usize> {
    let part = |c: char| c.is_ascii_alphanumeric() || c == '-';
    usage.match_indices(option).map(|m| m.0).find(|i| !usage[..*i].ends_with(part) && !usage[i + option.len()..].starts_with(part))
}

/// What has to be given first: the words up to the first option or the first choice.
fn needed(usage: &str) -> Vec<&str> {
    let mut rest = usage.split_once("   ").map_or(usage, |x| x.0).trim_start();
    let mut out = vec![];
    while !rest.is_empty() && !rest.starts_with(['[', '(', '-', '|']) {
        // "select ..." is one word.
        let to = if let Some(q) = rest.strip_prefix('"') { q.find('"').map_or(rest.len(), |i| i + 2) } else { rest.find(' ').unwrap_or(rest.len()) };
        // "HISTORY.csv|--table BLOCKS.csv" can be given in two ways.
        if rest[..to].contains("|-") {
            break;
        }
        if rest[..to].chars().any(char::is_alphanumeric) {
            out.push(&rest[..to]);
        }
        rest = rest[to..].trim_start();
    }
    // "A | --list" is a choice, so neither is needed.
    if rest.starts_with('|') {
        out.clear();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELP: &str = "usage: app fit FILE.csv --x COLUMN [--json]\n         fits a line; app fit takes a table\n       app fit --list\n       app join A.csv B.csv [--key K] [--json]   puts two tables together\n\n       app life CURVE HISTORY|--table BLOCKS --mean M\n       app ask \"select ...\" FILE [FILE ...]\n";

    fn say(words: &[&str]) -> String {
        wrong(HELP, "app", &words.iter().map(|w| w.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn the_help_of_one_command_is_its_own_lines() {
        assert_eq!(of(HELP, "app", "fit").unwrap(), "usage: app fit FILE.csv --x COLUMN [--json]\n         fits a line; app fit takes a table\n       app fit --list\n");
        assert_eq!(of(HELP, "app", "join").unwrap(), "usage: app join A.csv B.csv [--key K] [--json]   puts two tables together\n");
        assert_eq!(of(HELP, "app", "joi"), None);
        assert_eq!(of("usage:\n  app one A\n  app two B\n", "app", "two").unwrap(), "usage: app two B\n");
    }

    #[test]
    fn a_wrong_word_is_named_and_only_its_command_is_shown() {
        let usage = "usage: app join A.csv B.csv [--key K] [--json]\nWhat it does: app join --help\n";
        for (words, says) in [
            (&["join"][..], "app join needs A.csv B.csv."),
            (&["join", "a.csv", "--json"], "app join needs A.csv B.csv. Only 1 of these 2 is given."),
            (&["join", "--key", "a.csv"], "app join needs A.csv B.csv. None of them is given."),
            (&["join", "a.csv", "b.csv", "--keys", "k"], "app join: the option --keys is not in its usage."),
            (&["join", "a.csv", "b.csv", "--key"], "app join: --key needs a value."),
            (&["join", "a.csv", "b.csv", "--key", "k", "--json", "c.csv"], "app join: a file or an option is missing, or one is too many."),
        ] {
            assert_eq!(say(words), format!("{says}\n{usage}"), "{words:?}");
        }
        assert!(say(&["ask"]).starts_with("app ask needs \"select ...\" FILE.\n"), "{}", say(&["ask"]));
        assert!(say(&["life"]).starts_with("app life needs CURVE.\n") && say(&["life", "a", "b"]).starts_with("app life: a file or an option is missing"), "{}", say(&["life"]));
        assert!(say(&["fit", "a.csv"]).starts_with("app fit: a file or an option is missing, or one is too many.\nusage: app fit FILE.csv --x COLUMN [--json]\n       app fit --list\n"), "{}", say(&["fit", "a.csv"]));
        assert_eq!(say(&["glue", "a"]), "There is no command \"glue\".\nusage: app COMMAND ...\nEvery command: app --help\n");
    }

    #[test]
    fn help_is_asked_for_before_the_words_of_another_program() {
        let asks = |words: &[&str]| asks(&words.iter().map(|w| w.to_string()).collect::<Vec<_>>());
        assert!(asks(&["--help"]) && asks(&["-h"]) && asks(&["a.csv", "--help"]) && asks(&["--help", "--", "make"]));
        assert!(!asks(&["--", "make", "--help"]) && !asks(&["a.csv", "-h"]) && !asks(&[]));
    }
}
