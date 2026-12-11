//! Bagisto's `config/filesystems.php`: `public` is the default disk, `local` is the whole
//! `storage/app` directory, `private` its `private` subdirectory, and `r2` a Cloudflare R2 bucket.

use laravel::config::filesystems::{Filesystems, LocalDisk, S3Credentials, S3Disk};
use laravel::config::{self, Env};

#[config::section]
fn filesystems(env: &Env) -> Filesystems {
    let mut filesystems = Filesystems::from_env(env);

    filesystems.default = env.get("FILESYSTEM_DISK").unwrap_or_else(|| "public".into());
    filesystems.add_disk("local", LocalDisk::new("storage/app").mount("/storage/private/local"));
    filesystems.add_disk("private", LocalDisk::new("storage/app/private"));
    filesystems.add_disk("r2", r2(env));

    filesystems
}

fn r2(env: &Env) -> S3Disk {
    let mut disk = S3Disk::new(
        env.get::<String>("R2_BUCKET").unwrap_or_default(),
        env.get::<String>("R2_DEFAULT_REGION").unwrap_or_else(|| "auto".into()),
    );
    disk.endpoint = env.get("R2_ENDPOINT");
    disk.public_url = env.get("R2_URL");
    disk.path_style = env.get("R2_USE_PATH_STYLE_ENDPOINT").unwrap_or(true);
    if let (Some(access_key), Some(secret_key)) = (env.get("R2_ACCESS_KEY_ID"), env.get("R2_SECRET_ACCESS_KEY")) {
        disk.credentials = Some(S3Credentials {
            access_key,
            secret_key,
            session_token: None,
        });
    }
    disk
}
