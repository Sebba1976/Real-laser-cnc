# Signed application updates

Installed desktop builds check the repository's active **Latest Build** prerelease
on startup. The endpoint is explicitly tagged `latest-build`; GitHub's generic
latest-release endpoint excludes prereleases. Checks run independently of machine
controls. Offline or failed checks leave the app usable, and **Check for updates**
offers a retry and details.

The app never installs from a startup check alone. The user reviews the version,
saves/exports their work, disconnects their machine, and confirms **Download,
install & restart**. The backend checks consent and machine state, holds the
connection lock throughout download and installation, and verifies the package
signature against its embedded public key. A failed verification cannot launch
the installer. Standard Windows installer elevation prompts may still appear.
The app may need to be reopened if the installer does not relaunch it.

## One-time GitHub setup

A signing key pair was generated for this repository. Its public key is in
`src-tauri/tauri.conf.json`. The private key is **outside Git** at:

`%USERPROFILE%\.tauri\real-laser-cnc-updater\updater.key`

The dedicated Windows directory permits access only to the creating user.
The key has an empty signing password; protect and back it up securely.
Never commit the private key or paste it into a chat or issue.

Before pushing this change, open the repository's [Actions secrets settings](https://github.com/Sebba1976/Real-laser-cnc/settings/secrets/actions)
and create **TAURI_SIGNING_PRIVATE_KEY** with the complete private-key file
contents. To copy it locally using PowerShell:

```powershell
Get-Content -Raw "$env:USERPROFILE\.tauri\real-laser-cnc-updater\updater.key" | Set-Clipboard
```

Paste into the GitHub secret field, save, and clear the clipboard afterwards.
Alternatively, if GitHub CLI is installed and authenticated:

```powershell
Get-Content -Raw "$env:USERPROFILE\.tauri\real-laser-cnc-updater\updater.key" | gh secret set TAURI_SIGNING_PRIVATE_KEY --repo Sebba1976/Real-laser-cnc
```

Leave **TAURI_SIGNING_PRIVATE_KEY_PASSWORD** absent for this key. The workflow
supports that optional secret if a future encrypted key is introduced.
Missing signing credentials fail the publishing job before the existing release
is changed. Invalid signing credentials fail the preliminary signed build first.
The secret must match the embedded public key; an installer signed with another
valid key will be rejected by installed applications.

Install the first updater-enabled **Windows NSIS setup installer** manually once.
Older builds cannot update themselves. Use the installer rather than the raw
portable `.exe`; Tauri does not support updating portable copies. Subsequent
newer releases can be installed from inside that installed app.

## Publishing and versioning

CI tests first, then `scripts/prepare-release.mjs` stamps all application versions
and lockfiles to `<source major>.<source minor>.<GitHub workflow run number>`.
For example, source `0.1.0` and run 123 produce `0.1.123`. This makes successive
pushes detectable even though they share one rolling release tag. Rerunning the
same workflow retains its version; it does not offer an update to users already
on that version. Run numbers above 65535 fail clearly to respect Windows installer
limits; increase the source minor and revise the mapping before that threshold.
Keep source versions synchronized, and never reduce major/minor versions.

CI builds signed updater artifacts before moving `latest-build`. It publishes
the installer, signature and `latest.json` with `draft: false` and
`prerelease: true`, then removes superseded assets. Publication is not an atomic
operation: if a client checks or downloads during replacement, retry after the
workflow succeeds. Interrupted downloads do not install a partial package.

The public verification key and HTTPS endpoint are fixed in the app; the frontend
cannot supply a download URL. Signed versions are required as well as signed
bytes, preventing metadata from pairing an old installer with a new version.
Keep the same signing key for future releases. Losing it breaks automatic updates
for existing installations. Key rotation needs a planned bridge release or manual
reinstallation; do not regenerate a key on each CI run.

Only Windows x64 installers are currently published by this repository. Core
cross-platform tests remain in CI; macOS/Linux updater packages require their own
packaging/signing jobs before in-app updates can be offered there. Mobile store
update distribution is outside this desktop updater.

## Verification and recovery

Run `cargo test --locked`, `npm run build`, and
`node --test scripts/prepare-release.test.mjs`. The native updater test checks that
missing consent and connected-machine installation requests are rejected before
network download. It never launches an installer.

After publishing, verify that `latest.json` contains the stamped version and a
`windows-x86_64` NSIS URL/signature. On a separate installed copy of an older signed
build, check the startup notice, choose Later, then confirm an update with the
machine disconnected. Check progress, installer completion and the new version
after reopening. This final release-to-release test requires the configured
GitHub secret and two published builds; a dev run cannot prove installer replacement.

If checking fails, confirm connectivity and that the release has `latest.json`.
If verification fails, retry after publication completes, then check CI key
configuration; never bypass signature checks. If installation fails, close other
app instances and use the signed setup installer manually. Profiles/preset files
are stored in the user's application data directory; keep backups. Workspace
geometry is not automatically saved by the updater.

Implementation references: [Tauri updater](https://v2.tauri.app/plugin/updater/)
and [tauri-action v0 inputs](https://github.com/tauri-apps/tauri-action/blob/v0/action.yml).
