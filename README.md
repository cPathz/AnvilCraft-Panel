## 💡 Note from the Author

> **Disclaimer:** This project was developed with the assistance of **Google Antigravity** code editor and **Google Gemini** for code generation. I mention this upfront for those who may have reservations about AI-assisted development.

This is a personal project born from the need to move away from using `.bat` files to start my Minecraft servers on Windows. My goal was to have all instances centralized and managed in a single, unified interface. Identifying a gap in existing solutions for my specific needs, I decided to build it myself. As a **Computer Engineer** (though not a professional programmer), I leveraged AI tools to bring this software to life.

I am completely open to feedback regarding **design, security, code structure, or functionality**. If you find this tool useful for your own personal use, please feel free to use it!

Special thanks to Bertware for the inspiration with their program called **BukkitGUI & bukkitgui2**.
`https://github.com/Bertware/`

# AnvilCraft Panel

![Status](https://img.shields.io/badge/Status-Beta-purple?style=flat-square)
![Version](https://img.shields.io/badge/Version-v0.2.0-blue?style=flat-square)
![License](https://img.shields.io/badge/License-GPL--3.0-blue?style=flat-square)

**Come join our Discord community:** https://discord.gg/4BcbbgBQRP

> **🛠️ ¿Vas a contribuir o desarrollar?** Lee primero [`docs/COMMANDS.md`](docs/COMMANDS.md) — tiene todos los comandos del proyecto en un solo lugar.

**AnvilCraft Panel** is a modern, high-performance game server manager for **Minecraft** and **Terraria**, built for power users and administrators. It provides a sleek, "premium" interface to create, manage, and monitor multiple server instances with ease.

Built with **Tauri v2** (Rust) and **SvelteKit**, AnvilCraft combines the performance of native code with the flexibility of modern web technologies.

<img width="1022" height="688" alt="IMG_0181" src="https://github.com/user-attachments/assets/dd9887ea-3eaa-4325-ba9d-7062de496870" />
<img width="1020" height="689" alt="IMG_0183" src="https://github.com/user-attachments/assets/053a798c-4592-464b-9fb0-602f4f60fbe2" />
<img width="1019" height="686" alt="IMG_0182" src="https://github.com/user-attachments/assets/84c2d596-ed3c-476d-b9f4-b9b62a64a871" />

## 🚀 Key Features

*   **Internationalization (i18n):** Full support for English and Spanish with automatic detection and manual toggle.
*   **Notification System:** Built-in Toast system for real-time, localized user feedback.
*   **Instance Management:** Create, start, stop, and kill server instances instantly.
*   **Multi-Version Support:**
    *   **Vanilla:** Download any version from the official manifest.
    *   **Forge:** Automated installer verification and execution.
    *   **Paper/Purpur:** (Planned/In-Progress) Support for optimized server software.
*   **Live Console:**
    *   Real-time stdout/stderr streaming.
    *   ANSI color support for readable logs.
    *   Command history and autocomplete support.
*   **Advanced Configuration:**
    *   Per-instance Java version selection.
    *   Configurable RAM allocation (Default 4GB).
    *   Automatic EULA management.
*   **Modern UI/UX:**
    *   Dark mode by default with glassmorphism effects.
    *   Responsive and fluid animations.
    *   No external CMD windows – everything is integrated.

## 🛠️ Tech Stack

*   **Frontend:** [SvelteKit](https://kit.svelte.dev/) + [TypeScript](https://www.typescriptlang.org/)
*   **Styling:** [TailwindCSS](https://tailwindcss.com/)
*   **Backend:** [Rust](https://www.rust-lang.org/) (via [Tauri](https://tauri.app/))
*   **State Management:** Svelte 5 Runes
*   **Build Tool:** Vite

## 📦 Installation

### Windows (MSI)
Download the latest `.msi` installer from the Releases section.
> **Note:** The installer is currently unsigned (Beta). You may need to verify the SHA-256 hash or bypass Windows SmartScreen initially.

### Manual Build / Development

Prerequisites:
- [Node.js](https://nodejs.org/) (v20+)
- [Rust](https://www.rust-lang.org/tools/install) (latest stable)
- [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (C++ workoad)

1.  **Clone the repository:**
    ```bash
    git clone https://github.com/cPathz/AnvilCraft-Panel.git
    cd AnvilCraft-Panel
    ```

2.  **Install dependencies:**
    ```bash
    npm install
    ```

3.  **Run in Development Mode:**
    ```bash
    npm run tauri dev
    ```

4.  **Build Release:**
    ```bash
    npm run tauri build
    ```

## 🛡️ Security

*   **CSP:** Strict Content Security Policy applied.
*   **Permissions:** Minimal capability set (ACL) configured in `default.json`.
*   **Isolation:** Instances run in isolated processes.

## 🤝 Contributing

Contributions are welcome! Please feel free to submit a Pull Request.

## 📝 License

Copyright © 2025-2026 Luis Macias (cPathz).

This project is licensed under the **GNU General Public License v3.0** (GPL-3.0-only) - see the [LICENSE](LICENSE) file. You can use, study, modify and share it, but any distributed version (modified or not) must also be released under the GPL-3.0 with its source code.

The "AnvilCraft Panel" name and logo are not covered by the license.

Versions published before 2026-12-07 were released under the MIT License.

## ⚠️ Third-party services

The optional Internet module can use **playit.gg** to share a server over
the internet. **This project is not affiliated with, associated with,
sponsored or endorsed by playit.gg or Developed Methods LLC.** playit.gg is an
independent service: each user creates and uses their own account, under
playit.gg's own terms and limits; this project does not control or guarantee
its availability. "playit.gg" is a trademark of its respective owner.

---
***Developed by Luis Macias (cPathz)**
