# Security Policy

NetFix runs with administrator/root rights and changes system network settings, so we take
security reports seriously. Thank you for helping keep NetFix and its users safe.

## Supported versions

Only the **latest release** receives security fixes. Please update before reporting.

| Version | Supported |
|---|---|
| Latest release ([Releases](https://github.com/berksemerci/netfix/releases/latest)) | ✅ |
| Older releases | ❌ |

## Reporting a vulnerability

**Please do not open a public issue for security problems.**

Report privately through GitHub instead:
**[Report a vulnerability](https://github.com/berksemerci/netfix/security/advisories/new)**
(repository *Security* tab › *Report a vulnerability*).

Please include:

- **Version and platform:** the NetFix version and your OS (Windows / macOS / Linux, with version).
- **What happens:** a description of the issue and its impact, for example privilege escalation,
  command injection, or settings changed without user action.
- **How to reproduce:** steps or a proof of concept. Minimal is best.
- **Fix ideas:** any suggested fix, if you have one.

### What to expect

- **Acknowledgement** within **7 days**.
- **Assessment and plan** (fix, mitigation or explanation) within **30 days**. Critical issues are
  handled faster.
- **Fix and advisory:** a fixed release and a GitHub Security Advisory that credits you (unless you
  prefer to stay anonymous).

Please give us a reasonable time to release a fix before any public disclosure.

## Scope

In scope:

- **The apps:** the `netfix-gui` desktop app and the `netfix` command-line tool.
- **Elevation and links:**
  - how NetFix elevates itself (UAC, the macOS administrator prompt, `pkexec`);
  - how NetFix runs system tools;
  - how NetFix opens links as the desktop user.
- **Settings it writes:** handling of network settings and the settings backup it writes
  (`network-backup.json`).
- **Release packages:** the packages published on GitHub Releases, and their checksums
  (`SHA256SUMS`).

Out of scope:

- vulnerabilities in the operating system's own network tools or in third-party DNS/proxy servers
  a user chooses;
- issues that require an already compromised administrator account;
- builds modified by third parties.

## Verifying downloads

Every release has a `netfix-<version>-SHA256SUMS.txt` file. Check a download against it.

**Linux / macOS:**

```sh
sha256sum -c netfix-<version>-SHA256SUMS.txt --ignore-missing
```

**Windows (PowerShell):**

```powershell
Get-FileHash .\netfix-<version>-windows-x86_64.zip -Algorithm SHA256
```

Compare the hash with the matching line in the SHA256SUMS file. Only download NetFix from
<https://github.com/berksemerci/netfix/releases>.

## Security design notes

- **No server contact:** NetFix makes no network requests of its own: no telemetry and no update
  checks. See [PRIVACY.md](PRIVACY.md).
- **Clean dependencies:** the build fails on dependencies with unknown or copyleft licenses
  ([THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)), and `Cargo.lock` is enforced with `--locked`
  in CI.
- **Links open safely:** NetFix only opens `https://` URLs, and it opens them as the normal
  desktop user, never in an elevated browser.
- **Original settings are kept:** before its first DNS or proxy change, NetFix backs up your
  original settings so they can be restored.
