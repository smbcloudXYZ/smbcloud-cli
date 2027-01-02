# Native Installation

Install directly from [crates.io](https://crates.io/crates/smbcloud-cli) using Cargo.

## Prerequisites

- [Rust](https://rustup.rs) (stable toolchain)

## Install

```bash
cargo install smbcloud-cli
```

## Verify

```bash
smb --version
```

## Upgrade

```bash
cargo install smbcloud-cli --force
```

## Uninstall

```bash
cargo uninstall smbcloud-cli
```

## Troubleshooting

**`error: proc-macro derive panicked … Error loading .env file`**

This error appears on older versions of `smbcloud-cli` (before `0.3.37`). Upgrade to the latest version, which needs no `.env` file.

**``error: environment variable `CLI_CLIENT_SECRET` not defined at compile time``**

Versions up to `1.11.0` need this variable to build. Install a later version, or use one of the [other channels](./install.md), which ship pre-built binaries.

**`error[E0463]: can't find crate for std`**

Your Rust toolchain is missing the target. Run:

```bash
rustup target add <target>
```
