//! Port of `Illuminate\Image\Image` and of the GD driver behind `image_manager()`
//! (`Illuminate\Image\Drivers\InterventionDriver` over Intervention Image): an image is its bytes
//! and the transformations waiting to run on them, processed only when its bytes are asked for.

use std::io::Cursor;

use image::codecs::gif::GifEncoder;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat};

use super::exceptions::ImageException;

/// `ImageOutputOptions::DEFAULT_QUALITY`: the quality lossy encoders use unless told otherwise.
pub const DEFAULT_QUALITY: u8 = 70;

/// The types `InterventionDriver::process` accepts; the rest fail as unsupported.
const PROCESSABLE: [&str; 12] = [
    "image/jpeg",
    "image/png",
    "image/bmp",
    "image/gif",
    "image/webp",
    "image/avif",
    "image/x-avif",
    "image/heic",
    "image/x-heic",
    "image/heif",
    "image/jxl",
    "image/x-jxl",
];

/// `Illuminate\Image\Image`: a decoded image a template filter cuts.
#[derive(Debug, Clone)]
pub struct Image {
    contents: Vec<u8>,
    covers: Vec<(u32, u32)>,
    webp: bool,
}

impl Image {
    /// `image_manager()->fromBytes($contents)`: the image of the bytes, which decode only once
    /// the image is processed, so a broken image fails in [`Image::to_bytes`].
    pub fn from_bytes(contents: &[u8]) -> laravel::Result<Self> {
        Ok(Self {
            contents: contents.to_vec(),
            covers: Vec::new(),
            webp: false,
        })
    }

    /// `$image->cover($width, $height)`: the image scaled and cropped to fill exactly the size.
    #[must_use]
    pub fn cover(mut self, width: u32, height: u32) -> Self {
        self.covers.push((width.max(1), height.max(1)));
        self
    }

    /// `$image->toWebp()`: the image encoded as a lossy WebP once processed.
    #[must_use]
    pub fn to_webp(mut self) -> Self {
        self.webp = true;
        self
    }

    /// `$image->toBytes()`: the image processed and encoded, in its own format unless another was
    /// asked for, or its bytes untouched when nothing was asked of it.
    pub fn to_bytes(&self) -> laravel::Result<Vec<u8>> {
        if self.covers.is_empty() && !self.webp {
            return Ok(self.contents.clone());
        }

        Ok(process(&self.contents, &self.covers, self.webp)?)
    }
}

/// `InterventionDriver::process`: decodes the image, runs its covers and encodes it, wrapping a
/// failure as `Image::toBytes` does.
fn process(contents: &[u8], covers: &[(u32, u32)], webp: bool) -> Result<Vec<u8>, ImageException> {
    let mime = crate::support::core::sanitizer::mime_type(contents);

    if !PROCESSABLE.contains(&mime.as_str()) {
        return Err(ImageException(format!("The image format [{mime}] is not supported.")));
    }

    let failed = |reason: &str| ImageException(format!("Failed to process image: {reason}"));

    let format = ImageFormat::from_mime_type(&mime).ok_or_else(|| failed("Unable to decode input"))?;

    let mut image =
        image::load_from_memory_with_format(contents, format).map_err(|_| failed("Unable to decode input"))?;

    for &(width, height) in covers {
        image = image.resize_to_fill(width, height, FilterType::Triangle);
    }

    let format = if webp { ImageFormat::WebP } else { format };

    encode(&image, format).map_err(|error| failed(&error))
}

/// `MediaTypeEncoder` and the format encoders: the image in a format, lossy formats at the default
/// quality.
fn encode(image: &DynamicImage, format: ImageFormat) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();

    match format {
        ImageFormat::WebP => return Ok(lossy_webp(image)),
        ImageFormat::Jpeg => {
            JpegEncoder::new_with_quality(&mut bytes, DEFAULT_QUALITY)
                .encode_image(&image.to_rgb8())
                .map_err(|error| error.to_string())?;
        }
        ImageFormat::Gif => {
            GifEncoder::new(&mut bytes)
                .encode_frame(image::Frame::new(image.to_rgba8()))
                .map_err(|error| error.to_string())?;
        }
        ImageFormat::Png | ImageFormat::Bmp => {
            image
                .write_to(&mut Cursor::new(&mut bytes), format)
                .map_err(|error| error.to_string())?;
        }
        other => return Err(format!("Unable to encode the image as {other:?}")),
    }

    Ok(bytes)
}

/// `WebpEncoder($quality)`: a lossy WebP at the default quality.
fn lossy_webp(image: &DynamicImage) -> Vec<u8> {
    let rgba = image.to_rgba8();

    webp::Encoder::from_rgba(rgba.as_raw(), rgba.width(), rgba.height())
        .encode(f32::from(DEFAULT_QUALITY))
        .to_vec()
}

/// `image_manager()->fromUpload($file)->toWebp()->toBytes()`: an uploaded image re-encoded as a
/// lossy WebP, as Bagisto stores every uploaded image.
pub fn to_webp(contents: &[u8]) -> laravel::Result<Vec<u8>> {
    Image::from_bytes(contents)?.to_webp().to_bytes()
}
