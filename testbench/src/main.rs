use std::process::ExitCode;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// The worker threads' stack: an unoptimized build's request futures (a cart add through a
/// product type's preparation) outgrow the default 2 MiB.
const WORKER_STACK_BYTES: &str = "8388608";

fn main() -> ExitCode {
    if std::env::var_os("RUST_MIN_STACK").is_none() {
        // SAFETY: nothing else runs yet; the runtime and its threads start in `run()`.
        unsafe { std::env::set_var("RUST_MIN_STACK", WORKER_STACK_BYTES) };
    }

    app::configure().run()
}
