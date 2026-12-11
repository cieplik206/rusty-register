//! Port of `packages/Webkul/Product/src/Models/ProductImage.php`.

use laravel::model::model;

#[model]
pub struct ProductImage {
    pub id: u32,
    pub r#type: Option<String>,
    pub path: String,
    pub product_id: u32,
    #[default]
    pub position: u32,
}

impl ProductImage {
    /// `$image->file_name`: the stored file's name without its directory and extension.
    pub fn file_name(&self) -> String {
        file_stem(&self.path)
    }
}

/// `pathinfo($path, PATHINFO_FILENAME)`.
pub(crate) fn file_stem(path: &str) -> String {
    let base = path.rsplit('/').next().unwrap_or_default();

    match base.rfind('.') {
        Some(dot) => base[..dot].to_owned(),
        None => base.to_owned(),
    }
}
