# Toolchain versions

payCrypt_v2 spans several toolchains. To get reproducible builds across machines
and CI, every supported tool version is pinned in machine-readable files at the
repository root:

| Tool        | Version file      | Pinned version | Install helper                         |
|-------------|-------------------|----------------|----------------------------------------|
| Node.js     | `.nvmrc`          | `20` (20.18.0) | `nvm install` / `asdf install`        |
| npm         | (implied by node) | bundled w/ 20  | —                                      |
| Foundry     | `.tool-versions`  | `1.0.0`        | `foundryup -v 1.0.0`                   |
| Scarb       | `.tool-versions`  | `2.11.4`       | `asdf install scarb 2.11.4`            |
| Cairo       | `.tool-versions`  | `2.11.4`       | `asdf install cairo 2.11.4`            |
| Starknet Foundry (snforge) | `contracts/starknet_contract/Scarb.toml` (`snforge_std`) | `0.43.1` | `snfoundryup -v 0.43.1` |

The Cairo contract also pins its dependencies in `contracts/starknet_contract/Scarb.lock`,
which is committed so `scarb build` resolves identical dependencies offline.

## Using asdf (recommended)

```bash
asdf install            # reads .tool-versions
```

## Using nvm

```bash
nvm install              # reads .nvmrc
nvm use
```

## Verifying versions

`scripts/check-versions.sh` compares the installed toolchain against the pinned
values and fails with the expected vs. actual version on any mismatch:

```bash
bash scripts/check-versions.sh
```

## CI

CI runs `bash scripts/check-versions.sh` before building so an outdated runner
fails fast with a clear message instead of producing a subtly different build.

## StarkNet contract tests

The Cairo contract in `contracts/starknet_contract/` is tested with Starknet Foundry
(`snforge`). Tests live in `contracts/starknet_contract/tests/`.

### Run locally

Install the pinned toolchain first (Scarb 2.11.4 and snforge 0.43.1, see the table above), then:

```bash
bash scripts/build-starknet.sh   # compile (optional; the test script also compiles)
bash scripts/test-starknet.sh    # build with --locked, then run snforge test
```

`scripts/test-starknet.sh` stores the Scarb cache in `.cache/scarb` (override with
`SCARB_CACHE_DIR`) and fails fast if `scarb` or `snforge` is missing from `PATH`.

You can also run the suite directly from the contract directory:

```bash
cd contracts/starknet_contract && snforge test
```

### Local devnet (optional)

The snforge tests run in Starknet Foundry's built-in test environment, so the test
suite does not need a running devnet. If you want a local network for manual checks
with `sncast` (for example, declaring or deploying `PayCrypt` and `Wallet`), install
[starknet-devnet](https://github.com/0xSpaceShard/starknet-devnet-rs) and start it on
a local port:

```bash
starknet-devnet --port 5050
```

Point `sncast` at `http://127.0.0.1:5050` with a `[sncast.<profile>]` entry in
`contracts/starknet_contract/snfoundry.toml`. Nothing in CI uses this devnet.

### CI

`.github/workflows/starknet-tests.yml` runs `bash scripts/test-starknet.sh` on every
pull request. It installs the same pinned Scarb and snforge versions and prints them
before running the suite.
