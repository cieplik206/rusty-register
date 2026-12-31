# Rusty Register

Rusty Register is an independent Rust port of [Bagisto](https://bagisto.com) 2.5.1, packaged for [Laravel for Rust](https://laravel.com/rust/docs) applications. Installing it gives an application Bagisto's storefront, its admin panel, the installer, the database schema and the seeders, the storefront's JSON endpoints, the payment method registry, the data transfer importers and the scheduled jobs. Payment methods are separate plugins: see [docs/payment-plugins.md](docs/payment-plugins.md).

- **Database:** PostgreSQL only. The test suites are verified on PostgreSQL 19 with ICU `pl-PL` as the cluster's default collation.
- **Framework:** `laravel-rust` 0.7, Rust 1.99 or later.
- **Admin panel:** the MiniJinja views converted from Bagisto's Blade templates.

## Installation

Create an application with the Laravel CLI and pick Rust:

```shell
laravel new shop --rust
cd shop
```

### 1. Add the package

```shell
cargo add rusty-register
# or the development version:
cargo add rusty-register --git https://github.com/cieplik206/rusty-register
# or, next to a local checkout:
cargo add rusty-register --path ../rusty-register
```

### 2. Register the provider and the seeders

Packages can't add seeders, so the application discovers the package's own next to its provider, in `src/app.rs`:

```rust
use rusty_register::RustyRegisterServiceProvider;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_providers(|providers| {
            providers.add(RustyRegisterServiceProvider);
        })
        .with_seeders(|seeders, _| {
            seeders.discover("rusty_register");
        })
        // …the rest of the application's configuration
}
```

The provider registers the storefront and admin routes, the migrations, the console commands (`bagisto:install`, `bagisto:seed`, `indexer:index`, `rusty-register:publish`, …), the schedule, the event listeners, the view helpers, the error pages and Bagisto's middleware.

The package's seeder is named `bagisto` and isn't the default, so the application's own `database` seeder stays the default one: `laravel db:seed` runs the application's, `laravel db:seed bagisto` seeds the store as `bagisto:install --no-interaction` does.

### 3. Give the server threads a larger stack

An unoptimised build's request futures outgrow Tokio's default 2 MiB worker stack. Set it in `src/main.rs` before the application runs:

```rust
fn main() -> ExitCode {
    if std::env::var_os("RUST_MIN_STACK").is_none() {
        // SAFETY: nothing else runs yet; the runtime and its threads start in `run()`.
        unsafe { std::env::set_var("RUST_MIN_STACK", "8388608") };
    }

    app::configure().run()
}
```

The package's own test suite needs 16 MiB per test thread; `.cargo/config.toml` sets `RUST_MIN_STACK` for it.

### 4. Hand `/` to the storefront and add the panel's broadcast channel

The storefront answers at `/` and resolves every other unmatched web URL to a product or a category page through its own fallback route. The starter's `src/routes/web.rs` registers a welcome page at `/` and a fallback that answers 404, so both have to go: an application with both `/` routes refuses to start (`GET / is registered twice`), and the starter's fallback, registered after the package's, would answer 404 for every product and category URL. Leave the application's web routes empty, and remove the `welcome` import:

```rust
use laravel::prelude::*;

pub fn routes(_route: &mut Router) {}
```

`POST /broadcasting/auth` is a single route that the application registers with `.channels(routes::channels::routes)`, so Rusty Register adds no route of its own: it gives the application its channels instead. Add them to the application's in `src/routes/channels.rs`, which keeps the application's channels and adds the panel's private `admin.notifications` channel, which only a signed-in admin may join:

```rust
use laravel::broadcast::Channels;

pub fn routes(channel: &mut Channels) {
    channel.private("example-channel", async || true);

    rusty_register::channels(channel);
}
```

An application without a `channels` file registers them itself: `routing.channels(rusty_register::channels)`.

The rest of the starter can stay. Its `User` model and session guard, its `/api/version` and `/up` routes, its default seeder and its own migrations for the `users`, `sessions`, `cache` and `jobs` tables are kept: Rusty Register's migrations skip a framework table the application has already created.

### 5. Publish the views, translations and assets

The storefront and the panel render their views, read their translations and configuration data and serve their built themes from the application's directory, as Bagisto does after `vendor:publish`:

```shell
laravel rusty-register:publish
```

This copies `resources/views`, `resources/lang`, `resources/data`, `public/themes`, `public/fonts` and the data transfer samples under `storage/app/public` into the application. Files the application already has are kept, so customised views survive an update; `--force` overwrites them. Deploy these directories with the application.

### 6. Configure the database and install

Point `DATABASE_URL` in `.env` at an empty PostgreSQL database, then run the installer, which migrates, seeds the store, creates the first administrator and builds the indices:

```shell
laravel bagisto:install
# unattended, with the demo catalogue:
laravel bagisto:install --no-interaction --demo-samples
```

The installer's demo catalogue is read from the package's directory, so install with demo samples where the package's source is available. The crates.io package leaves the demo catalogue out (crates.io caps a crate at 10 MB), so `--demo-samples` needs the package from its git repository or a local checkout.

### 7. Run the application and its queue worker

Bagisto keeps its product indices up to date in queued jobs: saving a product queues the jobs that build its price and inventory indices, and until they run, the storefront and the panel's order form treat the product as unavailable (its add to cart button stays disabled). With the starter's `QUEUE_CONNECTION=database`, run a worker next to the server:

```shell
laravel serve
# in a second terminal:
laravel queue:work --queue=default,media,broadcastable
```

`media` converts product photos and `broadcastable` carries the panel's notifications. A plain `queue:work` takes only `default` and leaves both waiting. `laravel dev` starts the server and a worker together. On a server, run `queue:work` as a service next to the application (see the framework's deployment guide).

For a quick local try without a worker, run queued jobs in the request instead, in `.env`:

```ini
QUEUE_CONNECTION=sync
```

Either way, the storefront answers at `/` and the admin panel at `/admin` (`APP_ADMIN_URL`).

### 8. Install the payment methods

The package ships no payment method: checkout and the panel's order form offer the methods of the payment plugins the application installs (cash on delivery, money transfer, PayPal, Stripe and others), each added as a dependency with its service provider registered like `RustyRegisterServiceProvider`. [docs/payment-plugins.md](docs/payment-plugins.md) lists them, explains how to upgrade a shop that used the built-in methods and how to write a payment plugin.

## Configuration

Bagisto's settings from `config/app.php` come from the environment: `APP_ADMIN_URL`, `APP_CHANNEL`, `APP_CURRENCY`, `APP_TIMEZONE`, `APP_LOCALE` and `APP_DEFAULT_COUNTRY`. Everything else is configured in the admin panel, as in Bagisto. `.env.example` lists the variables the package reads.

## Development

```shell
tools/services.sh start          # PostgreSQL 19 with ICU pl-PL, in Docker
cargo test --workspace           # the backend suites, the RMA module and the unit tests
cd tests/e2e && npm ci && cd ../..
tools/e2e/e2e-sharded.sh shop    # Playwright: shop, admin or installer
node --test tools/e2e/test/report.test.mjs   # the Playwright report's verdicts and exit codes
tools/e2e/test/database-guard.sh             # the runner refuses databases it didn't name
tools/starter/check.sh           # install into a fresh starter by this README, place an order
```

`testbench/` is a minimal application that installs the package the way an application does. The Playwright suites run against it; see `tests/e2e/README.md`. A Playwright run passes only when every test passed exactly once: a skipped, flaky or retried test fails it. The runner drops and recreates only `rusty_register_e2e` and its per-shard copies `rusty_register_e2e_<suite>_s<i>`.

`tools/starter/check.sh` takes the Laravel for Rust starter that `laravel new --rust` downloads (or, with `STARTER_GENERATED=1`, one you generated into the directory it's given), applies the installation steps above, installs the store into the `rusty_register_starter` database and places an order in the panel with a queue worker running.

The default mode requires a new or empty directory. To keep the results of an earlier run, pass a fresh path, e.g. `tools/starter/check.sh storage/starter/second-shop`. Use `STARTER_GENERATED=1` only with a disposable starter: this mode edits its configuration and routes in place.

CI runs every backend suite, the three Playwright suites, the runner scripts' tests and the starter installation on PostgreSQL.

## Licenses

Rusty Register is MIT licensed (`LICENSE`). It derives from Bagisto (MIT, `LICENSE-BAGISTO.md`) and the Laravel for Rust application skeleton (MIT, `LICENSE-LARAVEL.md`), and is not affiliated with or endorsed by Webkul Software. `NOTICE.md` lists the third-party code, assets and fonts and their licenses.

## Catalogue images

Product uploads and imports keep the source bytes. Once the catalogue transaction commits,
the `media` queue builds WebP conversions with Spatie Media Library. Use a persistent public
storage disk shared by the web processes and workers. Install ImageMagick 7 with WebP support
on every machine that runs conversions, including synchronous writes and the catalogue backfill.
The `magick` executable must be on the process PATH. With the database queue, run:

```sh
laravel migrate --force
laravel queue:work database --queue=media
```

Set `QUEUE_CONNECTION=database` in the application and supervise the worker in addition to
workers for other queues. With the sync driver, conversions run during the write. A pending
product photo displays a placeholder. Visiting a storefront page or an old image URL never
schedules or renders a conversion.

### Upgrading an existing catalogue

1. Back up PostgreSQL and public storage together. Apply the migrations and publish the
   package resources. Merge the changed shop views into any existing published copies.
2. Run `laravel media:prepare-assets` to prepare existing banners, category images and swatches.
3. Run `laravel media:convert` for the catalogue. It checks files in ascending product-image ID
   order, reuses existing conversions and restores missing files. For a bounded run use
   `laravel media:convert --after 0 --limit 100`. Continue from the last ID printed.
   On failure the command identifies the affected image and resume cursor. Restore a missing
   source from the backup and rerun. Successful batches invalidate cached storefront HTML.
4. Keep the existing source paths. Spatie also stores a byte-identical source for regeneration
   plus the distinct conversions under `catalog-media/`. Budget disk space for both copies.
   IDs, product associations, gallery order and translated alt text are retained.

### Theme sizes

`resources/data/config/product-media.json` supplies the defaults. Override individual roles in
`resources/data/config/themes.json` under `shop.<theme>.customize.media.recipes`, for example:

```json
{
  "tile": { "fit": "crop", "box_ratio": [4, 5], "widths": [240, 480], "quality": 70 }
}
```

The standard roles are `thumb` (128, 224), `tile` (320, 640) and `gallery` (560, 1120).
Widths are pixels. `crop` fills the box and `contain` preserves the full image inside it.
Small sources are never enlarged. The browser receives the actual output widths in
`srcset`. The admin thumbnail is independently configurable at `admin_media.recipes.admin_thumb`
in the same themes file. Identical recipes share a file across themes. Restart the
application and workers after editing recipes, then rerun the two preparation commands
before switching the channel to the new theme. Old conversions are retained.

Custom image-cache filters for banners and other assets are prepared by the write path.
An extension that stores its own files can call
`rusty_register::image_cache::controller::prepare(path).await?` after writing the source.
A request for an unprepared custom filter returns 404.
