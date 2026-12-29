# Installing whygit 0.7.0

`whygit` is a Rust 2024 command-line tool that explains why code changed. It analyzes Git history across eight languages and ships as a single `whygit` binary (`whygit.exe` on Windows). Prebuilt archives are published for Linux, macOS, and Windows, and the default build has zero C dependencies.

## Supported platforms

| Platform | Rust target | Release archive |
| --- | --- | --- |
| Linux x86_64 | `x86_64-unknown-linux-gnu` | `whygit-0.7.0-x86_64-unknown-linux-gnu.tar.gz` |
| Linux arm64 | `aarch64-unknown-linux-gnu` | `whygit-0.7.0-aarch64-unknown-linux-gnu.tar.gz` |
| macOS Apple Silicon | `aarch64-apple-darwin` | `whygit-0.7.0-aarch64-apple-darwin.tar.gz` |
| macOS Intel | `x86_64-apple-darwin` | `whygit-0.7.0-x86_64-apple-darwin.tar.gz` |
| Windows x86_64 | `x86_64-pc-windows-msvc` | `whygit-0.7.0-x86_64-pc-windows-msvc.zip` |

Each default archive contains the `whygit` binary at its root. Optional Tree-sitter AST builds are published next to the default archives with a `-tree-sitter` suffix, for example `whygit-0.7.0-x86_64-unknown-linux-gnu-tree-sitter.tar.gz`.

## Install with the POSIX installer

The `install.sh` script detects Linux or macOS and the CPU architecture with `uname`, downloads the matching archive and `SHA256SUMS.txt`, verifies the SHA-256 checksum when `sha256sum` or `shasum` is available, and installs `whygit` into `~/.local/bin` by default.

```sh
curl -fsSL https://raw.githubusercontent.com/n44897162-eng/whygit/v0.7.0/install.sh | sh
```

To inspect the script before running it:

```sh
curl -fsSL https://raw.githubusercontent.com/n44897162-eng/whygit/v0.7.0/install.sh -o install.sh
less install.sh
sh install.sh
```

Choose a different destination with `WHYGIT_INSTALL_DIR`:

```sh
curl -fsSL https://raw.githubusercontent.com/n44897162-eng/whygit/v0.7.0/install.sh | WHYGIT_INSTALL_DIR="$HOME/bin" sh
```

Set `WHYGIT_VERSION` to install another published release, for example `WHYGIT_VERSION=0.7.0`. If `~/.local/bin` is not on your `PATH`, add it:

```sh
export PATH="$HOME/.local/bin:$PATH"
```

## Homebrew (macOS and Linux)

The repository includes a Homebrew formula at `whygit.rb` for macOS arm64, macOS x86_64, and Linux x86_64. When the `n44897162-eng/whygit` tap is published:

```sh
brew tap n44897162-eng/whygit
brew install whygit
```

If you are working from a checkout and the tap is not published yet, create a local tap and install the formula from it:

```sh
brew tap-new n44897162-eng/whygit
mkdir -p "$(brew --repository)/Library/Taps/whygit/homebrew-whygit/Formula"
cp whygit.rb "$(brew --repository)/Library/Taps/whygit/homebrew-whygit/Formula/whygit.rb"
brew install whygit
```

Run `brew test whygit` to execute the formula's `whygit --version` test.

## Scoop (Windows)

The repository includes a Scoop manifest at `whygit.json` for Windows x86_64. If the `whygit` bucket is available:

```powershell
scoop bucket add whygit https://github.com/n44897162-eng/whygit
scoop install whygit
```

You can also install the manifest directly from the tagged release:

```powershell
scoop install https://raw.githubusercontent.com/n44897162-eng/whygit/v0.7.0/whygit.json
```

## Build from source with Cargo

Requirements: Rust 1.85 or newer (Rust 2024 edition) and Git.

```sh
git clone https://github.com/n44897162-eng/whygit.git
cd whygit
cargo build --release --bin whygit
./target/release/whygit --version
```

On Windows, run `.\target\release\whygit.exe --version`. To install the binary into Cargo's bin directory instead, run `cargo install --path . --locked`.

## Optional Tree-sitter AST build

The default build uses pure-Rust extractors for all eight supported languages and has zero C dependencies. Enable the optional `tree-sitter` feature to parse Rust, TypeScript, and Python with Tree-sitter CSTs; Go, Java, C#, C++, and Kotlin remain pure Rust.

```sh
cargo build --release --bin whygit --features tree-sitter
```

The Tree-sitter build compiles grammar parsers, so a C/C++ compiler must be available (`cc`, `clang`, `gcc`, or the MSVC build tools). The resulting binary is `target/release/whygit` (`target\release\whygit.exe` on Windows). Prebuilt Tree-sitter archives use the `-tree-sitter` suffix described above.

## Verify the installation

```sh
whygit --version
whygit status
```

`whygit --version` should print `whygit 0.7.0`. Run `whygit status` inside a Git repository to confirm that the CLI can read the repository and report its extractor status.

## Verify release checksums manually

```sh
curl -fsSLO https://github.com/n44897162-eng/whygit/releases/download/v0.7.0/SHA256SUMS.txt
grep 'whygit-0.7.0-x86_64-unknown-linux-gnu.tar.gz' SHA256SUMS.txt
sha256sum whygit-0.7.0-x86_64-unknown-linux-gnu.tar.gz
```

Compare the printed digest with the matching line in `SHA256SUMS.txt`. On macOS, use `shasum -a 256` instead of `sha256sum`. The POSIX installer performs this verification automatically.

## Troubleshooting

- `whygit: command not found`: add `~/.local/bin` (or your `WHYGIT_INSTALL_DIR`) to `PATH`.
- Unsupported platform: build from source with Cargo; prebuilt archives cover Linux x86_64/aarch64, macOS arm64/x86_64, and Windows x86_64.
- Checksum mismatch: remove the downloaded archive and retry, then compare against `SHA256SUMS.txt` from the release page.
- Tree-sitter build fails: install a C/C++ compiler and retry `cargo build --release --bin whygit --features tree-sitter`.
