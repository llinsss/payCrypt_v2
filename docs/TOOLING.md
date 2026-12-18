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

# Frontend bundle budget

The Vite frontend is checked against a size budget on every PR that touches
frontend sources (`.github/workflows/frontend-bundle-size.yml`). The job runs
`npm run build` followed by `npm run check:bundle` (`scripts/check-bundle-size.js`)
and fails if any budget is exceeded.

| Check                         | Budget             | Measured as                                  |
|-------------------------------|--------------------|----------------------------------------------|
| Initial JS                    | < 250 KB gzipped   | Entry chunk + chunks preloaded by `dist/index.html` |
| Total JS                      | < 500 KB gzipped   | Sum of every emitted `.js` file              |
| Per-chunk (`vendor-*`, `index`) | See `BUNDLE_BUDGET` | Raw bytes, before gzip                     |

The budgets live in `scripts/check-bundle-size.js` (`GZIP_BUDGET` and
`BUNDLE_BUDGET`). Change them there, in the same PR that justifies the change.

Run locally after a build:

```bash
npm run build:analyze   # build + budget check
```

## Code-splitting strategy

- **Route-level lazy chunks.** Every page view in `src/App.tsx` is loaded with
  `React.lazy`. Dashboard (`components/Dashboard/UserDashboard`), Auth
  (`components/Auth/AuthPage`) and the Admin views (`components/Admin/*`) each
  emit their own chunk, so non-admin users never download the admin code.
  New route views should follow the same pattern.
- **Vendor chunks.** `vite.config.ts` (`manualChunks`) splits stable and
  heavy libraries into `vendor-*` chunks: React, router, charts, QR, forms,
  Stellar SDK, date utilities, and toast UI. Pages that need a heavy library
  (e.g. recharts, Stellar SDK) pull in its chunk only when visited.
- **Eagerly loaded code** is limited to the app shell (`index`), layout
  components, and the vendor chunks above. Keep new code out of the shell
  unless it is needed on every page.

When the initial JS budget fails, the first fix is usually to lazy-load a
route or move a heavy import behind a dynamic `import()`, not to raise the budget.
