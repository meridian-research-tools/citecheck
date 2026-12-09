# CiteCheck

[![Latest Release](https://img.shields.io/github/v/release/meridian-research-tools/citecheck?label=Download&color=blue)](https://github.com/meridian-research-tools/citecheck/releases/latest)
[![License: GPL v3+](https://img.shields.io/badge/License-GPLv3%2B-green.svg)](./LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%20x64-lightgrey.svg)](https://github.com/meridian-research-tools/citecheck/releases/latest)

**CiteCheck** is a lightweight, local-first desktop application for checking and verifying academic citations and references. Built with Tauri and Rust, it runs offline on your machine without uploading your manuscripts to external servers.

## Download (Windows x64)

👉 **[Download CiteCheck v1.0.2 Installer (.exe)](https://github.com/meridian-research-tools/citecheck/releases/latest)**

* **No Administrator rights required:** Installs cleanly in per-user (`currentUser`) mode.
* **Clean uninstall:** Standard Windows *Apps & Features* removal (preserves user data by default).

### Install via Package Managers

**WinGet**
```powershell
winget install MeridianTools.CiteCheck
```

**Scoop**
```powershell
scoop bucket add meridian [https://github.com/meridian-research-tools/scoop-bucket](https://github.com/meridian-research-tools/scoop-bucket)
scoop install meridian/citecheck
```

**Chocolatey**
```powershell
choco install citecheck
```

## Security & Windows SmartScreen

Because CiteCheck is an independent open-source project without a commercial code-signing certificate yet, Windows SmartScreen may show a *"Windows protected your PC"* prompt on first run. Click **More info** → **Run anyway** to continue.

* **SHA-256 (`CiteCheck_1.0.2_x64-setup.exe`):**
  `7F735CF28CD63A992CB89830B212733BA2C6DE084A1C41B13781F114D65EB996`
* **VirusTotal:** [67/68 clean scan report](https://www.virustotal.com/gui/file/7f735cf28cd63a992cb89830b212733ba2c6de084a1c41b13781f114d65eb996) *(Single SecureAge flag is a known static-ML false positive on unsigned NSIS installers.)*

## License

Copyright (C) 2026 Meridian Suite Contributors.  
Licensed under the **GNU General Public License v3.0 or later (`GPL-3.0-or-later`)**. See [LICENSE](./LICENSE) for details.
