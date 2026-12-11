# rusty-register-rma

The return requests (RMA) of [Rusty Register](https://github.com/cieplik206/rusty-register), an independent Rust port of [Bagisto](https://bagisto.com): the models of return requests, their statuses and events, and the rules and queries that need only the database and the application clock. What reads the store's configuration, translations or disks stays in `rusty-register`, which passes those values in.

Most applications don't depend on this crate directly: `rusty-register` re-exports it as `rusty_register::rma` and `rusty_register::models::rma`.

Rusty Register is not affiliated with or endorsed by Webkul Software. This crate derives from Bagisto's `Webkul\RMA` package (MIT, `LICENSE-BAGISTO.md`) and is itself MIT licensed (`LICENSE`).
