//! `product_image()` in templates. Its urls come from the image cache, which is read
//! asynchronously, so a handler works them out for the products it renders
//! ([`with_base_image`], [`with_gallery_images`]) and the template reads them back.

use std::sync::Arc;

use minijinja::value::{Object, Value, from_args};
use minijinja::{Error, ErrorKind, State};

use crate::models::product::Product;
use crate::product::helpers::product_image;

const BASE_IMAGE_KEY: &str = "__product_base_image";
const GALLERY_IMAGES_KEY: &str = "__product_gallery_images";
const VIDEOS_KEY: &str = "__product_videos";

/// The view variable holding what `getPlaceholderUrl($template)` answers, by template.
pub const PLACEHOLDER_URLS: &str = "__product_image_placeholder_urls";

/// The view variable for [`PLACEHOLDER_URLS`]: the placeholder url of each template.
pub async fn placeholder_urls(templates: &[&str]) -> laravel::Result<serde_json::Value> {
    let mut urls = serde_json::Map::new();

    for template in templates {
        urls.insert(
            (*template).to_owned(),
            product_image::get_placeholder_url(template).await?.into(),
        );
    }

    Ok(serde_json::Value::Object(urls))
}

/// The product as a view reads it, with what `getProductBaseImage($product)` answers.
pub async fn with_base_image(product: &Product, mut data: serde_json::Value) -> laravel::Result<serde_json::Value> {
    data[BASE_IMAGE_KEY] = serde_json::Value::Object(product_image::get_product_base_image(product).await?);

    Ok(data)
}

/// The product as a view reads it, with what `getGalleryImages($product)` answers.
pub async fn with_gallery_images(product: &Product, mut data: serde_json::Value) -> laravel::Result<serde_json::Value> {
    data[GALLERY_IMAGES_KEY] = serde_json::to_value(product_image::get_gallery_images(Some(product)).await?)?;

    Ok(data)
}

/// The product as a view reads it, with what `product_video()->getVideos($product)` answers.
pub async fn with_videos(product: &Product, mut data: serde_json::Value) -> laravel::Result<serde_json::Value> {
    data[VIDEOS_KEY] = serde_json::to_value(crate::product::product_video::get_videos(Some(product)).await?)?;

    Ok(data)
}

pub fn product_video() -> Value {
    Value::from_object(ProductVideoObject)
}

/// `product_video()` in templates.
#[derive(Debug)]
pub struct ProductVideoObject;

impl Object for ProductVideoObject {
    fn call_method(self: &Arc<Self>, _state: &State<'_, '_>, method: &str, args: &[Value]) -> Result<Value, Error> {
        match method {
            "getVideos" => {}
            "getAllowedExtensions" => {
                from_args::<()>(args)?;

                return Ok(Value::from(crate::product::product_video::allowed_extensions()));
            }
            "getAllowedMimeTypes" => {
                from_args::<()>(args)?;

                return Ok(Value::from(crate::product::product_video::allowed_mime_types()));
            }
            _ => {
                return Err(Error::new(
                    ErrorKind::UnknownMethod,
                    format!("product_video()->{method}() is not ported yet"),
                ));
            }
        }

        let (product,): (Value,) = from_args(args)?;

        if product.is_none() || product.is_undefined() {
            return Ok(Value::from(Vec::<Value>::new()));
        }

        product
            .get_attr(VIDEOS_KEY)
            .ok()
            .filter(|value| !value.is_undefined())
            .ok_or_else(|| {
                Error::new(
                    ErrorKind::InvalidOperation,
                    "product_video()->getVideos() needs the videos worked out before rendering (views::product_image)",
                )
            })
    }
}

pub fn product_image() -> Value {
    Value::from_object(ProductImageObject)
}

#[derive(Debug)]
pub struct ProductImageObject;

impl Object for ProductImageObject {
    fn call_method(self: &Arc<Self>, state: &State<'_, '_>, method: &str, args: &[Value]) -> Result<Value, Error> {
        if method == "getPlaceholderUrl" {
            let (template,): (&str,) = from_args(args)?;

            return state
                .lookup(PLACEHOLDER_URLS)
                .and_then(|urls| urls.get_attr(template).ok())
                .filter(|url| !url.is_undefined())
                .ok_or_else(|| {
                    Error::new(
                        ErrorKind::InvalidOperation,
                        format!(
                            "product_image()->getPlaceholderUrl('{template}') needs the url worked out before rendering (views::product_image::placeholder_urls)"
                        ),
                    )
                });
        }

        let key = match method {
            "getProductBaseImage" => BASE_IMAGE_KEY,
            "getGalleryImages" => GALLERY_IMAGES_KEY,
            _ => {
                return Err(Error::new(
                    ErrorKind::UnknownMethod,
                    format!("product_image()->{method}() is not ported yet"),
                ));
            }
        };

        let (product,): (Value,) = from_args(args)?;

        if product.is_none() || product.is_undefined() {
            return match method {
                "getGalleryImages" => Ok(Value::from(Vec::<Value>::new())),
                _ => Err(Error::new(
                    ErrorKind::InvalidOperation,
                    "product_image()->getProductBaseImage() needs a product",
                )),
            };
        }

        product
            .get_attr(key)
            .ok()
            .filter(|value| !value.is_undefined())
            .ok_or_else(|| {
                Error::new(
                    ErrorKind::InvalidOperation,
                    format!(
                        "product_image()->{method}() needs the urls worked out before rendering (views::product_image)"
                    ),
                )
            })
    }
}
