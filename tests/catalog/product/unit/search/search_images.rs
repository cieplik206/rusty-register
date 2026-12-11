//! Port of `packages/Webkul/Product/tests/Unit/Search/SearchImagesTest.php`.
//!
//! The PHP test of an undeletable day swaps the default disk for a Flysystem adapter that refuses
//! to delete directories (`UndeletableDirectoriesAdapter`) and spies on the `Log` facade. Here the
//! default disk is a local disk whose upload folder is made read-only, so its day folders can't be
//! deleted; the framework has no log fake, so the logged error is not checked. The schedule is read
//! from `schedule:list --json`.

use std::path::PathBuf;

use app::product::search::SEARCH_IMAGES_DIRECTORY;
use app::support::php;
use laravel::config::filesystems::LocalDisk;
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};
use serde_json::Value;

/// `searchImageOn($day, $name)`: an image search upload stored in the folder of the day.
async fn search_image_on(day: &str, name: &str) -> laravel::Result<String> {
    let path = format!("{SEARCH_IMAGES_DIRECTORY}/{day}/{name}");

    storage::put(&path, "image").await?;

    Ok(path)
}

/// `now()->subDays($days)->toDateString()`.
fn days_ago(days: i64) -> String {
    php::now().minus(days.days()).format("%Y-%m-%d")
}

/// `beforeEach`: the default disk faked and the time frozen.
fn set_up(app: &Application) -> laravel::Result<storage::FakeDisk> {
    let disk = storage::fake(&app.config().filesystems.default)?;

    app.freeze_time();

    Ok(disk)
}

/// The root of the local disk the undeletable-day test stores its uploads on.
struct UndeletableRoot(PathBuf);

/// An application whose default disk (`config('filesystems.default')`) is a local disk in a
/// directory of its own, the
/// `UndeletableDirectoriesAdapter` of the PHP test once its upload folder is made read-only.
fn app_with_local_disk_of_its_own() -> Application {
    let root = std::env::temp_dir().join(format!(
        "search-images-prune-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos())
    ));
    let disk_root = root.clone();

    app::testing::configure()
        .with_config(move |config, _| {
            let default = config.filesystems.default.clone();
            config.filesystems.add_disk(default, LocalDisk::new(disk_root));
        })
        .with_services(move |app| {
            app.instance(UndeletableRoot(root));
        })
        .create()
}

/// `it('should leave a folder that is not a day of uploads alone')`.
async fn assert_folder_left_alone(app: &Application, folder: &str) -> laravel::Result<()> {
    let _disk = set_up(app)?;

    let kept = format!("{SEARCH_IMAGES_DIRECTORY}/{folder}/notes.txt");

    storage::put(&kept, "kept").await?;

    app.command("search-images:prune").await.assert_successful();

    assert!(storage::exists(&kept).await?);

    Ok(())
}

// Pruning

#[laravel::test]
async fn should_delete_the_image_search_uploads_of_every_day_before_today_keeping_today(
    app: Application,
) -> laravel::Result<()> {
    let _disk = set_up(&app)?;

    let older = search_image_on(&days_ago(2), "shoe.png").await?;

    let yesterday = search_image_on(&days_ago(1), "shoe.png").await?;

    let today = search_image_on(&days_ago(0), "shoe.png").await?;

    app.command("search-images:prune").await.assert_successful();

    assert!(!storage::exists(&older).await?);
    assert!(!storage::exists(&yesterday).await?);
    assert!(storage::exists(&today).await?);

    Ok(())
}

#[laravel::test]
async fn should_delete_the_folder_image_search_uploads_were_kept_in_before_they_were_filed_by_day(
    app: Application,
) -> laravel::Result<()> {
    let _disk = set_up(&app)?;

    storage::put("product-search/old-search.png", "image").await?;

    app.command("search-images:prune").await.assert_successful();

    assert!(!storage::directory_exists("product-search").await?);

    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_leave_a_folder_that_is_not_a_day_of_uploads_alone__dataset_folder_of_another_name(
    app: Application,
) -> laravel::Result<()> {
    assert_folder_left_alone(&app, "keep").await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_leave_a_folder_that_is_not_a_day_of_uploads_alone__dataset_folder_named_after_a_past_day_with_more_after_it(
    app: Application,
) -> laravel::Result<()> {
    assert_folder_left_alone(&app, &format!("{}-backup", days_ago(1))).await
}

#[laravel::test]
async fn should_prune_nothing_when_no_image_search_was_ever_made(app: Application) -> laravel::Result<()> {
    let _disk = set_up(&app)?;

    app.command("search-images:prune").await.assert_successful();

    let directories: Vec<String> = storage::directories(SEARCH_IMAGES_DIRECTORY)?.try_collect().await?;
    assert_eq!(directories, Vec::<String>::new());

    Ok(())
}

#[laravel::test(app = app_with_local_disk_of_its_own)]
async fn should_fail_naming_the_folder_in_its_output_and_in_the_log_when_a_day_of_uploads_cannot_be_deleted(
    app: Application,
) -> laravel::Result<()> {
    app.freeze_time();
    let root = app.resolve::<UndeletableRoot>().await.0.clone();

    let yesterday = search_image_on(&days_ago(1), "shoe.png").await?;
    let folder = yesterday.rsplit_once('/').map_or("", |(folder, _)| folder).to_owned();

    // The upload folder and the day's own folder, so neither the day nor the files in it go.
    let uploads = root.join(SEARCH_IMAGES_DIRECTORY);
    let day = root.join(&folder);
    set_read_only(&uploads, true)?;
    set_read_only(&day, true)?;

    let result = app.command("search-images:prune").await;
    let exists = storage::exists(&yesterday).await;

    set_read_only(&day, false)?;
    set_read_only(&uploads, false)?;
    let _ = std::fs::remove_dir_all(&root);

    let output = format!("{}{}", result.output(), result.error_output());
    assert!(output.contains(&folder), "{output}");
    result.assert_failed();
    assert!(exists?);

    Ok(())
}

/// Makes a directory read-only, so nothing in it can be deleted, or writable again.
///
/// Permissions do not hold root back, so for a process that can still write into the directory
/// (the cloud sessions run as root) it is also marked immutable, which binds root too.
fn set_read_only(directory: &std::path::Path, read_only: bool) -> laravel::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    let failed = |error: std::io::Error| laravel::Error::msg(format!("{}: {error}", directory.display()));

    if !read_only {
        set_immutable(directory, false);
    }

    let mode = if read_only { 0o555 } else { 0o755 };
    std::fs::set_permissions(directory, std::fs::Permissions::from_mode(mode)).map_err(failed)?;

    let probe = directory.join(".write-probe");
    if read_only && std::fs::write(&probe, b"").is_ok() {
        std::fs::remove_file(&probe).map_err(failed)?;

        if !set_immutable(directory, true) {
            return Err(laravel::Error::msg(format!(
                "{}: cannot be made undeletable for this user",
                directory.display()
            )));
        }
    }

    Ok(())
}

/// `chattr +i` or `-i`: whether the flag changed.
fn set_immutable(directory: &std::path::Path, immutable: bool) -> bool {
    std::process::Command::new("chattr")
        .arg(if immutable { "+i" } else { "-i" })
        .arg(directory)
        .output()
        .is_ok_and(|output| output.status.success())
}

// Schedule

#[laravel::test]
async fn should_prune_the_image_search_uploads_every_day_shortly_after_midnight(
    app: Application,
) -> laravel::Result<()> {
    let _disk = set_up(&app)?;

    let result = app.command("schedule:list --json").await;
    let schedule: Value = serde_json::from_str(result.output()).unwrap_or(Value::Null);

    let event = schedule.as_array().and_then(|tasks| {
        tasks.iter().find(|task| {
            task["command"]
                .as_str()
                .is_some_and(|command| command.contains("search-images:prune"))
        })
    });

    let event = event.expect("search-images:prune is scheduled");
    assert_eq!(event["expression"], "5 0 * * *");

    Ok(())
}
