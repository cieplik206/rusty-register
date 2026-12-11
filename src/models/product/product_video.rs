//! Port of `packages/Webkul/Product/src/Models/ProductVideo.php`.

use laravel::model::model;

#[model]
pub struct ProductVideo {
    pub id: u32,
    pub product_id: u32,
    pub r#type: Option<String>,
    pub path: String,
    #[default]
    pub position: u32,
}

impl ProductVideo {
    /// `$video->file_name`: the stored file's name without its directory and extension.
    pub fn file_name(&self) -> String {
        super::product_image::file_stem(&self.path)
    }
}
