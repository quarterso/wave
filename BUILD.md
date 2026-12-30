# Build

## All systems

- Git, and [rustup](https://rustup.rs) with the stable toolchain (`rust-toolchain.toml` selects it).
- A network connection for the first build: Cargo fetches the dependencies, some of them from GitHub.
- Time and disk space. The first build is large.

One command builds Wave and its command line:

    cargo app

It is short for `cargo build --release` with the packages of this app (see `.cargo/config.toml`). If memory runs out, use `cargo app -j 4` or less.

Do not add `--locked`: the lock file was trimmed from a larger workspace, and Cargo drops what is not needed on the first build. The versions that stay do not change.

The programs are in `target/release`: `wavefront-app` and the command line `wave`. Keep them together in one folder.

**How far this list is checked:** it was built on one Ubuntu computer under Windows that already had the tools, not on a clean one. The package names below are not proven. Say what was missing if a build fails.

## Linux (Ubuntu or Debian)

    sudo apt-get install git build-essential pkg-config cmake libfontconfig-dev libwayland-dev libx11-xcb-dev libxcb1-dev libxcb-randr0-dev libxcb-xfixes0-dev libxkbcommon-dev libxkbcommon-x11-dev libvulkan1 mesa-vulkan-drivers

The list without `git`, `cmake` and `mesa-vulkan-drivers` comes from the documents of GPUI. Those three are our guess. You need a working Vulkan driver to open a window.

Fedora and Arch names, from the documents of GPUI (not tried by us):

    sudo dnf install gcc pkgconf-pkg-config fontconfig-devel wayland-devel libxkbcommon-devel libxcb-devel libxkbcommon-x11-devel vulkan-loader
    sudo pacman -S --needed gcc pkgconf fontconfig wayland libxkbcommon libxcb libxkbcommon-x11 vulkan-icd-loader

## Windows 10 or 11 (unverified)

- Visual Studio Build Tools with "Desktop development with C++", including the Windows SDK. The window library compiles its shaders with `fxc.exe` from the SDK.
- Git and rustup with the `x86_64-pc-windows-msvc` toolchain.

If `fxc.exe` is not found, set `GPUI_FXC_PATH` to its full path.

## macOS (unverified)

- Xcode from the App Store, not only the command line tools: the window library needs `xcrun metal`. Then run `sudo xcodebuild -license accept`.
- CMake may be needed: `brew install cmake`.
