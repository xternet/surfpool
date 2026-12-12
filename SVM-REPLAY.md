# Surfpool 1.10.0+svm-replay

Start a local Solana validator at the state immediately after a mainnet slot or transaction. Run a test against that state and inspect the result over local RPC.

## Install the CLI

Install [SVM Replay 0.3.1](https://github.com/xternet/svm-replay/releases/tag/v0.3.1) with its runtime workers. Check that `svm-replay doctor` passes.

Download the archive for your platform and `SHA256SUMS` from [the fork release](https://github.com/xternet/surfpool/releases/tag/v1.10.0-svm-replay) into an empty directory. Linux x86-64 uses `linux-amd64`. Apple silicon uses `darwin-arm64`. Run these commands in that directory.

```sh
(
  set -eu
  case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) platform=linux-amd64 ;;
    Darwin-arm64) platform=darwin-arm64 ;;
    *) echo "Unsupported platform" >&2; exit 1 ;;
  esac
  file=surfpool-1.10.0-svm-replay-$platform.tar.gz
  grep -F "  $file" SHA256SUMS | shasum -a 256 -c -
  tar -xzf "$file" bin/surfpool
  mkdir -p "$HOME/.local/bin"
  install -m 755 bin/surfpool "$HOME/.local/bin/surfpool"
)
export PATH="$HOME/.local/bin:$PATH"
```

This replaces any existing `~/.local/bin/surfpool`. Use `command -v surfpool` to check which executable your shell selects.

## Try it

Use a disposable test wallet. A signature made with a mainnet wallet can be valid on mainnet. The keyless TxLab provider has fair-use limits.

```sh
surfpool start --help | grep -- --after
surfpool start --after 370652318
```

In a second terminal, run `surfpool stop --rpc-url http://127.0.0.1:8899` when done. To start from a transaction instead, replace the slot number with its signature. Historical state stays frozen. Advancing the local clock does not replay subsequent mainnet blocks.

## Source

The binaries come from [commit 6c53a6225e](https://github.com/xternet/surfpool/commit/6c53a6225ecb84db750a4b08207096208310eb18). The release tag adds this guide and the README. Related upstream changes are [#883](https://github.com/solana-foundation/surfpool/pull/883). The archive includes the upstream license and a NOTICE with the exact base commit.
