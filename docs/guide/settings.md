# Settings and keys

Open them with the gear in the title bar, or **Ctrl+,**. The moon beside it switches light and dark, in every Quarter app at once.

Type in the search box to find a setting or a key. A setting marked **All Quarter apps** holds for all of them. **Reset** goes back to how it started.

## Your own keys
In Kernel, under **Keys**, pick the set your hands know: Quarter, VS Code or JetBrains. To change one key, in any app, press it, then press the new keys. Backspace leaves it without. If two commands have the same keys, it says so.

## Files
Both are plain JSON that you can edit:

| | Windows | Mac | Linux |
|---|---|---|---|
| Shared | `%APPDATA%\Quarter\settings.json` | `~/Library/Application Support/Quarter/settings.json` | `~/.config/Quarter/settings.json` |
| One app | `...\Quarter\Kernel\settings.json` | `.../Quarter/Kernel/settings.json` | `.../Quarter/Kernel/settings.json` |

Save them as UTF-8. When an app cannot read one of them, its settings page says so, and it uses nothing in it, and writes nothing to it until you mend or delete it.

A crash report, when there was a crash, is the file `last-crash.txt` in the app's own folder beside these. Wave's folder is named `Wavefront`.

## Keys of each app
Each guide ends its job with a table of the keys of that app: Statics, Voltage, Pilot, Entropy, Kernel. Ctrl+, opens the settings in all six apps, and Ctrl+Alt+S the versions of the project in all of them but Wave.

