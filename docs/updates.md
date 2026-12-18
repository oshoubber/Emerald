# Signed updates for portable Emerald

## Using the updater

If you have v0.3.1 or earlier, exit Emerald from its tray menu and download the first updater-enabled [stable release](https://github.com/oshoubber/Emerald/releases/latest) manually. Replace the old EXE at the same path. Keep it in a folder you can write to.

**Settings → About Emerald** shows the running version. A worker checks the latest GitHub release at startup if the previous successful check is at least 24 hours old, then daily while running. Offline checks retry silently after 5 to 60 minutes. Turn off **Check for updates daily** to use **Check for updates** manually. GitHub receives a standard HTTPS request with an Emerald user agent. Emerald sends no profile or device data.

Click the download arrow beside Settings or **Update available** in About. Save pending edits and finish recording or playing macros first. If a device is busy, Emerald waits and continues automatically. You can cancel the wait before the download starts. Emerald verifies the download, exits through its tray host and opens the updated app at the same path. Live effects can pause while it restarts. Keyboard interception still requires a new opt-in.

Profiles and scenes stay in `%LOCALAPPDATA%\Emerald Devices\preferences.json`. Only the check preference, timestamp and offered version go into the adjacent `updates.json`.

## Release signing

Emerald v0.4.0 is the first release with an update signing key. The production public key is pinned in `assets/update.pub`. Keep this key for subsequent releases. The bootstrap steps below are for initial provisioning only. If the secret goes missing, recover the matching key or plan a manual upgrade before rotating it.

1. Protect release tags and review changes to the workflow and signing scripts. Use a trusted checkout with Node.js and GitHub CLI authenticated for `oshoubber/Emerald` with Actions secret management permission.
2. For an unconfigured repository only, run `node scripts/setup-update-key.mjs` once. It creates a dedicated Ed25519 key pair, writes the 32-byte public key to `assets/update.pub` and sends the base64 PKCS#8 private key to the repository Actions secret `EMERALD_UPDATE_KEY` through stdin. It refuses to replace an existing secret or pin. The script keeps no private backup. For offline escrow, generate the pair in your secure key store instead, supply the same secret format and export only the raw public key to that file.
3. Commit the public pin with the updater, bump the package version in `Cargo.toml`, refresh the Emerald entry in `Cargo.lock` and test. Push the reviewed commit, then its matching `vX.Y.Z` tag. A push to master alone just builds the Windows artifact.
4. Verify the release has `Emerald.exe`, `Emerald.exe.sha256`, `update.json` and `update.json.sig`. Existing installations need the first signed build manually. From the next higher stable tag, that build can update in place.

The workflow tests and packages on Windows, then signs the exact portable bytes in a separate job. Only the signing step receives the private key. Missing or mismatched keys stop stable publication. Prereleases stay outside this channel.

For rotation, first ship a transition build pinned to the next key using a separately reviewed signing procedure that signs that build with the old key. Keep an offline copy of the old private key for this if required. Changing both keys at once, losing the original key or revoking a compromised key requires a manually authenticated upgrade.

## Verification and recovery

Discovery uses the [latest release API](https://api.github.com/repos/oshoubber/Emerald/releases/latest). Only numeric stable versions greater than the running Cargo version qualify. All three downloads use the same fixed repository and tag. Verification covers the raw manifest bytes, repository, version, x64 Windows MSVC target, portable distribution, filename, size and SHA-256. The checksum text file is for manual downloads.

The helper stages in `<executable>.emerald-update` beside the original, holds an exclusive installation lock during replacement and waits for a clean parent exit. It retains a verified `previous.exe` until the new UI signals readiness. A failed launch restores the previous EXE. If the process is still running without signaling readiness, the helper leaves the backup in place. If an interrupted update prevents startup, exit all Emerald instances and recover from a verified release at the same path. Never run unverified files from a staging directory.

## Local checks

- `./package.ps1 -StageOnly` runs release tests and puts a production-mode build in `target/staged`, leaving the installed app alone.
- `cargo test --locked --release live_release_check -- --ignored --nocapture` exercises the real GitHub check without installing.
- `./qa/test-updates.ps1` uses PowerShell 7.4+, Node.js and a Windows desktop. It builds two isolated versions under `target` with disposable keys, simulated hardware and a local file transport. The production executable contains no fixture transport or signing key.
- With a `visual-fixtures` release build, run `./qa/check-layouts.ps1 -Exe target/release/Emerald.exe -Only Settings,UpdateAvailable,UpdateProgress,UpdateError` to capture compact and desktop states.
