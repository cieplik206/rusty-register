//! Port of `packages/Webkul/RMA/src/Repositories/RMAImageRepository.php`.

use laravel::model::create;
use laravel::storage;

use crate::models::rma::{RMA, RMAImage};
use crate::support::stored_file;

/// One entry of a return form's `images` field: a photo the customer uploaded, or the empty value
/// the photo picker posts alongside.
#[derive(Clone, Debug)]
pub enum ImageField {
    Upload { name: String, contents: Vec<u8> },
    Empty,
}

/// `UploadedFile::hashName()`: forty random characters and the extension the contents read as.
fn hash_name(contents: &[u8]) -> String {
    let hash = laravel::str::random(40);

    match infer::get(contents).map(|kind| kind.extension()) {
        Some(extension) => format!("{hash}.{extension}"),
        None => hash,
    }
}

/// Port of `Webkul\RMA\Repositories\RMAImageRepository::manageImages`: stores each uploaded photo
/// under `rmas/<id>/images` on the private disk with a row pointing at it, then deletes the
/// return's previous photos, rows and files.
pub async fn manage_images(images: Vec<ImageField>, rma: &RMA) -> laravel::Result<()> {
    let previous_image_ids: Vec<u32> = RMAImage::query()
        .filter(RMAImage::rma_id.eq(rma.id))
        .pluck(RMAImage::id)
        .await?;

    let directory = format!("rmas/{}/images", rma.id);
    let disk = storage::disk("private")?;

    for image in images {
        let ImageField::Upload { contents, .. } = image else {
            continue;
        };

        let path = format!("{directory}/{}", hash_name(&contents));
        disk.put(&path, contents).await?;

        create!(RMAImage {
            path: Some(path),
            rma_id: rma.id,
        })
        .await?;
    }

    for image_id in previous_image_ids {
        if let Some(image) = RMAImage::find(image_id).await? {
            stored_file::delete(image.path.as_deref().unwrap_or_default()).await?;

            image.delete().await?;
        }
    }

    Ok(())
}
