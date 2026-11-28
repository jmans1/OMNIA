# OMNIA Download and Installation Guide

Download the latest stable release from the [OMNIA GitHub Releases page](https://github.com/jmans1/OMNIA/releases). Choose the archive for your operating system and CPU. Release archives include the OMNIA executable, a default `config.toml`, this project's README and license, and the matching installer where applicable.

## Windows 10/11 (x64)

1. Download `omnia-windows-x86_64.zip` from the Releases page. Download `SHA256SUMS` too if you want to verify the archive.
2. Extract the ZIP into a new folder. In PowerShell, for example:

   ```powershell
   Expand-Archive .\omnia-windows-x86_64.zip .\omnia-windows-x86_64
   Set-Location .\omnia-windows-x86_64
   ```

3. Run the installer from the extracted folder:

   ```powershell
   Set-ExecutionPolicy -Scope Process Bypass
   .\install.ps1
   ```

4. Close and reopen your terminal, then start OMNIA:

   ```powershell
   omnia
   ```

The installer places OMNIA in `%LOCALAPPDATA%\Programs\OMNIA` and adds that directory to your user PATH. Administrator access is not required. Your existing `config.toml` is preserved during upgrades. Close other OMNIA windows before updating because Windows may prevent replacing an executable that is still running.

The release is not signed with a code-signing certificate, so Windows SmartScreen may show a warning. Verify that you downloaded the file from the official Releases page before running it.

To check the ZIP's SHA-256 digest, run:

```powershell
Get-FileHash .\omnia-windows-x86_64.zip -Algorithm SHA256
```

Compare the displayed hash with the `omnia-windows-x86_64.zip` entry in `SHA256SUMS`.

## Linux (x86_64)

Download `omnia-linux-x86_64.tar.gz` and `SHA256SUMS` from the Releases page. In the download directory, verify the archive, extract it, and run the installer:

```sh
grep 'omnia-linux-x86_64.tar.gz$' SHA256SUMS | sha256sum -c -
tar -xzf omnia-linux-x86_64.tar.gz
cd omnia-linux-x86_64
chmod +x install.sh
./install.sh
```

The installer places the executable in `~/.local/opt/omnia` and creates a launcher at `~/.local/bin/omnia`. If `~/.local/bin` is not on your PATH, add the `export PATH="$HOME/.local/bin:$PATH"` line printed by the installer to your shell profile, then reopen the terminal.

For secure API-key storage, a Secret Service-compatible credential store must be available in your Linux desktop session.

## macOS

Download the archive matching your CPU:

- Apple Silicon: `omnia-macos-aarch64.tar.gz`
- Intel: `omnia-macos-x86_64.tar.gz`

Download `SHA256SUMS` as well. For Apple Silicon, verify and extract the archive with:

```sh
grep 'omnia-macos-aarch64.tar.gz$' SHA256SUMS | shasum -a 256 -c -
tar -xzf omnia-macos-aarch64.tar.gz
cd omnia-macos-aarch64
chmod +x install.sh
./install.sh
```

For Intel Macs, replace `aarch64` with `x86_64` in the checksum, archive, and folder names. The installer creates a launcher at `~/.local/bin/omnia`; add that directory to your PATH if needed, as described in the Linux section.

This release is not signed or notarized, so macOS may show a developer verification warning on first launch. Only run files downloaded from the official OMNIA Releases page.

## Build from source

Install stable Rust and Cargo, clone the repository, and build from its directory:

```sh
git clone https://github.com/jmans1/OMNIA.git
cd OMNIA
cargo build --release --locked
```

The executable is written to `target/omnia-build/release/omnia` (`omnia.exe` on Windows). You can copy `config.toml` next to the executable. Linux builds require `pkg-config` and the D-Bus development package (`libdbus-1-dev` on Ubuntu/Debian); Linux API-key storage also needs a Secret Service-compatible credential store at runtime.

## Troubleshooting

- If the `omnia` command is not found, reopen the terminal. On Linux and macOS, ensure `~/.local/bin` is on your PATH.
- If an update fails because a file is in use, close other OMNIA windows and run the installer again.
- Add or manage provider API keys as described in the [User Guide](USER_GUIDE.md). Never put API keys in source files, config files, screenshots, or logs.
- Provider access, model availability, account limits, and billing depend on the provider. Check your provider's developer console if a request fails.

## Publish a new release

Push source changes to `main` first and make sure the CI workflow passes. Update the version in `Cargo.toml` and `CHANGELOG.md`, then create and push a matching version tag. For example, a future `0.1.1` release would use:

```sh
git tag v0.1.1
git push origin v0.1.1
```

The GitHub Actions release workflow builds Windows x64, Linux x64, macOS Apple Silicon, and macOS Intel archives, generates `SHA256SUMS`, and publishes them on the Releases page.
