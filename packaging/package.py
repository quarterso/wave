#!/usr/bin/env python3
"""Builds the downloads of this app. The release workflow calls it, and it works the same on your own computer.

usage: python3 packaging/package.py check          the version, and whether the tag of this run fits it
       python3 packaging/package.py bump X.Y.Z     writes a new version into every place that has it
       python3 packaging/package.py notes FILE     the text of the draft release
       python3 packaging/package.py build          cargo build, for the system you are on
       python3 packaging/package.py stage          puts the programs and their licences into one folder, and tries one
       python3 packaging/package.py wrap           makes the downloads from that folder

build, stage and wrap run in this order. What they make is in target/package, the downloads in target/package/out.
app.json says what this app is made of. Python 3.9 or newer, standard library only.
"""

import json
import os
import platform
import plistlib
import re
import shutil
import struct
import subprocess
import sys
import tarfile
import time
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
APP = json.loads((HERE / "app.json").read_text(encoding="utf-8"))
NAME = APP["name"]
WORK = ROOT / "target" / "package"
STAGE = WORK / "stage"
OUT = WORK / "out"
# The window library draws with shaders that are made for this macOS or newer.
MACOS = "12.0"

SYSTEM = {"win32": "windows", "darwin": "macos"}.get(sys.platform, "linux")
CHIP = "arm64" if platform.machine().lower() in ("arm64", "aarch64") else "x64"
TRIPLE = {"arm64": "aarch64", "x64": "x86_64"}[CHIP] + {"windows": "-pc-windows-msvc", "macos": "-apple-darwin", "linux": "-unknown-linux-gnu"}[SYSTEM]
EXE = ".exe" if SYSTEM == "windows" else ""
LIBRARY = {"windows": "{}.dll", "macos": "lib{}.dylib", "linux": "lib{}.so"}[SYSTEM]


def stop(why):
    sys.exit(f"package: STOP: {why}")


def run(*command, **more):
    print("+", *command, flush=True)
    return subprocess.run([str(c) for c in command], check=True, cwd=more.pop("cwd", ROOT), **more)


# ---------------------------------------------------------------- the version

def workspace_version():
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    return re.search(r'(?ms)^\[workspace\.package\].*?^version = "([^"]+)"', text).group(1)


def version_of(folder):
    text = (ROOT / folder / "Cargo.toml").read_text(encoding="utf-8")
    own = re.search(r'(?m)^version = "([^"]+)"', text)
    if own:
        return own.group(1)
    if re.search(r"(?m)^version\.workspace = true", text):
        return workspace_version()
    stop(f"{folder}/Cargo.toml names no version")


def version():
    """The number that the window shows."""
    return version_of(APP["versions"][0])


def check():
    found = {f: version_of(f) for f in APP["versions"]}
    print(f"{NAME}: " + ", ".join(f"{f} {v}" for f, v in found.items()))
    if not re.fullmatch(r"\d+\.\d+\.\d+", version()):
        stop(f"the version {version()} is not of the form 1.2.3")
    if os.environ.get("GITHUB_REF_TYPE") == "tag":
        tag = os.environ["GITHUB_REF_NAME"]
        wrong = [f for f, v in found.items() if f"v{v}" != tag]
        if wrong:
            stop(f"the tag is {tag}, and {', '.join(wrong)} has another version. Run package.py bump, commit, and tag that commit")
    elif len(set(found.values())) > 1:
        print("NOTE: these versions differ. A tag is refused until they are the same: run package.py bump")
    if os.environ.get("GITHUB_OUTPUT"):
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as f:
            f.write(f"title={NAME} {version()}\n")


def bump(new):
    if not re.fullmatch(r"\d+\.\d+\.\d+", new):
        stop("give a version of the form 1.2.3")
    lock = (ROOT / "Cargo.lock").read_text(encoding="utf-8")
    for folder in APP["versions"]:
        path = ROOT / folder / "Cargo.toml"
        text = path.read_text(encoding="utf-8")
        text, n = re.subn(r'(?m)^version(?:\.workspace = true| = "[^"]*")$', f'version = "{new}"', text, count=1)
        if n != 1:
            stop(f"{path}: no line with the version")
        path.write_bytes(text.encode())
        package = re.search(r'(?m)^name = "([^"]+)"', text).group(1)
        # Only the package of this repository: one from elsewhere has a source.
        lock, n = re.subn(rf'(\[\[package\]\]\nname = "{re.escape(package)}"\nversion = ")[^"]+("\n)(?!source)', rf"\g<1>{new}\g<2>", lock)
        if n != 1:
            stop(f"Cargo.lock: {package} is there {n} times, not once")
    (ROOT / "Cargo.lock").write_bytes(lock.encode())
    print(f"{NAME} is {new} now. Next: write what is new under '## {new}' in {changelog().relative_to(ROOT)}")


def changelog():
    """The change list of the app, beside its core."""
    return next((p for p in (ROOT / f / "CHANGELOG.md" for f in APP["versions"]) if p.is_file()), ROOT / "CHANGELOG.md")


def notes(path):
    v = version()
    found = re.search(rf"(?ms)^## {re.escape(v)}\b[^\n]*\n(.*?)(?=^## |\Z)", changelog().read_text(encoding="utf-8"))
    news = found.group(1).strip() if found else ""
    files = [("Windows 10 or 11, 64 bit", f"`{NAME}-{v}-windows-x64.exe` installs for you only. The `.zip` is the same as a plain folder"),
             (f"macOS {MACOS.split('.')[0]} or newer", f"`{NAME}-{v}-macos-arm64.dmg` for Apple Silicon, `{NAME}-{v}-macos-x64.dmg` for Intel"),
             ("Linux with a desktop, 64 bit", f"`{NAME}-{v}-linux-x64.tar.gz`")]
    text = (f"{news or 'What is new: not written yet.'}\n\n## Downloads\n\n| System | File |\n|---|---|\n"
            + "".join(f"| {a} | {b} |\n" for a, b in files)
            + "\n**These builds are not signed**, so Windows and macOS warn you. The README says under Install what you will see and how to open the app."
            " `SHA256SUMS` has the sum of each file.\n")
    Path(path).write_bytes(text.encode())
    print(text)


# ---------------------------------------------------------------- build

def fetched(lock):
    """The packages from elsewhere that a lock file names."""
    return set(re.findall(r'\[\[package\]\]\nname = "([^"]+)"\nversion = "([^"]+)"\nsource = "([^"]+)"', lock))


def build():
    lock = ROOT / "Cargo.lock"
    before = fetched(lock.read_text(encoding="utf-8"))
    # Cargo may drop lines from the trimmed lock file. It may not add any: a version nobody looked at would be in the download.
    run("cargo", "fetch", "--target", TRIPLE)
    added = fetched(lock.read_text(encoding="utf-8")) - before
    if added:
        stop("Cargo.lock lacks packages that this app needs. Build once on your computer, look at the change of Cargo.lock and commit it:\n"
             + "\n".join(f"  {n} {v}" for n, v, _ in sorted(added)))
    more = {"QUARTER_COMMIT": os.environ.get("GITHUB_SHA", "")[:12]} if os.environ.get("GITHUB_SHA") else {}
    if SYSTEM == "macos":
        more["MACOSX_DEPLOYMENT_TARGET"] = MACOS
    packages = [w for p in APP["packages"] for w in ("-p", p)]
    run("cargo", "build", "--release", "--locked", "--target", TRIPLE, *packages, env={**os.environ, **more})


# ---------------------------------------------------------------- one folder

def papers(to):
    """The licences and the version. Every download has them."""
    to.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(ROOT / "LICENSE", to / "LICENSE.txt")
    shutil.copyfile(ROOT / "NOTICE", to / "NOTICE.txt")
    (to / "version.txt").write_text(version() + "\n", encoding="utf-8")
    third = to / "THIRD-PARTY.txt"
    run(sys.executable, HERE / "licences.py", ",".join(APP["packages"]), TRIPLE, third)
    with open(third, "a", encoding="utf-8") as f:
        for title, path in APP.get("data_licences", {}).items():
            f.write(f"\n\n==== {title}\n\n" + (ROOT / path).read_text(encoding="utf-8"))


def programs(to):
    """The programs of the app, all in one folder: they look for each other there."""
    built = ROOT / "target" / TRIPLE / "release"
    parts = {NAME + EXE: APP["window"] + EXE}
    parts.update({to_name + EXE: name + EXE for to_name, name in APP["beside"].items()})
    if "library" in APP:
        file = LIBRARY.format(APP["library"])
        parts[file] = file
    for name, source in parts.items():
        target = to / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(built / source, target)
        target.chmod(0o755)
    return [to / name for name in parts]


def png(size):
    """A picture of the icon. An .icns file holds PNG files, each behind a word for its size."""
    data, at, word = (HERE / "icon.icns").read_bytes(), 8, {128: b"ic07", 256: b"ic08", 512: b"ic09"}[size]
    while at < len(data):
        kind, length = struct.unpack_from(">4sI", data, at)
        if kind == word:
            return data[at + 8:at + length]
        at += length
    stop(f"icon.icns has no picture of {size}")


ADD_TO_MENU = """#!/bin/sh
# Puts @NAME@ into the menu of your desktop, for you only. Run it again after you move this folder.
# To take it out again: ./add-to-menu.sh --remove
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd -P)
data=${XDG_DATA_HOME:-$HOME/.local/share}
entry=$data/applications/@ID@.desktop
icon=$data/icons/hicolor/256x256/apps/@ID@.png
if [ "${1:-}" = --remove ]; then rm -f -- "$entry" "$icon"; echo "@NAME@ is out of the menu."; exit; fi
case $here in *[\\"\\`\\$\\\\%\\&\\|]*) echo "The path of this folder has a sign that a menu entry cannot hold: $here" >&2; exit 1 ;; esac
mkdir -p "$data/applications" "$data/icons/hicolor/256x256/apps"
cp -- "$here/@ID@.png" "$icon"
sed "s|^Exec=.*|Exec=\\"$here/@NAME@\\" %f|" "$here/@ID@.desktop" > "$entry"
echo "@NAME@ is in the menu."
"""


def stage_linux(to):
    programs(to)
    papers(to)
    word = APP["window_id"]
    (to / f"{word}.png").write_bytes(png(256))
    (to / f"{word}.desktop").write_text(
        f"[Desktop Entry]\nType=Application\nName={NAME}\nComment={NAME} is {APP['about']}\nExec={NAME} %f\nIcon={word}\n"
        f"Terminal=false\nCategories=Development;Engineering;\nStartupWMClass={word}\n", encoding="utf-8")
    menu = to / "add-to-menu.sh"
    menu.write_text(ADD_TO_MENU.replace("@NAME@", NAME).replace("@ID@", word), encoding="utf-8")
    menu.chmod(0o755)


def stage_macos(to):
    contents = to / "Contents"
    files = programs(contents / "MacOS")
    papers(contents / "Resources")
    shutil.copyfile(HERE / "icon.icns", contents / "Resources" / f"{NAME}.icns")
    with open(contents / "Info.plist", "wb") as f:
        plistlib.dump({
            "CFBundleName": NAME, "CFBundleDisplayName": NAME, "CFBundleIdentifier": APP["bundle_id"], "CFBundleExecutable": NAME,
            "CFBundleIconFile": NAME, "CFBundlePackageType": "APPL", "CFBundleInfoDictionaryVersion": "6.0", "CFBundleVersion": version(),
            "CFBundleShortVersionString": version(), "NSHighResolutionCapable": True, "LSMinimumSystemVersion": MACOS,
            "LSApplicationCategoryType": "public.app-category.developer-tools"}, f)
    # "-" is no identity: it only seals the bundle, so that macOS says that it does not know the maker, and not that the
    # app is damaged. To sign with a Developer ID, sign here in the same order with that identity, --timestamp and --options runtime.
    for file in files[1:] + [to]:
        run("codesign", "--force", "--sign", "-", file)
    run("codesign", "--verify", "--deep", "--strict", to)


def stage():
    shutil.rmtree(STAGE, ignore_errors=True)
    if SYSTEM == "macos":
        to = STAGE / f"{NAME}.app"
        stage_macos(to)
        at = to / "Contents" / "MacOS"
    else:
        to = at = STAGE / NAME
        if SYSTEM == "linux":
            stage_linux(to)
        else:
            programs(to)
            papers(to)
    tool, folder = APP["try"]
    said = run(at / (tool + EXE), "--version", stdout=subprocess.PIPE, timeout=60).stdout.decode("utf-8", "replace").strip()
    print(said)
    if version_of(folder) not in said:
        stop(f"{tool} --version does not say {version_of(folder)}")


# ---------------------------------------------------------------- the downloads

def wrap():
    if not STAGE.is_dir():
        stop("nothing is staged: run build and stage first")
    shutil.rmtree(OUT, ignore_errors=True)
    OUT.mkdir(parents=True)
    {"windows": wrap_windows, "macos": wrap_macos, "linux": wrap_linux}[SYSTEM](OUT / f"{NAME}-{version()}-{SYSTEM}-{CHIP}")
    for f in sorted(OUT.iterdir()):
        print(f"{f.stat().st_size:>12,}  {f.name}")


def named(base, ending):
    return base.with_name(base.name + ending)


def wrap_linux(base):
    with tarfile.open(named(base, ".tar.gz"), "w:gz") as t:
        def plain(info):
            info.uid = info.gid = 0
            info.uname = info.gname = "root"
            return info
        t.add(STAGE / NAME, NAME, filter=plain)


def wrap_windows(base):
    folder = STAGE / NAME
    with zipfile.ZipFile(named(base, ".zip"), "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for p in sorted(folder.rglob("*")):
            if p.is_file():
                z.write(p, f"{NAME}/{p.relative_to(folder).as_posix()}")
    usual = Path(os.environ.get("ProgramFiles(x86)", r"C:\Program Files (x86)")) / "NSIS" / "makensis.exe"
    makensis = shutil.which("makensis") or (str(usual) if usual.is_file() else None)
    if not makensis:
        stop("makensis is not there. Install NSIS 3 from https://nsis.sourceforge.io")
    values = {"APP": NAME, "CARD": APP["bundle_id"].split(".")[-1], "ABOUT": APP["about"], "VERSION": version(), "TITLE": version(),
              "FROM": folder, "ICON": ROOT / APP["ico"], "OUT": named(base, ".exe"), **APP["nsis"]}
    run(makensis, "/V2", *(f"/D{k}={v}" if v != "" else f"/D{k}" for k, v in values.items()), HERE / "installer.nsi")


def wrap_macos(base):
    disk = WORK / "disk"
    shutil.rmtree(disk, ignore_errors=True)
    disk.mkdir()
    # ditto keeps the seal and the rights of the files.
    run("ditto", STAGE / f"{NAME}.app", disk / f"{NAME}.app")
    (disk / "Applications").symlink_to("/Applications")
    for again in (True, True, False):
        try:
            run("hdiutil", "create", "-volname", NAME, "-srcfolder", disk, "-fs", "HFS+", "-format", "UDZO", "-ov", named(base, ".dmg"))
            return
        except subprocess.CalledProcessError:
            # Now and then the system still holds the disk of the try before.
            if not again:
                raise
            time.sleep(10)


def main():
    args = sys.argv[1:]
    plain = {"check": check, "build": build, "stage": stage, "wrap": wrap}
    if len(args) == 1 and args[0] in plain:
        plain[args[0]]()
    elif len(args) == 2 and args[0] in ("bump", "notes"):
        {"bump": bump, "notes": notes}[args[0]](args[1])
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
