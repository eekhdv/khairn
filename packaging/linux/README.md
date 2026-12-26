# `packaging/linux`

Linux distribution manifests and desktop integration metadata for **Khairn**.

- **Responsibility**: Hold `.desktop` entry files, AppStream `*.metainfo.xml`, AppImage / `.deb` / Flatpak manifests, icons, and systemd/portal notes for shipping Khairn on Ubuntu, Fedora, Arch, and NixOS.
- **Allowed Dependencies**: References compiled artifacts and scripts under `scripts/`.
- **Forbidden Dependencies**: No application source code, compiled binaries, or embedded model weights.
- **Files & Naming Convention**: `kebab-case` or reverse-DNS App ID filenames (`dev.khairn.App.desktop`, `dev.khairn.App.metainfo.xml`, `flatpak/`).
