# Wave: getting started

> Downloads, when there are any, are under Releases. How to install one is under Install in the [README](../../README.md). To build the app yourself, see [BUILD.md](../../BUILD.md).

Wave (a working name) checks what was measured on optics against the written spec.

## Install: a plain folder
Nothing is installed and no administrator is needed. To remove Wave, delete the folder. If you added it to the Start menu of Windows, delete that entry too: right-click it, **Open file location**. Your settings stay, [see where](settings.md#files). You need no account.

| System | Steps | The warning, because nothing is signed yet |
|---|---|---|
| Windows 10 or 11, 64 bit | Right-click the zip, **Properties**, tick **Unblock** if it is there. Unpack. Open `Wave\Wave.exe` | "Windows protected your PC": **More info**, **Run anyway** |
| macOS 12 or newer | Open the `.dmg`, drag the app to Applications. Open `Wave.app` | macOS says it cannot check the app: **System Settings**, **Privacy & Security**, **Open Anyway** |
| Linux with a desktop | Unpack. In a terminal: `chmod +x Wave`, then `./Wave` | None |

Run only what you got from us. Check it first with `SHA256SUMS` from the same page ([how](start.md#check-the-download)).

## Your first task
1. On the first page click **Try an example**. A made-up spec and measured file for a lens open: MTF fails and distortion is not checked.
2. Click **Save report…**.
3. To start from files of your own, click **Save these as files…**, edit them, and open them with **Open spec…** and **Open measured file…**.

## Trace and draw a lens
1. On the first page click **Trace an example lens**. A made-up singlet is drawn to scale with its rays, and the spot at 5 deg is over its limit.
2. To use your own, click **Type your own lens…** and pick a folder. Two tables are written there and run. Change `example-lens.csv` (radius, thickness, glass, semi diameter) in a spreadsheet or text editor, save it and press **Run**.
3. **Save result…** and **Save the chart…** keep the numbers and the drawing.

## Next
[Wave: how to](wave.md) · [what it never checks](wave-limits.md) · [every command](commands-wave.md)

An answer looks wrong? [Tell us](report.md). Every check says PASS, FAIL or Not checked, and Not checked is never a pass.
