//! Port of `Webkul\Admin\Http\Controllers\HelpController`.

use laravel::inertia::Page;

/// `admin.help.index`: the help and resources page.
pub async fn index() -> Page {
    crate::admin_ui::page("admin.help.index", ())
}
