use app::models::product::Product;
use app::product::card_family::{ProductCardFamily, ProductCardFamilyMember, ProductSizeChart};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support::{
    admin_session, assert_inertia_component, login_as_admin_with_permissions, page_props, route_with,
};

const EDIT: &str = "admin.catalog.products.presentation";
const FAMILY: &str = "admin.catalog.products.card_family.update";
const CHART: &str = "admin.catalog.products.size_chart.update";

#[laravel::test]
async fn edit_permission_creates_reorders_and_removes_a_family_without_changing_the_products(
    app: Application,
) -> laravel::Result<()> {
    let editor = login_as_admin_with_permissions(&["catalog.products.edit"]).await?;
    let first = Product::factory().create().await?;
    let second = Product::factory().create().await?;
    let url = |name| route_with(name, vec![first.id.into()]);
    let page = app.get(url(EDIT)).with_session(admin_session(&editor)).await;
    page.assert_ok();
    assert_inertia_component(&page, "Admin/Catalog/Products/Presentation");
    let props = page_props(&page);
    let initial = props["familyRevision"].clone();
    let mut payload = json!({"locale":"en","label":"Color","revision":initial,
        "members":[{"sku": first.sku,"label":"Light"},{"sku":second.sku,"label":"Dark"}]});
    let created = app
        .put(url(FAMILY))
        .with_session(admin_session(&editor))
        .json(payload.clone())
        .await;
    created
        .assert_ok()
        .assert_json_path("family.members.0.sku", first.sku.as_str());
    let id = created.json()["family"]["id"].as_u64().unwrap() as u32;
    payload["revision"] = created.json()["revision"].clone();
    payload["members"].as_array_mut().unwrap().reverse();
    let ordered = app
        .put(url(FAMILY))
        .with_session(admin_session(&editor))
        .json(payload.clone())
        .await;
    ordered
        .assert_ok()
        .assert_json_path("family.members.0.sku", second.sku.as_str());
    app.put(url(FAMILY))
        .with_session(admin_session(&editor))
        .json(payload.clone())
        .await
        .assert_status(409);
    payload["revision"] = ordered.json()["revision"].clone();
    payload["members"] = json!([{"sku":first.sku,"label":"x"},{"sku":"not-a-real-card","label":"x"}]);
    app.put(url(FAMILY))
        .with_session(admin_session(&editor))
        .json(payload.clone())
        .await
        .assert_unprocessable();
    payload["members"] = json!([]);
    app.put(url(FAMILY))
        .with_session(admin_session(&editor))
        .json(payload)
        .await
        .assert_ok()
        .assert_json_path("family", Value::Null);
    assert!(ProductCardFamily::find(id).await?.is_none());
    assert!(Product::find(first.id).await?.is_some());
    assert!(Product::find(second.id).await?.is_some());
    Ok(())
}

#[laravel::test]
async fn an_existing_membership_cannot_be_taken_from_another_family(app: Application) -> laravel::Result<()> {
    let editor = login_as_admin_with_permissions(&["catalog.products.edit"]).await?;
    let first = Product::factory().create().await?;
    let other = Product::factory().create().await?;
    let family = create!(ProductCardFamily {
        labels: json!({"en":"Other"}),
        order_verified: false
    })
    .await?;
    create!(ProductCardFamilyMember {
        family_id: family.id,
        product_id: other.id,
        labels: json!({})
    })
    .await?;
    let page = app
        .get(route_with(EDIT, vec![first.id.into()]))
        .with_session(admin_session(&editor))
        .await;
    let payload = json!({"locale":"en","label":"Color","revision":page_props(&page)["familyRevision"],
        "members":[{"sku":first.sku,"label":"A"},{"sku":other.sku,"label":"B"}]});
    app.put(route_with(FAMILY, vec![first.id.into()]))
        .with_session(admin_session(&editor))
        .json(payload)
        .await
        .assert_unprocessable();
    let member = ProductCardFamilyMember::query()
        .filter(ProductCardFamilyMember::product_id.eq(other.id))
        .first()
        .await?
        .unwrap();
    assert_eq!(member.family_id, family.id);
    assert!(
        !ProductCardFamilyMember::query()
            .filter(ProductCardFamilyMember::product_id.eq(first.id))
            .exists()
            .await?
    );
    Ok(())
}

#[laravel::test]
async fn chart_changes_validate_shape_and_preserve_other_languages_and_extra_fields(
    app: Application,
) -> laravel::Result<()> {
    let editor = login_as_admin_with_permissions(&["catalog.products.edit"]).await?;
    let product = Product::factory().create().await?;
    let chart = create!(ProductSizeChart {
        product_id: product.id,
        tables: json!({
            "fr":{"headers":["Taille"],"rows":[["S"]]},
            "en":{"headers":["Size"],"rows":[["S"]],"tolerance":"1 cm"}
        })
    })
    .await?;
    let page = app
        .get(route_with(EDIT, vec![product.id.into()]))
        .with_session(admin_session(&editor))
        .await;
    let url = || route_with(CHART, vec![product.id.into()]);
    let mut form = json!({"locale":"en","revision":page_props(&page)["chartRevision"],
        "chart":{"headers":["Size","Length"], "rows":[["M"]]}});
    app.put(url())
        .with_session(admin_session(&editor))
        .json(form.clone())
        .await
        .assert_unprocessable();
    form["chart"]["rows"] = json!([["M", "10 cm"]]);
    let saved = app.put(url()).with_session(admin_session(&editor)).json(form).await;
    saved
        .assert_ok()
        .assert_json_path("tables.en.tolerance", "1 cm")
        .assert_json_path("tables.en.rows.0.1", "10 cm");
    app.put(url())
        .with_session(admin_session(&editor))
        .json(json!({
            "locale":"en","revision":saved.json()["revision"],"chart":null
        }))
        .await
        .assert_ok();
    let stored = ProductSizeChart::find_or_fail(chart.id).await?;
    assert_eq!(stored.tables, json!({"fr":{"headers":["Taille"],"rows":[["S"]]}}));
    Ok(())
}

#[laravel::test]
async fn catalog_read_permissions_cannot_edit_families_or_size_charts(app: Application) -> laravel::Result<()> {
    let reader = login_as_admin_with_permissions(&["catalog.products"]).await?;
    let product = Product::factory().create().await?;
    app.get(route_with(EDIT, vec![product.id.into()]))
        .with_session(admin_session(&reader))
        .await
        .assert_unauthorized();
    for route in [CHART, FAMILY] {
        app.put(route_with(route, vec![product.id.into()]))
            .with_session(admin_session(&reader))
            .json(json!({}))
            .await
            .assert_unauthorized();
    }
    Ok(())
}
