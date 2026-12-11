//! Port of `packages/Webkul/Admin/tests/Feature/Catalog/Products/FileAttributeUpdateTest.php`.

use app::models::attribute::{Attribute, AttributeGroup};
use app::models::product::{Product, ProductAttributeValue};
use app::models::user::Admin;
use app::support::translator;
use laravel::db::{self, values};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage::{self, FakeDisk};
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support::product::{create_simple_product, default_channel_code};
use crate::support::{admin_session, form_fields, login_as_admin, merge, route, route_with};

const IMAGE: &str = "qa_image_attribute";
const FILE: &str = "qa_file_attribute";

/// The `beforeEach`: a simple product with an image and a file attribute in its family's first
/// group, each holding a stored path, and the payload that updates it.
struct Bench {
    product: Product,
    image_attribute: Attribute,
    file_attribute: Attribute,
    stored_image: String,
    stored_file: String,
    payload: Value,
    admin: Admin,
}

impl Bench {
    /// `storedMediaPath($code)`: the path currently stored for one of the product's media
    /// attributes.
    async fn stored_media_path(&self, code: &str) -> laravel::Result<Option<String>> {
        let attribute = if code == IMAGE {
            &self.image_attribute
        } else {
            &self.file_attribute
        };

        Ok(ProductAttributeValue::query()
            .filter(ProductAttributeValue::product_id.eq(self.product.id))
            .filter(ProductAttributeValue::attribute_id.eq(attribute.id))
            .first()
            .await?
            .and_then(|value| value.text_value))
    }

    /// `array_merge($this->payload, $extra)`.
    fn payload_with(&self, extra: Value) -> Value {
        merge(self.payload.clone(), extra)
    }

    fn update_url(&self) -> String {
        route_with("admin.catalog.products.update", vec![self.product.id.into()])
    }
}

async fn before_each() -> laravel::Result<Bench> {
    let product = create_simple_product(json!({})).await?;

    let group = AttributeGroup::query()
        .filter(AttributeGroup::attribute_family_id.eq(product.attribute_family_id.unwrap_or_default()))
        .order_by(AttributeGroup::column)
        .order_by(AttributeGroup::position)
        .first()
        .await?
        .expect("the product's family has a group");

    let image_attribute = create!(Attribute::factory() {
        code: IMAGE,
        r#type: "image",
    })
    .await?;

    let file_attribute = create!(Attribute::factory() {
        code: FILE,
        r#type: "file",
    })
    .await?;

    let stored_image = format!("products/{}/existing.png", product.id);
    let stored_file = format!("products/{}/existing.pdf", product.id);

    for (position, (attribute, stored)) in [(&image_attribute, &stored_image), (&file_attribute, &stored_file)]
        .into_iter()
        .enumerate()
    {
        db::table("attribute_group_mappings")
            .insert(values! {
                attribute_id: attribute.id,
                attribute_group_id: group.id,
                position: position as u32 + 1,
            })
            .await?;

        create!(ProductAttributeValue {
            product_id: product.id,
            attribute_id: attribute.id,
            text_value: Some(stored.clone()),
            unique_id: Some(format!("{}|{}", product.id, attribute.id)),
        })
        .await?;
    }

    let payload = json!({
        "sku": product.sku,
        "url_key": product.attribute_value("url_key").await?,
        "name": "Unchanged Name",
        "short_description": "Unchanged short.",
        "description": "Unchanged description.",
        "price": 49.99,
        "weight": 5,
        "channel": default_channel_code().await?,
        "locale": translator::locale(),
        "status": 1,
        "visible_individually": 1,
        "new": 0,
        "featured": 0,
        "guest_checkout": 1,
    });

    let admin = login_as_admin().await?;

    Ok(Bench {
        product,
        image_attribute,
        file_attribute,
        stored_image,
        stored_file,
        payload,
        admin,
    })
}

/// `Storage::fake()`: the default disk, faked.
fn fake_default_disk() -> laravel::Result<FakeDisk> {
    storage::fake(&laravel::config().filesystems.default)
}

// Stored Media Kept

#[laravel::test]
async fn should_keep_the_stored_files_when_the_form_sends_nothing_for_them(app: Application) -> laravel::Result<()> {
    let bench = before_each().await?;

    app.put(bench.update_url())
        .with_session(admin_session(&bench.admin))
        .json(bench.payload.clone())
        .await
        .assert_redirect_to(route("admin.catalog.products.index"));

    assert_eq!(bench.stored_media_path(IMAGE).await?, Some(bench.stored_image.clone()));
    assert_eq!(bench.stored_media_path(FILE).await?, Some(bench.stored_file.clone()));
    Ok(())
}

#[laravel::test]
async fn should_ignore_a_path_posted_for_a_media_attribute_rather_than_storing_it(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each().await?;

    app.put(bench.update_url())
        .with_session(admin_session(&bench.admin))
        .json(bench.payload_with(json!({ IMAGE: "products/1/somebody-elses.png" })))
        .await
        .assert_redirect_to(route("admin.catalog.products.index"));

    assert_eq!(bench.stored_media_path(IMAGE).await?, Some(bench.stored_image.clone()));
    Ok(())
}

// Fresh Uploads

#[laravel::test]
async fn should_replace_the_stored_file_when_a_fresh_image_is_uploaded(app: Application) -> laravel::Result<()> {
    let bench = before_each().await?;

    let disk = fake_default_disk()?;

    app.put(bench.update_url())
        .with_session(admin_session(&bench.admin))
        .attach(IMAGE, Attachment::fake_image("fresh.png", 10, 10))
        .form(form_fields(bench.payload.clone()))
        .await
        .assert_redirect_to(route("admin.catalog.products.index"));

    let stored = bench.stored_media_path(IMAGE).await?.unwrap_or_default();

    assert_ne!(stored, bench.stored_image);
    assert!(stored.starts_with(&format!("products/{}/", bench.product.id)));

    disk.assert_exists(&stored).await;
    Ok(())
}

#[laravel::test]
async fn should_replace_the_stored_file_when_a_fresh_file_is_uploaded(app: Application) -> laravel::Result<()> {
    let bench = before_each().await?;

    let disk = fake_default_disk()?;

    app.put(bench.update_url())
        .with_session(admin_session(&bench.admin))
        .attach(FILE, Attachment::fake("fresh.pdf", 10).mime("application/pdf"))
        .form(form_fields(bench.payload.clone()))
        .await
        .assert_redirect_to(route("admin.catalog.products.index"));

    let stored = bench.stored_media_path(FILE).await?.unwrap_or_default();

    assert_ne!(stored, bench.stored_file);
    assert!(stored.starts_with(&format!("products/{}/", bench.product.id)));

    disk.assert_exists(&stored).await;
    Ok(())
}

// Removal

#[laravel::test]
async fn should_clear_the_stored_file_when_the_attribute_is_removed(app: Application) -> laravel::Result<()> {
    let bench = before_each().await?;

    app.put(bench.update_url())
        .with_session(admin_session(&bench.admin))
        .json(bench.payload_with(json!({
            IMAGE: { "delete": 1 },
            FILE: { "delete": 1 },
        })))
        .await
        .assert_redirect_to(route("admin.catalog.products.index"));

    assert_eq!(bench.stored_media_path(IMAGE).await?, None);
    assert_eq!(bench.stored_media_path(FILE).await?, None);
    Ok(())
}

// Rejected Uploads

#[laravel::test]
async fn should_reject_an_image_attribute_uploaded_with_a_disallowed_type(app: Application) -> laravel::Result<()> {
    let bench = before_each().await?;

    app.put(bench.update_url())
        .with_session(admin_session(&bench.admin))
        .attach(IMAGE, Attachment::fake("payload.php", 10).mime("text/x-php"))
        .form(form_fields(bench.payload.clone()))
        .await
        .assert_invalid(&[IMAGE]);

    assert_eq!(bench.stored_media_path(IMAGE).await?, Some(bench.stored_image.clone()));
    Ok(())
}

/// `catalog.products.attribute.file_attribute_upload_size` when the store sets none. PHP fakes a file
/// of 999,999 KB, which has no body; a real body that size is refused by the server's upload limit
/// (`413`) before validation runs, so the file here is the smallest one the attribute refuses.
const DEFAULT_FILE_UPLOAD_KILOBYTES: usize = 2048;

#[laravel::test]
async fn should_reject_a_file_attribute_larger_than_the_allowed_upload_size(app: Application) -> laravel::Result<()> {
    let bench = before_each().await?;

    app.put(bench.update_url())
        .with_session(admin_session(&bench.admin))
        .attach(
            FILE,
            Attachment::fake("too-big.pdf", DEFAULT_FILE_UPLOAD_KILOBYTES + 1).mime("application/pdf"),
        )
        .form(form_fields(bench.payload.clone()))
        .await
        .assert_invalid(&[FILE]);

    assert_eq!(bench.stored_media_path(FILE).await?, Some(bench.stored_file.clone()));
    Ok(())
}
