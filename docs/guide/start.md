# Install and first minutes

> Downloads, when there are any, are under Releases. How to install one is under Install in the [README](../../README.md). To build the app yourself, see [BUILD.md](../../BUILD.md).

Pick your app. Each page has the install on Windows, macOS and Linux, and a first task of a few minutes.

[Wave](start-wave.md)

These are early builds with little testing by hand. Keep your own copy of anything that matters, and [tell us](report.md) what goes wrong.

## The folder
An app comes as a plain folder. There is nothing to run first: unpack it where you like and start the program in it.

| | The app | The command line |
|---|---|---|
| Windows | `Voltage.exe` | `cli\voltage.exe` |
| Mac | `Voltage.app` | `Voltage.app/Contents/MacOS/cli/voltage` |
| Linux | `Voltage` | `cli/voltage` |

Kernel's program is `Kernel.exe`, `Kernel.app` or `Kernel`, and its command line `kernel-cli` lies beside it, on a Mac in `Kernel.app/Contents/MacOS`. Nothing is added to your PATH.

## The warnings
No build is signed yet, so Windows and macOS warn you. Run a build only when you know it came from us.

- **Windows:** "Windows protected your PC". Choose **More info**, then **Run anyway**.
- **macOS:** it says it cannot check the app. Close the message, open **System Settings**, **Privacy & Security**, and choose **Open Anyway**. On an older macOS, right-click the app and choose **Open**.
- **Linux:** no warning. If the file does not start, give it the right to run: `chmod +x NAME`.

If Windows or macOS shows a different warning, or a virus scanner removes a file, do not get round it: [tell us](report.md).

## Check the download
`SHA256SUMS` lies beside the download. The long number of your file has to be the one in it.

| System | Command |
|---|---|
| Windows (PowerShell) | `Get-FileHash FILE` |
| Mac | `shasum -a 256 FILE` |
| Linux | `sha256sum FILE` |

## If you got a Windows installer
A file such as `Wave-VERSION-windows-x64.exe` installs for you only, with no administrator. To remove it: Windows Settings, Apps, then the app, Uninstall. It asks whether your settings should go too. With them goes work that you have not saved to a file yet. Your projects are never touched.
