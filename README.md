# AnvilCraft Panel

![Status](https://img.shields.io/badge/Status-Beta-purple?style=flat-square)
![Version](https://img.shields.io/badge/Version-v0.2.3-blue?style=flat-square)
![Platforms](https://img.shields.io/badge/Platforms-Windows%20%7C%20Linux-informational?style=flat-square)
![License](https://img.shields.io/badge/License-GPL--3.0-blue?style=flat-square)

**AnvilCraft Panel** is a free desktop app to create, run and manage **Minecraft** and **Terraria** game servers on your own PC — no `.bat` files, no command windows, everything in one place.

Built with **Tauri v2** (Rust) and **SvelteKit**. Available in English and Spanish.

**Website:** https://anvilcraft.corpmore.com/

**Join our Discord community:** https://discord.gg/4BcbbgBQRP

<p align="center">
  <img src="docs/img/instancias.png" width="49%" alt="My instances" />
  <img src="docs/img/consola.png" width="49%" alt="Server console" />
</p>
<p align="center">
  <img src="docs/img/nueva-instancia.png" width="49%" alt="Create an instance: Minecraft or Terraria" />
  <img src="docs/img/ajustes.png" width="49%" alt="Global settings" />
</p>

## 🚀 Features

### Minecraft (Java Edition)
*   **16 server types:** Vanilla, Paper, Spigot, Purpur, Folia, Fabric, Quilt, Forge, NeoForge, Mohist, Arclight, Banner, Magma, and the Velocity, Waterfall and BungeeCord proxies.
*   **Portable Java:** downloads the right Java for each instance (Adoptium / Azul), with SHA-256 verification.
*   Per-instance RAM, Java version, JVM arguments and automatic EULA handling.

### Terraria
*   **Three server types:** Official (Re-Logic), **TShock** and **tModLoader**.
*   Verified downloads of the server and .NET; pick the Terraria version your friends need.
*   tModLoader mods from the **Steam Workshop**.

### For every server
*   **Live console** with colors, command history and an online-players list.
*   **Automatic world backups.**
*   Import / export instances as `.zip` (imports are checked and cleaned for safety).
*   Dark, modern interface; no external command windows.

### Optional modules (off in the official builds)
*   **Internet sharing** through [playit.gg](https://playit.gg) — share a server with friends without opening router ports. Each user links their own playit account. See *Third-party services* below.
*   **AI agent bridge** — a local, token-protected API so an AI assistant can help manage your servers. See [`docs/AGENT_BRIDGE.md`](docs/AGENT_BRIDGE.md).

## 📦 Installation

Download the latest version from the [**Releases**](https://github.com/cPathz/AnvilCraft-Panel/releases) page:

| System | File |
|---|---|
| **Windows 10/11** | `AnvilCraft Panel_x.y.z_x64-setup.exe` |
| **Linux** (any distro) | `.AppImage` — make it executable (`chmod +x`) and run it |
| **Linux** (Debian / Ubuntu) | `.deb` |

> **Note:** the installers are not code-signed yet (beta). Windows SmartScreen may warn you the first time: choose *More info → Run anyway*.
>
> **Linux** builds are new in 0.2.0 and still lightly tested. Feedback is welcome.

## 🛠️ Building from source

Prerequisites:
- [Node.js](https://nodejs.org/) 20 or newer
- [Rust](https://www.rust-lang.org/tools/install) (latest stable)
- **Windows:** [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the *Desktop development with C++* workload
- **Linux (Debian/Ubuntu):** `sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev patchelf file build-essential`

```bash
git clone https://github.com/cPathz/AnvilCraft-Panel.git
cd AnvilCraft-Panel
npm install
npm run tauri dev      # development mode
npm run tauri build    # release build
```

To include the optional modules: `npm run tauri build -- --features agent-bridge,internet-playit`.

All project commands are listed in [`docs/COMMANDS.md`](docs/COMMANDS.md).

## 🧰 Tech stack

*   **Frontend:** [SvelteKit](https://kit.svelte.dev/) + [TypeScript](https://www.typescriptlang.org/), Svelte 5 runes
*   **Styling:** [TailwindCSS](https://tailwindcss.com/)
*   **Backend:** [Rust](https://www.rust-lang.org/) via [Tauri v2](https://tauri.app/)
*   **Build tool:** Vite

## 🛡️ Security

*   **CSP:** strict Content Security Policy.
*   **Permissions:** minimal Tauri capability set (`src-tauri/capabilities/default.json`).
*   **Isolation:** each server runs in its own process.
*   **Verified downloads:** Java, .NET and game servers are checked (hash, size and source) before use.

Security reviews are documented in [`docs/SECURITY_AUDIT.md`](docs/SECURITY_AUDIT.md).

## 🤝 Contributing

Contributions are welcome! Open an issue or a pull request. Read [`AGENTS.md`](AGENTS.md) first for the project structure and rules.

## 📝 License

Copyright © 2025-2026 Luis Macias (cPathz).

This project is licensed under the **GNU General Public License v3.0** (GPL-3.0-only) — see the [LICENSE](LICENSE) file. You can use, study, modify and share it, but any distributed version (modified or not) must also be released under the GPL-3.0 with its source code.

The "AnvilCraft Panel" name and logo are not covered by the license.

Versions published before 2026-12-07 were released under the MIT License.

## ⚠️ Third-party services

The optional Internet module can use **playit.gg** to share a server over
the internet. **This project is not affiliated with, associated with,
sponsored or endorsed by playit.gg or Developed Methods LLC.** playit.gg is an
independent service: each user creates and uses their own account, under
playit.gg's own terms and limits; this project does not control or guarantee
its availability. "playit.gg" is a trademark of its respective owner.

Minecraft is a trademark of Mojang AB / Microsoft. Terraria is a trademark of
Re-Logic. This project is not affiliated with either.

## 💡 Note from the author

This is a personal project born from the need to stop using `.bat` files to start my Minecraft servers on Windows and to manage all of them from one interface. As a **Computer Engineer** (though not a professional programmer), I built it with the help of AI tools: version 0.1 with **Google Antigravity** and **Google Gemini**, and version 0.2 mainly with **Claude Code** (Anthropic). I mention this upfront for those who may have reservations about AI-assisted development.

I am completely open to feedback on **design, security, code structure or functionality**. If you find this tool useful, feel free to use it!

Special thanks to Bertware for the inspiration with **BukkitGUI & bukkitgui2** (https://github.com/Bertware/).

---
**Developed by Luis Macias (cPathz)**
