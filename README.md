## CiteCheck

[![Latest Release](https://img.shields.io/github/v/release/meridian-research-tools/citecheck?label=Download&color=blue)](https://github.com/meridian-research-tools/citecheck/releases/latest)
[![License: GPL v3+](https://img.shields.io/badge/License-GPLv3%2B-green.svg)](./LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%20x64-lightgrey.svg)](https://github.com/meridian-research-tools/citecheck/releases/latest)

A fast, local-first desktop reference and citation auditing app for Windows (x64), built with Tauri v2, Rust, Svelte 5, and TypeScript. Verify bibliographies and in-text citations locally with deterministic evidence, no accounts, and zero telemetry.

Read-Only & Evidence-First: CiteCheck never edits your original > .docx, .md, .bib, or .ris files and never outputs a definitive
"fake" verdict. Every status is a review signal (Verified, DOI Not Found, Metadata Mismatch, Retracted, Unverified, or In-Text / Reference Mismatch).

## Key Features

- Local-First & Read-Only: Parses .docx (footnotes and endnotes included), .md, .bib, .ris, and pasted text locally without modifying source files.
- Zero Telemetry & Privacy: Full document text, file paths, and author identity stay on your device; only parsed DOI or   title/author/year queries go directly to open APIs.
- Multi-Index Checks & Retractions: Deterministic checks via Crossref (with Retraction Watch), OpenAlex, PubMed, and DataCite with local SQLite cache (cache.sqlite) and optional Polite Pool email or OpenAlex API key.
- Offline Cross-Check: Finds missing in-text citations, unused references, year mismatches, and duplicates in Offline Mode.
- Evidence Inspector & CSL Styles: Top-bottom comparison with red diff highlights, one-click Google Scholar search, read-only edit reminders, CSL formatting (APA 7, IEEE, Vancouver, Elsevier, Springer), BibTeX/RIS, and HTML/MD/CSV/JSON reports.
- Batch Folder & CLI: Scan folders of .docx or .md files in one run or use citecheck-cli for headless audits.
- 11 OS Languages, Theme & Font: Auto-detects 11 OS languages (en, tr, fr, ru, pt, zh, ja, ko, fa with RTL, es, de; fallback en), separate Light and Dark buttons, and Small/Normal/Large font sizes.

## Download (Windows x64)

👉 **[Download CiteCheck v1.0.2 Installer (.exe)](https://github.com/meridian-research-tools/citecheck/releases/latest)**

* **No Administrator rights required:** Installs cleanly in per-user (`currentUser`) mode.
* **Clean uninstall:** Standard Windows *Apps & Features* removal (preserves user data by default).

#### Install via Package Managers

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

## Verification, Security & Checksums

Unsigned Windows binaries may trigger a SmartScreen warning on first launch; verify release artifacts before running:

- SHA-256 Checksums: Compare your downloaded .exe or .zip hash against the SHA-256 checksums published with the release.
- VirusTotal Scan: Check the published VirusTotal report (67/68 in release notes) and match the file hash.

* **SHA-256 (`CiteCheck_1.0.2_x64-setup.exe`):**
  `7F735CF28CD63A992CB89830B212733BA2C6DE084A1C41B13781F114D65EB996`
* **VirusTotal:** [67/68 clean scan report](https://www.virustotal.com/gui/file/7f735cf28cd63a992cb89830b212733ba2c6de084a1c41b13781f114d65eb996) *(Single SecureAge flag is a known static-ML false positive on unsigned NSIS installers.)*

## License

Copyright (C) 2026 Meridian Suite Contributors.  
Licensed under the **GNU General Public License v3.0 or later (`GPL-3.0-or-later`)**. See [LICENSE](./LICENSE) for details.

## Screenshots

<img width="2720" height="1530" alt="1" src="https://github.com/user-attachments/assets/a15aff8c-74c3-419a-94e2-c61bda0c915e" />
<img width="2720" height="1530" alt="2" src="https://github.com/user-attachments/assets/742f6007-fd2e-4743-b478-8678b54eb35c" />
<img width="2720" height="1530" alt="3" src="https://github.com/user-attachments/assets/7976e264-930e-43e9-b7e0-f4732232fd5d" />
<img width="2720" height="1530" alt="4" src="https://github.com/user-attachments/assets/0d5734e7-65a6-4c27-b0ea-12ed162f7bc7" />
<img width="2720" height="1530" alt="5" src="https://github.com/user-attachments/assets/7e667702-a7e4-41e8-a3bb-542996d67a24" />
<img width="2720" height="1530" alt="6" src="https://github.com/user-attachments/assets/f8a70cca-f660-4f3c-ad8a-ecd3aa0a41f0" />
