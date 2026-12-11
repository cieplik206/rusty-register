//! The events content pages are announced with (`cms.page.*`).

use laravel::event::Event;

use crate::models::cms::Page;

/// `cms.page.create.after`: a content page was created with its translations.
#[derive(Event)]
pub struct PageCreated {
    pub page: Page,
}

/// `cms.page.update.before`: a content page is about to be updated.
#[derive(Event)]
pub struct PageUpdating {
    pub page_id: u32,
}

/// `cms.page.update.after`: a content page was saved with its translations.
#[derive(Event)]
pub struct PageUpdated {
    pub page: Page,
}

/// `cms.page.delete.before`: a content page is about to be deleted.
#[derive(Event)]
pub struct PageDeleting {
    pub page_id: u32,
}
