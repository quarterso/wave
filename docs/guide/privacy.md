# Your files and your privacy

- **Works without an account; connects only if you sign in.** Nothing asks you to sign in. Kernel has Sign in under Settings, About, and for now it reaches only an account service on this computer. Only the sign-in is sent, never your files.
- **No telemetry.** The apps send no usage data. A crash report stays on your computer, and the app tells you where. Kernel's **Send feedback…** opens a message in your own mail, and you decide whether to send it.
- **Your projects are plain files** in your own folders. Remove the app, and they are all there.
- **Checkpoints** live in Git's own storage inside your project, away from your branches.
- **Files that Git ignores**, such as `.env`, are copied for put-back to a folder only you can read on this computer. Switch it off in Settings, Checkpoints.
- **Text not saved yet** is kept beside the settings until you save. Files that hold secrets are never copied there.
- **Files a drawing names** are read only from the drawing's own folder.

## What uses the network
Only what you start yourself, with one exception. When a folder that you trusted is open, Kernel asks GitHub or GitLab for its pull requests, checks and issues, through your own `gh` or `glab`. It does so also at a start that opens the last folder, unless you switch off **Open the last folder** in the settings. Without `gh` or `glab`, or in a folder that you have not trusted, it asks nothing.

| What | Where it goes |
|---|---|
| Programs you already have: Git, `gh`, `glab`, ssh, Docker, package managers, Claude Code and other agents | Where each of them goes. An agent sends what you give it to its maker, also with `voltage ask` |
| `entropy fetch URL` | One request to the address that you type |
| A database address in Entropy, and `entropy put` | The server that you name |
| `entropy serve`, `pilot share serve` | Answers browsers on this computer. With `--lan`, others in your network too |
| `pilot live` | Listens on this computer only (127.0.0.1) for the telemetry that your ground station forwards. It sends nothing |
| `voltage soak` | Sends your commands to the instruments that you list |
| `kernel-cli sbom --nvd FOLDER --online` | Asks the US National Vulnerability Database about the products that you list |
| `kernel-cli toolbox` | Downloads the platforms and libraries that you ask for |
| `kernel-cli in-service watch --listen`, and the commands that talk to a debug probe | The address that you give |

A pipeline, a notebook or a task of a project is a program. What it does on the network is its own affair, so run only what you trust.
