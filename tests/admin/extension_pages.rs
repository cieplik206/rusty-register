use crate::support::{admin_session, login_as_admin_with_permissions, page_props};
use app::admin_ui::{
    pages::{self, Page},
    sections::{self, AdminSummary, ProductContext, Section, SectionFuture, SectionProvider},
};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::testing::prelude::*;
use serde_json::json;

fn props(admin: AdminSummary) -> pages::PageFuture {
    Box::pin(async move { Ok(json!({"editor":admin.id})) })
}
struct ProductEditor;
impl SectionProvider<ProductContext> for ProductEditor {
    fn id(&self) -> &str {
        "sample.product-editor"
    }
    fn permission(&self) -> Option<&str> {
        Some("cms.edit")
    }
    fn resolve<'a>(&'a self, context: &'a ProductContext) -> SectionFuture<'a> {
        Box::pin(async move {
            Ok(Some(Section::component(
                "sample.product-editor",
                json!({
                    "productId": context.product_id,
                    "adminId": context.admin.id,
                }),
            )))
        })
    }
}

struct Sample;
impl ServiceProvider for Sample {
    fn register(&self, app: &mut Registrar) {
        sections::register(app, sections::PRODUCT_EDIT_DETAILS, ProductEditor);
        pages::register(
            app,
            Page::new("examples", "Examples", "sample.editor", "cms.edit").with_props(props),
        );
    }
}
fn app_with_page() -> Application {
    app::testing::configure()
        .with_providers(|p| {
            p.add(Sample);
        })
        .create()
}

#[laravel::test(app=app_with_page)]
async fn a_registered_editor_renders_inside_the_panel_and_shares_its_menu_acl(app: Application) -> laravel::Result<()> {
    let editor = login_as_admin_with_permissions(&["cms.edit"]).await?;
    let page = app
        .get("/admin/extensions/examples")
        .with_session(admin_session(&editor))
        .await;
    page.assert_ok();
    let props = page_props(&page);
    assert_eq!(props["sections"][0]["component"], "sample.editor");
    assert_eq!(props["sections"][0]["props"]["editor"], editor.id);
    assert!(
        props["panel"]["menu"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["key"] == "extension.examples")
    );
    let reader = login_as_admin_with_permissions(&["cms"]).await?;
    app.get("/admin/extensions/examples")
        .with_session(admin_session(&reader))
        .await
        .assert_forbidden();
    let menu = app.get("/admin/cms").with_session(admin_session(&reader)).await;
    assert!(
        !page_props(&menu)["panel"]["menu"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["key"] == "extension.examples")
    );
    Ok(())
}

#[laravel::test(app=app_with_page)]
async fn product_edit_shares_only_the_extension_data_the_current_admin_can_read(
    app: Application,
) -> laravel::Result<()> {
    use app::models::product::Product;
    let product = Product::factory().simple().create().await?;
    let url = crate::support::route_with("admin.catalog.products.edit", vec![product.id.into()]);
    let editor = login_as_admin_with_permissions(&["catalog.products.edit", "cms.edit"]).await?;
    let shown = app.get(&url).with_session(admin_session(&editor)).await;
    shown.assert_ok();
    let props = page_props(&shown);
    assert_eq!(props["sections"][0]["mount"], sections::PRODUCT_EDIT_DETAILS.name());
    assert_eq!(props["sections"][0]["component"], "sample.product-editor");
    assert_eq!(
        props["sections"][0]["props"],
        json!({"productId":product.id,"adminId":editor.id})
    );
    let limited = login_as_admin_with_permissions(&["catalog.products.edit"]).await?;
    let hidden = app.get(&url).with_session(admin_session(&limited)).await;
    hidden.assert_ok();
    assert_eq!(page_props(&hidden)["sections"], json!([]));
    Ok(())
}
