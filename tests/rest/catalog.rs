//! Publishing cards, variants, images and prices from an external system.
use super::{contract::conforms, *};
use app::models::{
    attribute::{Attribute, AttributeOption},
    omnibus::OmnibusPrice,
    product::Product,
};
use serde_json::Value;

const PRODUCTS: &str = "/api/v1/admin/products";
const PUBLISHER: &str =
    "changes:read inventory:adjust inventory:read media:write prices:write products:read products:write";

/// Sends the command under its reference, with a key made of it.
async fn send(req: TestRequest, token: &str, reference: &str, mut body: Value) -> laravel::testing::TestResponse {
    body["reference"] = json!(reference);
    let response = command(req, token, reference).json(body).await;
    if response.status().is_client_error() {
        conforms("Problem", &response.json());
    }
    response
}

fn texts(name: &str, url_key: &str) -> Value {
    json!({"en":{"name":name,"url_key":url_key,"short_description":"<p>Short</p>","description":"<p>Long</p>"}})
}

fn simple(sku: &str) -> Value {
    json!({"sku":sku,"type":"simple","family_id":"fam_1","currency":"USD","price_minor":4990,"active":true,
        "translations":texts("Lamp", &format!("lamp-{sku}"))})
}

async fn show(app: &Application, token: &str, id: &str) -> Value {
    let card = request(app.get(format!("{PRODUCTS}/{id}?expand=direct")), token)
        .await
        .assert_ok()
        .json();
    conforms("ProductDetail", &card);
    card
}

/// The first options of the attribute, as the API names them.
async fn options(code: &str) -> laravel::Result<Vec<String>> {
    let attribute = Attribute::first_where(Attribute::code.eq(code)).await?.unwrap();
    Ok(AttributeOption::query()
        .filter(AttributeOption::attribute_id.eq(attribute.id))
        .order_by(AttributeOption::id)
        .get()
        .await?
        .iter()
        .map(|option| format!("opt_{}", option.id))
        .collect())
}

async fn configurable(sku: &str) -> laravel::Result<Value> {
    let sizes = options("size").await?;
    Ok(
        json!({"sku":sku,"type":"configurable","family_id":"fam_1","super_attributes":["size"],"currency":"USD","active":true,
        "translations":texts("Shirt", &format!("shirt-{sku}")),
        "variants":[{"sku":format!("{sku}-S"),"options":{"size":sizes[0]},"price_minor":1000},
            {"sku":format!("{sku}-M"),"options":{"size":sizes[1]},"price_minor":2000}]}),
    )
}

async fn category(slug: &str) -> laravel::Result<String> {
    let edge =
        db::query!("SELECT c._rgt FROM categories c JOIN channels h ON h.root_category_id=c.id WHERE h.code='default'")
            .scalar::<i32>()
            .await?
            .unwrap();
    db::query!("UPDATE categories SET _rgt=_rgt+2 WHERE _rgt>={edge}")
        .update()
        .await?;
    let id = db::query!(
        "INSERT INTO categories(position,status,_lft,_rgt,parent_id)
        SELECT 1,true,{edge},{edge}+1,root_category_id FROM channels WHERE code='default' RETURNING id"
    )
    .scalar::<u32>()
    .await?
    .unwrap();
    db::query!("INSERT INTO category_translations(category_id,name,slug,locale) VALUES({id},{slug},{slug},'en')")
        .statement()
        .await?;
    Ok(format!("cat_{id}"))
}

fn encoded(text: &str) -> String {
    url::form_urlencoded::byte_serialize(text.as_bytes()).collect()
}

fn picture(color: u8) -> Vec<u8> {
    let mut file = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(40, 30, image::Rgb([color, 10, 10]))
        .write_to(&mut file, image::ImageFormat::Png)
        .unwrap();
    file.into_inner()
}

fn upload(bytes: &[u8]) -> Value {
    json!({"content_base64":STANDARD.encode(bytes),"sha256":hex::encode(Sha256::digest(bytes))})
}

/// Puts stock on the variant the way a warehouse does.
async fn stock(app: &Application, token: &str, variant: &str, quantity: i32) {
    let items = request(
        app.get(format!("/api/v1/admin/inventory/items?variant_id={variant}")),
        token,
    )
    .await
    .assert_ok()
    .json();
    assert_eq!(items["items"].as_array().unwrap().len(), 1);
    assert_eq!(items["items"][0]["on_hand"], 0);
    let item = items["items"][0]["id"].as_str().unwrap();
    send(
        app.post(format!("/api/v1/admin/inventory/items/{item}/movements")),
        token,
        &format!("receipt-{variant}"),
        json!({"delta":quantity,"reason":"receipt"}),
    )
    .await
    .assert_created();
}

/// Tries to buy one piece in a new cart.
async fn buy(app: &Application, variant: &str, attempt: &str) -> laravel::testing::TestResponse {
    let shopper = guest(app).await;
    let cart = command(app.post("/api/v1/shop/carts"), &shopper, attempt)
        .json(json!({"currency":"USD","locale":"en"}))
        .await;
    let path = cart.assert_created().header("location").unwrap();
    command(app.post(format!("{path}/items")), &shopper, &format!("{attempt}-add"))
        .json(json!({"expected_revision":1,"variant_id":variant,"qty":1}))
        .await
}

#[laravel::test(app=enabled)]
async fn dictionaries_name_what_a_card_needs(app: Application) -> laravel::Result<()> {
    let token = admin(&app, PUBLISHER).await?;
    let lamps = category("lamps").await?;
    db::query!("INSERT INTO categories(position,status,_lft,_rgt) VALUES(1,true,9000,9001)")
        .statement()
        .await?;
    let categories = request(app.get("/api/v1/admin/categories"), &token)
        .await
        .assert_ok()
        .json();
    conforms("CategoryPage", &categories);
    let items = categories["items"].as_array().unwrap();
    assert_eq!(items[0]["parent_id"], Value::Null);
    let entry = items.iter().find(|item| item["id"] == *lamps).unwrap();
    assert_eq!(entry["parent_id"], items[0]["id"]);
    assert_eq!(entry["translations"]["en"]["slug"], "lamps");
    assert_eq!(items.len(), 2, "a tree of no channel is not listed");

    request(app.get("/api/v1/admin/attribute-families"), &token)
        .await
        .assert_ok()
        .assert_json_path("items.0.id", "fam_1");
    request(app.get("/api/v1/admin/attribute-families/fam_999/attributes"), &token)
        .await
        .assert_status(404);
    let attributes = request(
        app.get("/api/v1/admin/attribute-families/fam_1/attributes?limit=100"),
        &token,
    )
    .await
    .assert_ok()
    .json();
    conforms("AttributePage", &attributes);
    let find = |code: &str| {
        attributes["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["code"] == code)
            .unwrap()
            .clone()
    };
    assert_eq!(find("description")["html"], true);
    assert_eq!(find("description")["localized"], true);
    assert_eq!(find("sku")["writable"], false);
    assert_eq!(find("name")["options"], Value::Null);
    let size = find("size");
    assert_eq!(size["configurable"], true);
    assert_eq!(size["options"][0]["id"], *options("size").await?[0]);

    let path = format!("/api/v1/admin/attributes/{}/options", size["id"].as_str().unwrap());
    let body = json!({"name":"Tall","labels":{"en":"Tall fit"}});
    let option = send(app.post(&path), &token, "option-tall", body.clone()).await;
    option.assert_created();
    conforms("OptionReceipt", &option.json());
    send(app.post(&path), &token, "option-tall", body)
        .await
        .assert_created()
        .assert_json_path("id", option.json()["id"].clone());
    send(app.post(&path), &token, "option-again", json!({"name":" tall "}))
        .await
        .assert_status(409)
        .assert_json_path("code", "option_exists")
        .assert_json_path("existing.id", option.json()["id"].clone());
    send(
        app.post(&path),
        &token,
        "option-locale",
        json!({"name":"Short","labels":{"xx":"Short"}}),
    )
    .await
    .assert_status(422)
    .assert_json_path("errors.0.pointer", "/labels/xx");
    let name = format!(
        "/api/v1/admin/attributes/{}/options",
        find("name")["id"].as_str().unwrap()
    );
    send(app.post(name), &token, "option-name", json!({"name":"Short"}))
        .await
        .assert_status(409)
        .assert_json_path("code", "attribute_without_options");

    request(app.get("/api/v1/admin/customer-groups"), &token)
        .await
        .assert_ok()
        .assert_json_path("items.0.code", "guest");
    request(app.get("/api/v1/admin/tax-categories?limit=1"), &token)
        .await
        .assert_ok()
        .assert_json_path("next_cursor", Value::Null);
    Ok(())
}

#[laravel::test(app=enabled)]
async fn a_simple_card_is_published_once(app: Application) -> laravel::Result<()> {
    let token = admin(&app, PUBLISHER).await?;
    db::query!("INSERT INTO attributes(code,admin_name,type,is_user_defined) VALUES('ean','EAN','text',true) ON CONFLICT(code) DO NOTHING")
        .statement()
        .await?;
    db::query!(
        "INSERT INTO attribute_group_mappings(attribute_id,attribute_group_id,position)
        SELECT a.id,(SELECT min(id) FROM attribute_groups WHERE attribute_family_id=1),99 FROM attributes a WHERE code='ean'"
    )
    .statement()
    .await?;
    let start = command(app.post("/api/v1/admin/change-cursors"), &token, "catalog-feed")
        .await
        .assert_ok()
        .json();
    let lamps = category("lamps").await?;
    let colors = options("color").await?;
    let mut body = simple("0007-A");
    body["attributes"] = json!({"ean":"0001234567890","color":colors[0],"new":true});
    body["translations"]["en"]["description"] = json!("<p onclick=\"x()\">Long</p><script>alert(1)</script>");
    body["category_ids"] = json!([lamps]);
    let first = send(app.post(PRODUCTS), &token, "card-0007", body.clone()).await;
    first.assert_created();
    let receipt = first.json();
    let id = receipt["id"].as_str().unwrap().to_owned();
    assert_eq!(
        first.header("location").unwrap(),
        format!("{PRODUCTS}/{id}"),
        "the location is where the card is read"
    );
    conforms("ProductReceipt", &receipt);
    assert_eq!(receipt["sku"], "0007-A");
    assert_eq!(receipt["active"], true);
    assert_eq!(receipt["variants"], json!([]));

    // The answer was lost: the same command, even under a new key, tells it again.
    for key in ["card-0007", "card-0007-later"] {
        let mut same = body.clone();
        same["reference"] = json!("card-0007");
        let retry = command(app.post(PRODUCTS), &token, key).json(same).await;
        retry.assert_created();
        assert_eq!(retry.json(), receipt);
    }
    request(app.get("/api/v1/admin/operations?reference=card-0007"), &token)
        .await
        .assert_ok()
        .assert_json_path("kind", "products")
        .assert_json_path("result.id", id.clone());
    // A new command for the SKU is told what to update.
    send(app.post(PRODUCTS), &token, "card-0007-new", body.clone())
        .await
        .assert_status(409)
        .assert_json_path("code", "sku_exists")
        .assert_json_path("existing.id", id.clone())
        .assert_json_path("existing.revision", receipt["revision"].clone())
        .assert_json_path("errors.0.pointer", "/sku");
    assert_eq!(Product::query().filter(Product::sku.eq("0007-A")).count().await?, 1);

    let card = show(&app, &token, &id).await;
    assert_eq!(
        card["revision"], receipt["revision"],
        "nothing changes the card afterwards"
    );
    assert_eq!(card["ean"], "0001234567890");
    assert_eq!(card["family_id"], "fam_1");
    assert_eq!(card["category_ids"], json!([lamps]));
    assert_eq!(card["attributes"]["color"], *colors[0]);
    assert_eq!(card["attributes"]["new"], true);
    assert_eq!(card["attributes"]["guest_checkout"], true);
    assert_eq!(card["attributes"]["weight"], "0");
    assert_eq!(card["price"]["amount_minor"], 4990);
    assert_eq!(card["group_prices"][0]["effective"]["amount_minor"], 4990);
    assert_eq!(card["translations"]["en"]["name"], "Lamp");
    let html = card["translations"]["en"]["description"].as_str().unwrap();
    assert!(html.contains("Long") && !html.contains("onclick") && !html.contains("script"));
    let flat = db::query!("SELECT url_key FROM product_flat WHERE sku='0007-A' AND locale='en'")
        .scalar::<String>()
        .await?;
    assert_eq!(flat.as_deref(), Some("lamp-0007-A"));

    let feed = format!(
        "/api/v1/admin/changes?cursor={}",
        encoded(start["cursor"].as_str().unwrap())
    );
    let changes = request(app.get(feed), &token).await.assert_ok().json();
    let of_card: Vec<&Value> = changes["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["resource_id"] == *id)
        .collect();
    assert_eq!(of_card.len(), 1, "one command leaves one change of the card");
    assert_eq!(of_card[0]["resource_revision"], receipt["revision"]);

    let variant = receipt["variant_id"].as_str().unwrap();
    buy(&app, variant, "empty-shelf").await.assert_status(409);
    stock(&app, &token, variant, 3).await;
    buy(&app, variant, "full-shelf")
        .await
        .assert_ok()
        .assert_json_path("lines.0.line_gross.amount_minor", 4990);
    Ok(())
}

#[laravel::test(app=enabled)]
async fn a_bad_card_leaves_nothing_behind(app: Application) -> laravel::Result<()> {
    let token = admin(&app, PUBLISHER).await?;
    let before = Product::query().count().await?;
    let sizes = options("size").await?;
    let cases = [
        (json!({"sku":"with space"}), 422, "invalid_sku", "/sku"),
        (json!({"family_id":"fam_999"}), 422, "invalid_family", "/family_id"),
        (
            json!({"attributes":{"nonsense":"x"}}),
            422,
            "invalid_attribute",
            "/attributes/nonsense",
        ),
        (
            json!({"attributes":{"price":"1"}}),
            422,
            "invalid_attribute",
            "/attributes/price",
        ),
        (
            json!({"attributes":{"name":"Lamp"}}),
            422,
            "invalid_attribute",
            "/attributes/name",
        ),
        (
            json!({"attributes":{"color":sizes[0]}}),
            422,
            "invalid_option",
            "/attributes/color",
        ),
        (
            json!({"attributes":{"new":"yes"}}),
            422,
            "invalid_attribute",
            "/attributes/new",
        ),
        (
            json!({"attributes":{"weight":"heavy"}}),
            422,
            "invalid_attribute",
            "/attributes/weight",
        ),
        (
            json!({"translations":{"xx":{"name":"Lamp"}}}),
            422,
            "invalid_locale",
            "/translations/xx",
        ),
        (
            json!({"category_ids":["cat_99999"]}),
            422,
            "invalid_category",
            "/category_ids/0",
        ),
        (
            json!({"tax_category_id":99999}),
            422,
            "invalid_tax_category",
            "/tax_category_id",
        ),
        (
            json!({"super_attributes":["size"]}),
            422,
            "invalid_input",
            "/super_attributes",
        ),
        (
            json!({"translations":{}}),
            409,
            "product_incomplete",
            "/translations/en/name",
        ),
        (
            json!({"translations":texts("Lamp", "not a slug")}),
            422,
            "invalid_attribute",
            "/translations/en/url_key",
        ),
        (
            json!({"translations":texts("Lamp", "categories")}),
            409,
            "url_key_exists",
            "/translations/en/url_key",
        ),
    ];
    for (n, (change, status, code, pointer)) in cases.into_iter().enumerate() {
        let mut body = simple("BAD-1");
        body.as_object_mut()
            .unwrap()
            .extend(change.as_object().unwrap().clone());
        let answer = send(app.post(PRODUCTS), &token, &format!("bad-card-{n}"), body).await;
        answer.assert_status(status).assert_json_path("code", code);
        let errors = answer.json()["errors"].clone();
        assert!(
            errors.as_array().unwrap().iter().any(|e| e["pointer"] == pointer),
            "{code}: {errors}"
        );
    }
    let mut body = simple("BAD-1");
    body["currency"] = json!("EUR");
    send(app.post(PRODUCTS), &token, "bad-currency", body)
        .await
        .assert_status(409)
        .assert_json_path("code", "base_currency_required");
    let mut body = simple("BAD-1");
    body["unknown"] = json!(1);
    send(app.post(PRODUCTS), &token, "bad-field", body)
        .await
        .assert_status(422);
    assert_eq!(Product::query().count().await?, before);

    // A draft may lack what a card on sale needs.
    let mut draft = simple("DRAFT-1");
    draft["active"] = json!(false);
    draft["translations"] = json!({});
    send(app.post(PRODUCTS), &token, "draft", draft).await.assert_created();
    Ok(())
}

#[laravel::test(app=enabled)]
async fn variants_are_added_sold_withdrawn_and_put_back(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let token = admin(&app, PUBLISHER).await?;
    let orders = admin(&app, "orders:read").await?;
    let sizes = options("size").await?;
    let made = send(app.post(PRODUCTS), &token, "shirt", configurable("SHIRT").await?).await;
    made.assert_created();
    let made = made.json();
    conforms("ProductReceipt", &made);
    let id = made["id"].as_str().unwrap().to_owned();
    let small = made["variants"][0].clone();
    let medium = made["variants"][1].clone();
    assert_eq!(small["sku"], "SHIRT-S");
    assert_eq!(small["parent_id"], *id);
    assert_eq!(small["visible_individually"], false);

    let card = show(&app, &token, &id).await;
    assert_eq!(card["super_attributes"], json!(["size"]));
    assert_eq!(card["revision"], made["revision"]);
    assert_eq!(card["variants"][1]["options"]["size"], *sizes[1]);
    assert_eq!(card["variants"][1]["price"]["amount_minor"], 2000);
    assert_eq!(card["variants"][1]["revision"], medium["revision"]);
    let variant = show(&app, &token, medium["id"].as_str().unwrap()).await;
    assert_eq!(
        variant["translations"]["en"]["name"], "Shirt",
        "the card's texts are copied"
    );
    assert_eq!(variant["translations"]["en"]["url_key"], "SHIRT-M");
    assert_eq!(variant["options"]["size"], *sizes[1]);
    assert!(
        variant["attributes"].get("size").is_none(),
        "an option is not edited as an attribute"
    );

    let path = format!("{PRODUCTS}/{id}/variants");
    let more = |sku: &str, option: &str, revision: &Value| json!({"expected_revision":revision,"currency":"USD","variants":[{"sku":sku,"options":{"size":option},"price_minor":3000}]});
    send(
        app.post(&path),
        &token,
        "shirt-twin",
        more("SHIRT-TWIN", &sizes[1], &made["revision"]),
    )
    .await
    .assert_status(409)
    .assert_json_path("code", "variant_exists")
    .assert_json_path("existing.id", medium["id"].clone());
    send(
        app.post(&path),
        &token,
        "shirt-sku",
        more("SHIRT-S", &sizes[2], &made["revision"]),
    )
    .await
    .assert_status(409)
    .assert_json_path("code", "sku_exists")
    .assert_json_path("existing.parent_id", id.clone());
    let color = options("color").await?;
    send(
        app.post(&path),
        &token,
        "shirt-option",
        more("SHIRT-L", &color[0], &made["revision"]),
    )
    .await
    .assert_status(422)
    .assert_json_path("code", "invalid_option");
    send(
        app.post(&path),
        &token,
        "shirt-stale",
        more("SHIRT-L", &sizes[2], &json!(1)),
    )
    .await
    .assert_status(409)
    .assert_json_path("code", "product_revision_changed")
    .assert_json_path("current_revision", made["revision"].clone());
    let added = send(
        app.post(&path),
        &token,
        "shirt-l",
        more("SHIRT-L", &sizes[2], &made["revision"]),
    )
    .await;
    added.assert_created().assert_json_path("variants.0.sku", "SHIRT-L");
    assert!(added.json()["revision"].as_i64() > made["revision"].as_i64());

    let sold = medium["variant_id"].as_str().unwrap();
    stock(&app, &token, sold, 5).await;
    buy(&app, sold, "medium")
        .await
        .assert_ok()
        .assert_json_path("lines.0.line_gross.amount_minor", 2000);
    let product: u32 = id.trim_start_matches("prod_").parse().unwrap();
    let order = order_creation::create(&json!({"origin":"storefront","channel_id":default_channel().await?.id,"payment":{"method":"cash"},
        "order_currency_code":"USD","base_currency_code":"USD","grand_total":"20","base_grand_total":"20","billing_address":{},
        "items":[{"product_id":product,"type":"configurable","qty_ordered":1,"price":20,"total":20,"sku":"SHIRT-M","name":"Shirt"}]}))
    .await?;
    let order = format!("/api/v1/admin/orders/ord_{}", order.id);
    let before = request(app.get(&order), &orders).await.assert_ok().json();

    let storefront = async || {
        app.post("/api/checkout/cart")
            .json(json!({"product_id":product,"quantity":1,"selected_configurable_option":sold.trim_start_matches("var_")}))
            .await
            .status()
            .is_success()
    };
    assert!(storefront().await);

    // Withdrawing keeps the variant with its ids and orders, only out of sale.
    let visibility = format!("{PRODUCTS}/{}/visibility", medium["id"].as_str().unwrap());
    let now = show(&app, &token, medium["id"].as_str().unwrap()).await;
    let withdrawn = send(
        app.put(&visibility),
        &token,
        "withdraw-m",
        json!({"expected_revision":now["revision"],"active":false}),
    )
    .await;
    withdrawn
        .assert_ok()
        .assert_json_path("active", false)
        .assert_json_path("id", medium["id"].clone());
    buy(&app, sold, "medium-withdrawn").await.assert_status(404);
    assert!(!storefront().await, "the storefront cart refuses it too");
    send(
        app.post(&path),
        &token,
        "shirt-m-again",
        more("SHIRT-M2", &sizes[1], &show(&app, &token, &id).await["revision"]),
    )
    .await
    .assert_status(409)
    .assert_json_path("code", "variant_exists");
    send(
        app.put(&visibility),
        &token,
        "return-m",
        json!({"expected_revision":withdrawn.json()["revision"],"active":true}),
    )
    .await
    .assert_ok()
    .assert_json_path("variant_id", sold.to_owned());
    buy(&app, sold, "medium-returned").await.assert_ok();

    // The whole card goes the same way.
    let all = format!("{PRODUCTS}/{id}/visibility");
    let now = show(&app, &token, &id).await;
    send(
        app.put(&all),
        &token,
        "withdraw-card",
        json!({"expected_revision":now["revision"],"active":false}),
    )
    .await
    .assert_ok();
    buy(&app, sold, "card-withdrawn").await.assert_status(404);
    let after = request(app.get(&order), &orders).await.assert_ok().json();
    assert_eq!(before["lines"], after["lines"], "what was sold stays as it was sold");
    Ok(())
}

#[laravel::test(app=enabled)]
async fn content_is_updated_field_by_field(app: Application) -> laravel::Result<()> {
    let token = admin(&app, PUBLISHER).await?;
    let made = send(app.post(PRODUCTS), &token, "lamp", simple("LAMP-1")).await;
    made.assert_created();
    let made = made.json();
    let other = send(app.post(PRODUCTS), &token, "other", simple("LAMP-2")).await;
    other.assert_created();
    let id = made["id"].as_str().unwrap().to_owned();
    let path = format!("{PRODUCTS}/{id}");
    let change = json!({"expected_revision":made["revision"],
        "attributes":{"product_number":"0042","featured":true},
        "translations":{"en":{"name":"Desk lamp","url_key":"desk-lamp","meta_title":"Lamps"}}});
    let updated = send(app.patch(&path), &token, "rename", change.clone()).await;
    updated.assert_ok();
    let card = show(&app, &token, &id).await;
    assert_eq!(card["revision"], updated.json()["revision"]);
    assert_eq!(card["translations"]["en"]["name"], "Desk lamp");
    assert_eq!(
        card["translations"]["en"]["description"], "<p>Long</p>",
        "the rest stays"
    );
    assert_eq!(card["attributes"]["product_number"], "0042");
    assert_eq!(card["attributes"]["guest_checkout"], true);
    assert_eq!(card["price"]["amount_minor"], 4990);
    let redirect = db::query!(
        "SELECT target_path FROM url_rewrites WHERE entity_type='product' AND request_path='lamp-LAMP-1' AND redirect_type='301'"
    )
    .scalar::<String>()
    .await?;
    assert_eq!(redirect.as_deref(), Some("desk-lamp"));

    send(app.patch(&path), &token, "rename-stale", change)
        .await
        .assert_status(409)
        .assert_json_path("code", "product_revision_changed");
    let refusals = [
        (json!({"attributes":{"sku":"NEW"}}), 422, "invalid_attribute"),
        (json!({"translations":{"en":{"name":null}}}), 422, "invalid_attribute"),
        (json!({"attributes":{"color":"opt_999999"}}), 422, "invalid_option"),
        (
            json!({"translations":{"en":{"url_key":"lamp-LAMP-2"}}}),
            409,
            "url_key_exists",
        ),
        (json!({}), 422, "invalid_input"),
    ];
    for (n, (mut body, status, code)) in refusals.into_iter().enumerate() {
        body["expected_revision"] = card["revision"].clone();
        send(app.patch(&path), &token, &format!("refused-{n}"), body)
            .await
            .assert_status(status)
            .assert_json_path("code", code);
    }
    let taken = json!({"expected_revision":other.json()["revision"],"attributes":{"product_number":"0042"}});
    send(
        app.patch(format!("{PRODUCTS}/{}", other.json()["id"].as_str().unwrap())),
        &token,
        "same-number",
        taken,
    )
    .await
    .assert_status(409)
    .assert_json_path("code", "attribute_not_unique");
    send(
        app.patch(&path),
        &token,
        "clear",
        json!({"expected_revision":card["revision"],"attributes":{"product_number":null}}),
    )
    .await
    .assert_ok();
    let card = show(&app, &token, &id).await;
    assert_eq!(card["attributes"]["product_number"], Value::Null);

    let lamps = category("lamps").await?;
    let sale = category("sale").await?;
    let categories = format!("{path}/categories");
    let mut revision = card["revision"].clone();
    for (n, set) in [json!([lamps, sale]), json!([sale]), json!([])].into_iter().enumerate() {
        let answer = send(
            app.put(&categories),
            &token,
            &format!("categories-{n}"),
            json!({"expected_revision":revision,"category_ids":set}),
        )
        .await;
        answer.assert_ok();
        assert!(answer.json()["revision"].as_i64() > revision.as_i64());
        revision = answer.json()["revision"].clone();
        assert_eq!(show(&app, &token, &id).await["category_ids"], set);
    }
    Ok(())
}

#[laravel::test(app=enabled)]
async fn a_picture_is_stored_once_and_kept_in_order(app: Application) -> laravel::Result<()> {
    let disk = laravel::storage::fake(&app.config().filesystems.default)?;
    let token = admin(&app, PUBLISHER).await?;
    let made = send(app.post(PRODUCTS), &token, "pictured", simple("PICTURE-1"))
        .await
        .assert_created()
        .json();
    let path = format!("{PRODUCTS}/{}/images", made["id"].as_str().unwrap());
    let mut revision = made["revision"].clone();
    let mut images = Vec::new();
    for (n, color) in [10u8, 200].into_iter().enumerate() {
        let mut body = upload(&picture(color));
        body["expected_revision"] = revision;
        body["file_name"] = json!("Desk lamp");
        body["alt"] = json!({"en":format!("Side {n}")});
        let answer = send(app.post(&path), &token, &format!("picture-{n}"), body).await;
        answer.assert_created().assert_json_path("created", true);
        let answer = answer.json();
        conforms("ImageReceipt", &answer);
        assert_eq!(answer["image"]["position"], n + 1);
        revision = answer["product"]["revision"].clone();
        images.push(answer["image"]["id"].clone());
    }
    // The same file again is the image the card already has, also when it was stored without a checksum.
    let first = images[0]
        .as_str()
        .unwrap()
        .trim_start_matches("img_")
        .parse::<u32>()
        .unwrap();
    db::query!("UPDATE product_images SET sha256=NULL WHERE id={first}")
        .statement()
        .await?;
    let mut again = upload(&picture(10));
    again["expected_revision"] = revision.clone();
    send(app.post(&path), &token, "picture-again", again)
        .await
        .assert_ok()
        .assert_json_path("created", false)
        .assert_json_path("image.id", images[0].clone())
        .assert_json_path("product.revision", revision.clone());

    let mut wrong = upload(b"GIF89a not a picture");
    wrong["expected_revision"] = revision.clone();
    let mut damaged = upload(&picture(7)[..60]);
    damaged["expected_revision"] = revision.clone();
    let mut mismatched = upload(&picture(7));
    mismatched["sha256"] = json!("0".repeat(64));
    mismatched["expected_revision"] = revision.clone();
    for (n, body) in [wrong, damaged, mismatched].into_iter().enumerate() {
        send(app.post(&path), &token, &format!("bad-picture-{n}"), body)
            .await
            .assert_status(422)
            .assert_json_path("code", "invalid_image");
    }

    let files = db::query!("SELECT path FROM product_images WHERE id={first}")
        .scalar::<String>()
        .await?
        .unwrap();
    disk.assert_exists(&files).await;
    send(
        app.put(&path),
        &token,
        "unknown-picture",
        json!({"expected_revision":revision,"images":[{"id":"img_999999"}]}),
    )
    .await
    .assert_status(422)
    .assert_json_path("code", "unknown_image");
    let order = send(
        app.put(&path),
        &token,
        "reorder",
        json!({"expected_revision":revision,"images":[{"id":images[1],"alt":{"en":"Front"}},{"id":images[0]}]}),
    )
    .await;
    order
        .assert_ok()
        .assert_json_path("images.0.id", images[1].clone())
        .assert_json_path("images.0.alt.en", "Front")
        .assert_json_path("images.1.alt.en", "Side 0");
    let left = send(
        app.put(&path),
        &token,
        "remove",
        json!({"expected_revision":order.json()["product"]["revision"],"images":[{"id":images[1]}]}),
    )
    .await;
    left.assert_ok();
    conforms("ImageList", &left.json());
    assert_eq!(left.json()["images"].as_array().unwrap().len(), 1);
    disk.assert_missing(&files).await;
    Ok(())
}

#[laravel::test(app=enabled)]
async fn prices_of_groups_and_quantities_reach_the_index_and_the_history(app: Application) -> laravel::Result<()> {
    let token = admin(&app, PUBLISHER).await?;
    support::set_config(&[("catalog.products.omnibus.is_enabled", json!("1"))]).await?;
    let made = send(app.post(PRODUCTS), &token, "priced", configurable("PRICED").await?)
        .await
        .assert_created()
        .json();
    let variant = &made["variants"][0];
    let id = variant["id"].as_str().unwrap();
    let number: u32 = id.trim_start_matches("prod_").parse().unwrap();
    let recorded = || {
        OmnibusPrice::query()
            .filter(OmnibusPrice::product_id.eq(number))
            .count()
    };
    let before = recorded().await?;
    assert!(before > 0, "the first price is recorded");
    let path = format!("{PRODUCTS}/{id}/prices");
    let tiers = json!([{"group_id":null,"qty":3,"discount_percent":10},{"group_id":2,"qty":1,"price_minor":700}]);
    let body = json!({"expected_revision":variant["revision"],"currency":"USD","price_minor":900,"tier_prices":tiers});
    app.travel_to(laravel::now() + laravel::time::SignedDuration::from_hours(1));
    let changed = send(app.patch(&path), &token, "tiers", body.clone()).await;
    changed.assert_ok();
    assert!(recorded().await? > before, "the new price joins the price history");
    let card = show(&app, &token, id).await;
    assert_eq!(card["revision"], changed.json()["revision"]);
    assert_eq!(card["tier_prices"][0]["group_id"], Value::Null);
    assert_eq!(card["tier_prices"][0]["discount_percent"].as_f64(), Some(10.0));
    assert_eq!(card["tier_prices"][1]["price_minor"], 700);
    let group = card["group_prices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["group_id"] == 2)
        .unwrap()
        .clone();
    assert_eq!(group["effective"]["amount_minor"], 700);

    // The set is declarative: a kept row keeps its id, a missing one goes away.
    let kept = async || {
        db::query!("SELECT id FROM product_customer_group_prices WHERE product_id={number} AND customer_group_id=2")
            .scalar::<u32>()
            .await
    };
    let row = kept().await?;
    let mut next = body.clone();
    next["expected_revision"] = card["revision"].clone();
    next["tier_prices"] = json!([{"group_id":2,"qty":1,"price_minor":650}]);
    send(app.patch(&path), &token, "tiers-less", next).await.assert_ok();
    assert_eq!(kept().await?, row);
    let card = show(&app, &token, id).await;
    assert_eq!(card["tier_prices"].as_array().unwrap().len(), 1);
    for (n, (tier, code)) in [
        (
            json!({"group_id":999,"qty":1,"price_minor":1}),
            "invalid_customer_group",
        ),
        (json!({"group_id":2,"qty":1}), "invalid_input"),
        (
            json!({"group_id":2,"qty":1,"price_minor":1,"discount_percent":1}),
            "invalid_input",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let mut bad = body.clone();
        bad["expected_revision"] = card["revision"].clone();
        bad["tier_prices"] = json!([tier]);
        send(app.patch(&path), &token, &format!("bad-tier-{n}"), bad)
            .await
            .assert_status(422)
            .assert_json_path("code", code);
    }
    Ok(())
}

fn read_only() -> Application {
    app::testing::configure()
        .with_envs([("RR_API_ENABLED", "true"), ("RR_API_WRITES", "false")])
        .create()
}

#[laravel::test(app=read_only)]
async fn publishing_needs_the_write_switch(app: Application) -> laravel::Result<()> {
    let token = admin(&app, PUBLISHER).await?;
    request(app.get(PRODUCTS), &token).await.assert_ok();
    send(app.post(PRODUCTS), &token, "switched-off", simple("OFF-1"))
        .await
        .assert_status(404);
    Ok(())
}

#[laravel::test(app=enabled)]
async fn a_client_publishes_only_within_its_scopes_and_channel(app: Application) -> laravel::Result<()> {
    let token = admin(&app, PUBLISHER).await?;
    let reader = admin(&app, "products:read").await?;
    let editor = admin(&app, "products:read products:write").await?;
    send(app.post(PRODUCTS), &reader, "read-only", simple("SCOPE-1"))
        .await
        .assert_status(403);
    send(app.post(PRODUCTS), &editor, "priced-without-scope", simple("SCOPE-1"))
        .await
        .assert_status(403);
    let mut draft = simple("SCOPE-1");
    for field in ["price_minor", "currency", "active"] {
        draft.as_object_mut().unwrap().remove(field);
    }
    let made = send(app.post(PRODUCTS), &editor, "draft-without-price", draft)
        .await
        .assert_created()
        .json();
    let id = made["id"].as_str().unwrap();
    let visibility = format!("{PRODUCTS}/{id}/visibility");
    let activate = json!({"expected_revision":made["revision"],"active":true});
    send(app.put(&visibility), &editor, "too-early", activate)
        .await
        .assert_status(409)
        .assert_json_path("code", "product_incomplete")
        .assert_json_path("errors.0.pointer", "/price_minor");

    db::query!("INSERT INTO channels(code,default_locale_id,base_currency_id) SELECT 'other',default_locale_id,base_currency_id FROM channels WHERE code='default'")
        .statement()
        .await?;
    app::support::core::refresh().await?;
    let number: u32 = id.trim_start_matches("prod_").parse().unwrap();
    let share = || {
        db::query!(
            "INSERT INTO product_channels(product_id,channel_id) SELECT {number},id FROM channels WHERE code='other'"
        )
        .statement()
    };
    share().await?;
    let shared = show(&app, &token, id).await;
    send(
        app.patch(format!("{PRODUCTS}/{id}")),
        &token,
        "shared",
        json!({"expected_revision":shared["revision"],"translations":{"en":{"name":"Ours"}}}),
    )
    .await
    .assert_status(409)
    .assert_json_path("code", "shared_product");
    db::query!("DELETE FROM product_channels WHERE product_id={number} AND channel_id<>(SELECT id FROM channels WHERE code='other')")
        .statement()
        .await?;
    for path in [PRODUCTS.to_owned() + "/" + id, visibility] {
        let request = if path.ends_with("visibility") {
            send(
                app.put(path),
                &token,
                "elsewhere",
                json!({"expected_revision":1,"active":true}),
            )
            .await
        } else {
            request(app.get(path), &token).await
        };
        request.assert_status(404);
    }
    let hidden = send(app.post(PRODUCTS), &token, "sku-elsewhere", simple("SCOPE-1")).await;
    hidden.assert_status(409).assert_json_path("code", "sku_unavailable");
    assert!(
        hidden.json().get("existing").is_none(),
        "another channel's product is not described"
    );
    Ok(())
}

#[laravel::test(app=enabled)]
async fn two_systems_creating_one_sku_make_one_card(app: Application) -> laravel::Result<()> {
    use laravel::config::database::{ConnectionConfig, Database, Source};

    // The test pool pins every connection inside a rollback. Two commands only meet on
    // connections of their own, with real commits on this test's copy of the database.
    let _lease = db::manager();
    let database = db::query!("SELECT current_database()")
        .scalar::<String>()
        .await?
        .unwrap();
    let connection = db::default_connection()?;
    let Source::Url(url) = &connection.configuration().source else {
        panic!("expected PostgreSQL URL")
    };
    let (base, options) = url.split_once('?').unwrap_or((url, ""));
    let (host, _) = base.rsplit_once('/').unwrap();
    let mut config = Database::default();
    config.add_connection(
        "postgres",
        ConnectionConfig::new(format!("{host}/{database}?{options}")),
    );
    app.swap(db::DatabaseManager::new(&config, env!("CARGO_MANIFEST_DIR")));

    let token = admin(&app, PUBLISHER).await?;
    let publish = |reference: &'static str| send(app.post(PRODUCTS), &token, reference, simple("RACE-1"));
    let (a, b) = tokio::join!(publish("race-a"), publish("race-b"));
    let (won, lost) = if a.status().as_u16() == 201 { (a, b) } else { (b, a) };
    won.assert_created();
    lost.assert_status(409)
        .assert_json_path("code", "sku_exists")
        .assert_json_path("existing.id", won.json()["id"].clone())
        .assert_json_path("existing.revision", won.json()["revision"].clone());
    let products = Product::query().filter(Product::sku.eq("RACE-1")).count().await?;
    Product::query().filter(Product::sku.eq("RACE-1")).delete().await?;
    for sql in [
        "DELETE FROM rr_api_clients",
        "DELETE FROM rr_api_tokens",
        "DELETE FROM rr_api_commands",
        "DELETE FROM rr_api_documents",
        "DELETE FROM rr_api_changes",
        "DELETE FROM rr_api_versions",
    ] {
        db::default_connection()?.query(sql).statement().await?;
    }
    assert_eq!(products, 1);
    Ok(())
}
