# Notices

Rusty Register is an independent Rust port of [Bagisto](https://bagisto.com) 2.5.1. It is not affiliated with or endorsed by Webkul Software.

## Bagisto

The storefront, the admin panel, the database migrations, the installer data, the views (converted from Blade), the translations, the theme sources and built assets under `resources/themes` and `public/themes`, the data transfer samples and the Playwright suites under `tests/e2e` are derived from Bagisto 2.5.1, © 2010–2025 Webkul Software, MIT licensed. See `LICENSE-BAGISTO.md`.

The built theme assets bundle third-party JavaScript and CSS (among them Vue, Chart.js, Vue Cal and SortableJS) under their own licenses, whose notices are kept in the bundles.

## Laravel for Rust application skeleton

Parts of the package's configuration and test setup follow the Laravel for Rust application skeleton, © Laravel Holdings Inc., MIT licensed. See `LICENSE-LARAVEL.md`.

## The admin panel's build

`public/themes/admin/panel` is the admin panel built from `resources/js` and `resources/css` by Vite. It bundles these npm packages, whose license notices are kept in the bundles:

- Vue, Inertia (`@inertiajs/vue3`), vee-validate (with `@vee-validate/rules` and `@vee-validate/i18n`), Chart.js, flatpickr, axios, Laravel Echo, Pusher (`pusher-js`), mitt, vue-cal and vuedraggable (SortableJS): MIT.
- TinyMCE 6.6.2, under `public/themes/admin/panel/tinymce`: MIT, see `public/themes/admin/panel/tinymce/license.txt`.

`package-lock.json` lists every package with its license.

## Fonts

`public/fonts` holds the Hind, Noto Sans Bengali, Noto Sans JP, Noto Sans SC and Noto Sans Sinhala fonts that Bagisto ships for PDF invoices, under the SIL Open Font License 1.1. `public/fonts/OFL.txt` has the license's full text and each font's copyright notice:

- Hind: © 2014 Indian Type Foundry.
- Noto Sans Bengali and Noto Sans Sinhala: © 2022 The Noto Project Authors.
- Noto Sans JP and Noto Sans SC: © 2014-2021 Adobe, with Reserved Font Name 'Source'.

`rusty-register:publish` copies `OFL.txt` into the application's `public/fonts` with the fonts. The crates.io package leaves out Noto Sans JP and Noto Sans SC (30 MB): an application that prints Japanese or Simplified Chinese invoices copies `NotoSansJP-{Regular,Bold}.ttf` and `NotoSansSC-{Regular,Bold}.ttf` from this repository (or from Google Fonts) into its `public/fonts`. Without them, those invoices are rendered with the fonts laravel-pdf bundles, which have no CJK glyphs.

PDFs are rendered by the [laravel-pdf](https://crates.io/crates/laravel-pdf) crate (MIT), a dependency, whose `dejavu` feature bundles the DejaVu Sans fonts under their own license.
