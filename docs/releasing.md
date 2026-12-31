# Make a release

A release starts with a tag. GitHub then builds the downloads for Windows, macOS and Linux and puts them on a **draft** release. Nobody sees the draft until a maintainer publishes it.

## Which version gets a tag

A version has three numbers, such as 0.2.0.

- **A big version is a tag.** A big version is one that people should download: the first or the second number goes up.
- The third number goes up for fixes and for builds to try. It gets no tag, unless a fix has to reach people now.
- A number is used once. When something is wrong with a published version, make the next one.

## Steps

1. Write the new number everywhere it belongs:

       python3 packaging/package.py bump 0.2.0

2. Write what is new under a heading `## 0.2.0` in the `CHANGELOG.md` that the command names. That text goes onto the draft.
3. Commit, and get the commit onto the main branch.
4. Tag that commit and push the tag:

       git tag v0.2.0
       git push origin v0.2.0

5. Wait for the run **release** under Actions. It takes long: the apps are large. It stops at once when the tag and the version differ.
6. Open the draft under Releases. Download each file, open the app from it on a real computer, and read the text. The run only starts the command line, never the window.
7. Publish the draft.

To try the build without a release, start **release** by hand under Actions, on a branch. The files are then with the run for seven days.

## When it fails

- Only one system failed: press **Re-run failed jobs**. An existing draft gets the new files.
- The code has to change: delete the draft and the tag, fix it, and tag again. Do that only while the version is not published.

## What is made

| File | What it is |
|---|---|
| `NAME-VERSION-windows-x64.exe` | Installer, for one person, no administrator |
| `NAME-VERSION-windows-x64.zip` | The same programs as a plain folder |
| `NAME-VERSION-macos-arm64.dmg`, `NAME-VERSION-macos-x64.dmg` | The app for Apple Silicon and for Intel |
| `NAME-VERSION-linux-x64.tar.gz` | A folder with the programs, a `.desktop` file and the icon |
| `SHA256SUMS` | The sum of each file |

`packaging/app.json` says what the app is made of, and `packaging/package.py` does the work. It runs on your own computer too: `build`, `stage`, `wrap`.

## Signing

Nothing is signed or notarised yet. The places for it are marked `SIGNING` in `.github/workflows/release.yml`, and in `stage_macos` in `packaging/package.py`. When it is added, keep the certificates in a GitHub environment that asks for an approval, and change the Install part of the README.
