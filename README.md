# Wave

Wave (a working name) is a desktop app for optics, written in Rust. It checks measured results of a lens or a display against a written spec, and does first order optics calculations. It also has a command line, `wave`. In the source its crates are called `wavefront`. It needs no account.

## How far it is

There is no scored list of jobs for Wave.

**There, with tests:** checking a measured file against a spec, line by line, with PASS, FAIL with its margin, or Not checked with the reason; first order calculations; a report as a page or for Excel.

**There, but much of it never built or run when written:** the lens design commands (ray tracing, tolerances, optimising) and several measurement tools. Treat them as untried.

**Not proven at all:** nobody has used Wave on a real export from an instrument, and no optical engineer has read its rules. A laser hazard distance from it is not a safety assessment.

## What is not proven

- **This is pre-release software, built with Claude Code.** No engineer outside the project is known to have used it for real work. Do not rely on an answer without your own check.
- This copy was built and its tests were run on 30 December 2026 on Ubuntu under Windows (WSL). It has not been tried by a person on Windows or macOS, and the ten minute try below has not been run on it.
- Some tests need files that are not in this repository. They were removed, and other tests may fail for the same reason.

The app answers PASS, FAIL or Not checked. Something that is missing or cannot be read is meant to show as Not checked, never as a pass. If you see otherwise, that is a bug. What it never checks is in [docs/guide/wave-limits.md](docs/guide/wave-limits.md).

## Install

Downloads are under [Releases](../../releases). If there are none yet, build the app as shown below.

| System | File | Steps |
|---|---|---|
| Windows 10 or 11, 64 bit | `Wave-VERSION-windows-x64.exe` | Run it. It installs for you only and needs no administrator |
| The same, without installing | `Wave-VERSION-windows-x64.zip` | Unpack it and open `Wave\Wave.exe`. Keep the folder together |
| macOS 12 or newer | `Wave-VERSION-macos-arm64.dmg` for Apple Silicon, `-macos-x64.dmg` for Intel | Open it and drag Wave to Applications |
| Linux, 64 bit, glibc 2.35 or newer | `Wave-VERSION-linux-x64.tar.gz` | Unpack it and start `Wave/Wave`. `./add-to-menu.sh` in that folder adds it to your menu. You need a Vulkan driver |

**The builds are not signed.** Windows and macOS cannot tell who made them, and they warn you:

- **Windows** shows "Windows protected your PC" (SmartScreen). Choose **More info**, then **Run anyway**.
- **macOS** says that Apple could not verify the app (Gatekeeper). Close the message with **Done**. Open **System Settings**, **Privacy & Security**, scroll down, and choose **Open Anyway** beside Wave. You do this once for each version.

That allows this one app. Leave SmartScreen and Gatekeeper switched on. Take the file only from the Releases page of this repository, and compare it with `SHA256SUMS` there: `Get-FileHash FILE` on Windows, `shasum -a 256 FILE` on macOS, `sha256sum FILE` on Linux. If you see a different warning, or a virus scanner removes the file, do not go around it: open an issue.

## Build

You need Git and [rustup](https://rustup.rs). The system packages for Linux, Windows and macOS are in [BUILD.md](BUILD.md).

    cargo app

This is short for a release build of the window and the command line. Do not add `--locked`: the lock file was trimmed from a larger workspace, and Cargo drops what is not needed on the first build. The versions that stay do not change.

## Try it in ten minutes

After the build, start `target/release/wavefront-app`.

1. On the first page click **Try an example**. A made-up spec and measured file for a lens open: MTF fails and distortion is not checked.
2. Click **Save report…**.
3. Click **Save these as files…**, change a number, and open them with **Open spec…** and **Open measured file…**.

## More

The guide starts at [docs/guide](docs/guide/README.md). To send a change, read [CONTRIBUTING.md](CONTRIBUTING.md). The licence is Apache 2.0, in [LICENSE](LICENSE), with [NOTICE](NOTICE).
