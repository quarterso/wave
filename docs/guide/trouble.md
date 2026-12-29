# When something goes wrong

| What you see | What to do |
|---|---|
| Windows does not know the publisher | This version is not signed yet. Check the `.sha256`, then **More info**, **Run anyway** |
| macOS says it cannot check the app | The build is not signed yet. Open System Settings, Privacy & Security, and choose **Open Anyway** |
| An answer looks wrong | Do not rely on it. Write to hello@quarterfi.com: the app and its version, what you did, what it said and what you expected |
| "Windows has no C tools yet" | Press **Show me how**. Linux inside Windows is made by Microsoft and free. It takes a restart |
| "Ubuntu needs valgrind first" | Press **Install them in a terminal**. It asks for your Ubuntu password |
| No errors show while you type | Open **Problems**. If a language server is missing, press **Get it** |
| Claude Code: "Not found on this computer" | Install it from its maker, or give its place in Settings, Coding agents |
| Pull requests do not show | Sign in once with `gh auth login` or `glab auth login` |
| "The circuit has no ground" | Press **G** and put one where 0 V is |
| "Nothing sets the voltage of the circled wire" | Only capacitors reach it. Give it a 10Meg resistor to ground |
| "... uses the model ..., which this circuit does not have" | Put the model's file beside the drawing and write `.include FILE`, or pick a part Voltage knows |
| The app stopped | Start it again, and open the file you were working on. Kernel, Voltage, Statics, Entropy and Pilot bring back what you had not saved, up to the last second or so, except from files that hold secrets. Work that had no file yet, and the calc line of Wave, are back when you start the app without a file. After a start with a file that work stays kept until then. What a window that is still open has not saved stays with that window. The report's place is shown |
