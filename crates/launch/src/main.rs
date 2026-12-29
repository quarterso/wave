//! See the library: this passes the command line on to the app's own program.

use std::io::{Read, Write};
use std::process::{Command, Stdio, exit};

fn copy(mut from: impl Read + Send + 'static, mut to: impl Write + Send + 'static) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut buf = [0u8; 16 * 1024];
        while let Ok(n) = from.read(&mut buf) {
            if n == 0 || to.write_all(&buf[..n]).is_err() || to.flush().is_err() {
                break;
            }
        }
    })
}

fn main() {
    let me = std::env::current_exe().unwrap_or_default();
    let stem = me.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let Some((app, word)) = quarter_launch::target(&stem) else {
        eprintln!("{stem}: this program passes a command line on to its app, and it does not know an app by this name");
        exit(2)
    };
    let Some(program) = quarter_launch::find(&me, app) else {
        eprintln!("{stem}: {} is not beside this program or one folder above it. Keep the app's folder whole", quarter_launch::program(app));
        exit(2)
    };
    let mut child = match Command::new(&program).arg(word).args(std::env::args_os().skip(1)).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{stem}: {} did not start: {e}", program.display());
            exit(2)
        }
    };
    // What is typed or piped in goes on to the app. This thread is left behind when the app ends: it may wait for a key.
    if let Some(to) = child.stdin.take() {
        copy(std::io::stdin(), to);
    }
    let out = child.stdout.take().map(|o| copy(o, std::io::stdout()));
    let err = child.stderr.take().map(|e| copy(e, std::io::stderr()));
    let status = child.wait();
    for t in [out, err].into_iter().flatten() {
        let _ = t.join();
    }
    exit(status.ok().and_then(|s| s.code()).unwrap_or(1))
}
