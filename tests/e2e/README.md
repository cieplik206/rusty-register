# End-to-end suites (Playwright)

These are Bagisto 2.5.1's own Playwright suites (`packages/Webkul/{Admin,Shop,Installer}/tests/e2e-pw` → `admin/`, `shop/`, `installer/`; `tests/e2e-pw/helpers` → `helpers/`). They are © Webkul Software Pvt. Ltd., MIT licensed — see `LICENSE-BAGISTO.md` at the repository root.

The changes from the release:

- `*/tsconfig.json`: the `@shared/*` alias points at `../helpers/*` (the helpers moved with the suites).
- `helpers/paths.ts`: the application root is set with `E2E_APP_ROOT` (or found by `Cargo.toml`); the saved admin login state lives in `E2E_STATE_DIR` when set.
- `*/playwright.lean.config.ts`: the configuration the runner uses, with an output directory per shard and an optional Chromium binary (`E2E_CHROMIUM`).

## Running

The suites run against the `testbench` application, which installs the package the way an application does: a Cargo dependency, the service provider, and `rusty-register:publish`. The core ships no payment method, so the testbench also installs the test manual methods of `tests/fixtures/addons/test-payments` (`cashondelivery`, `moneytransfer`) that the checkout and order scenarios pay with. The payment plugins test their own methods and settings screens.

```bash
tools/services.sh start                 # PostgreSQL 19 with ICU pl-PL, in Docker
cd tests/e2e && npm ci && cd ../..
tools/e2e/e2e.sh admin                  # fresh database, server and the whole suite
tools/e2e/e2e.sh shop -- --grep "@cart"
E2E_PARALLEL=3 tools/e2e/e2e-sharded.sh shop   # ten shards, three at a time
```

`tools/e2e/e2e.sh` builds `target/e2e/testbench`, prepares an application directory under `storage/e2e/apps/` (`.env` from `.env.example`, the package's files published into it, a new `APP_KEY`), creates the `rusty_register_e2e` database, migrates and seeds it with the installer data and the demo catalogue (admin `admin@example.com` / `admin123`), serves the application on port 8202 and runs the suite with `APP_URL` pointing at it. Playwright's JSON report goes to `storage/e2e/results/<suite>.json`; the sharded runner also writes a merged `<suite>.md` summary there.

To run a suite against an application you started yourself, export `APP_URL` and `E2E_APP_ROOT` and use `npm run test:admin` (or `test:shop`, `test:installer`).
