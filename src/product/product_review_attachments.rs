//! Port of `packages/Webkul/Product/src/Repositories/ProductReviewAttachmentRepository.php`.

use laravel::model::create;
use laravel::storage;
use laravel::validation::InvalidInput;

use crate::models::product::{ProductReview, ProductReviewAttachment};
use crate::support::core::sanitizer::Sanitizer;
use crate::support::translator::trans;

/// An uploaded review attachment: the name and content type the client gave, and its bytes.
#[derive(Clone, Debug)]
pub struct ReviewAttachmentFile {
    pub client_name: String,
    pub mime_type: String,
    pub contents: Vec<u8>,
}

impl ReviewAttachmentFile {
    /// `UploadedFile::hashName()`: a random 40-character name with the extension of its type.
    fn hash_name(&self) -> String {
        let hash = laravel::str::random(40);

        match guess_extension(&self.mime_type) {
            Some(extension) => format!("{hash}.{extension}"),
            None => hash,
        }
    }
}

/// Port of `Webkul\Product\Repositories\ProductReviewAttachmentRepository::upload`: stores every
/// attachment under `reviews/{id}` and records them only once all are readable; an SVG that
/// cannot be sanitized deletes what was stored and fails with an `InvalidInput` on `attachments`.
pub async fn upload(attachments: Vec<ReviewAttachmentFile>, review: &ProductReview) -> laravel::Result<()> {
    let mut sanitizer = Sanitizer::new();
    let mut recorded: Vec<(String, String, Option<String>)> = Vec::new();

    for attachment in attachments {
        let path = format!("reviews/{}/{}", review.id, attachment.hash_name());

        storage::put(&path, attachment.contents).await?;

        if !sanitizer.sanitize_svg(&path, &attachment.mime_type).await? {
            for (path, ..) in &recorded {
                storage::delete(path).await?;
            }

            let mut errors = InvalidInput::new();
            errors.add("attachments", trans("core::app.errors.invalid-svg", &[]));

            return Err(errors.into());
        }

        let mut file_type = attachment.mime_type.splitn(2, '/');
        let r#type = file_type.next().unwrap_or_default().to_owned();
        let mime_type = file_type.next().map(str::to_owned);

        recorded.push((path, r#type, mime_type));
    }

    for (path, r#type, mime_type) in recorded {
        create!(ProductReviewAttachment {
            path,
            review_id: review.id,
            r#type,
            mime_type,
        })
        .await?;
    }

    Ok(())
}

/// The first extension Symfony's `MimeTypes` lists for the types a review attachment takes.
pub(crate) fn guess_extension(mime_type: &str) -> Option<&'static str> {
    Some(match mime_type {
        "image/jpeg" | "image/pjpeg" => "jpg",
        "image/png" => "png",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/bmp" => "bmp",
        "image/svg" | "image/svg+xml" => "svg",
        "image/tiff" => "tif",
        "image/avif" => "avif",
        "video/mp4" => "mp4",
        "video/webm" => "webm",
        "video/ogg" => "ogv",
        "video/quicktime" => "mov",
        "video/x-msvideo" => "avi",
        "video/mpeg" => "mpeg",
        _ => return None,
    })
}
