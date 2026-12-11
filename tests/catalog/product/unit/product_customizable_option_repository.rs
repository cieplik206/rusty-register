//! Port of `packages/Webkul/Product/tests/Unit/ProductCustomizableOptionRepositoryTest.php`.

use app::models::product::{
    Product, ProductCustomizableOption, ProductCustomizableOptionPrice, ProductCustomizableOptionTranslation,
};
use app::product::customizable_options::save_customizable_options;
use app::support::translator;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Map, Value, json};

use crate::support::assert_price;
use crate::support::product::{create_simple_product, decimal};

/// `$product->customizable_options()->create([...])`: an option with its label in the current
/// locale.
async fn create_option(
    product: &Product,
    r#type: &str,
    is_required: bool,
    sort_order: i32,
    label: &str,
) -> laravel::Result<ProductCustomizableOption> {
    let option = create!(ProductCustomizableOption {
        product_id: product.id,
        r#type: r#type,
        is_required: is_required,
        sort_order: sort_order,
    })
    .await?;

    create!(ProductCustomizableOptionTranslation {
        product_customizable_option_id: option.id,
        locale: translator::locale(),
        label: label,
    })
    .await?;

    Ok(option)
}

/// `$option->customizable_option_prices()->create([...])`.
async fn create_price(
    option: &ProductCustomizableOption,
    label: &str,
    price: f64,
    sort_order: i32,
) -> laravel::Result<ProductCustomizableOptionPrice> {
    create!(ProductCustomizableOptionPrice {
        product_customizable_option_id: option.id,
        label: label,
        price: decimal(price),
        sort_order: sort_order,
    })
    .await
}

/// `productWithSelectOption()`: a simple product carrying a select option with two priced values.
async fn product_with_select_option() -> laravel::Result<(Product, ProductCustomizableOption)> {
    let product = create_simple_product(json!({})).await?;

    let option = create_option(&product, "select", true, 0, "Size").await?;

    create_price(&option, "Small", 1.0, 0).await?;

    create_price(&option, "Large", 2.0, 1).await?;

    Ok((product, option))
}

/// `customizableOptionInput($label, $type, $prices, $sortOrder)`: the input the product edit page
/// sends for one customizable option.
fn customizable_option_input(label: &str, r#type: &str, prices: Value, sort_order: i32) -> Value {
    let mut input = Map::new();
    input.insert(translator::locale(), json!({ "label": label }));
    input.insert("type".into(), json!(r#type));
    input.insert("is_required".into(), json!(1));
    input.insert("sort_order".into(), json!(sort_order));
    input.insert(
        "max_characters".into(),
        if matches!(r#type, "text" | "textarea") {
            json!(10)
        } else {
            Value::Null
        },
    );
    input.insert("prices".into(), prices);

    Value::Object(input)
}

/// `$option->customizable_option_prices`, in id order.
async fn prices_of(option_id: u32) -> laravel::Result<Vec<ProductCustomizableOptionPrice>> {
    ProductCustomizableOptionPrice::query()
        .filter(ProductCustomizableOptionPrice::product_customizable_option_id.eq(option_id))
        .order_by(ProductCustomizableOptionPrice::id)
        .get()
        .await
}

/// `$prices->pluck('label')`.
fn labels(prices: &[ProductCustomizableOptionPrice]) -> Vec<String> {
    prices
        .iter()
        .map(|price| price.label.clone().unwrap_or_default())
        .collect()
}

/// `$option->label` in the current locale.
async fn label_of(option_id: u32) -> laravel::Result<Option<String>> {
    Ok(ProductCustomizableOptionTranslation::query()
        .filter(ProductCustomizableOptionTranslation::product_customizable_option_id.eq(option_id))
        .filter(ProductCustomizableOptionTranslation::locale.eq(translator::locale()))
        .first()
        .await?
        .and_then(|translation| translation.label))
}

/// `$product->customizable_options()->orderBy('sort_order')->get()`.
async fn options_of(product: &Product) -> laravel::Result<Vec<ProductCustomizableOption>> {
    ProductCustomizableOption::query()
        .filter(ProductCustomizableOption::product_id.eq(product.id))
        .order_by(ProductCustomizableOption::sort_order)
        .get()
        .await
}

// Option Types

/// `it('should give an option switched to a single price type one new price in place of its
/// values')`.
async fn assert_switched_to_single_price(price_key: &str) -> laravel::Result<()> {
    let (product, option) = product_with_select_option().await?;

    let mut options = Map::new();
    options.insert(
        option.id.to_string(),
        customizable_option_input("Size", "text", json!({ price_key: { "price": 4 } }), 0),
    );
    save_customizable_options(json!({ "customizable_options": options }), &product).await?;

    let option = ProductCustomizableOption::query().find_or_fail(option.id).await?;
    let prices = prices_of(option.id).await?;

    assert_eq!(option.r#type, "text");
    assert_eq!(prices.len(), 1);
    assert_price(4.0, prices[0].price.to_f64().unwrap_or_default(), None);

    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_give_an_option_switched_to_a_single_price_type_one_new_price_in_place_of_its_values__dataset_a_new_price_key(
    _app: Application,
) -> laravel::Result<()> {
    assert_switched_to_single_price("price_0").await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_give_an_option_switched_to_a_single_price_type_one_new_price_in_place_of_its_values__dataset_a_key_the_9b58caed(
    _app: Application,
) -> laravel::Result<()> {
    assert_switched_to_single_price("undefined").await
}

// Saving Options

#[laravel::test]
async fn should_keep_the_options_sent_add_the_new_ones_and_remove_the_rest(_app: Application) -> laravel::Result<()> {
    let (product, kept) = product_with_select_option().await?;

    let removed = create_option(&product, "text", false, 1, "Colour").await?;

    let mut kept_prices = Map::new();
    for price in prices_of(kept.id).await? {
        kept_prices.insert(
            price.id.to_string(),
            json!({ "label": price.label, "price": price.price, "sort_order": price.sort_order }),
        );
    }

    let mut options = Map::new();
    options.insert(
        kept.id.to_string(),
        customizable_option_input("Size", "select", Value::Object(kept_prices), 0),
    );
    options.insert(
        "option_2".into(),
        customizable_option_input("Engraving", "text", json!({ "price_0": { "price": 5 } }), 1),
    );
    options.insert(
        "option_4".into(),
        customizable_option_input(
            "Gift Wrap",
            "select",
            json!({
                "price_0": { "label": "Paper", "price": 1, "sort_order": 0 },
                "price_2": { "label": "Box", "price": 3, "sort_order": 1 },
            }),
            2,
        ),
    );
    save_customizable_options(json!({ "customizable_options": options }), &product).await?;

    let options = options_of(&product).await?;

    let mut option_labels = Vec::new();
    for option in &options {
        option_labels.push(label_of(option.id).await?.unwrap_or_default());
    }
    assert_eq!(option_labels, vec!["Size", "Engraving", "Gift Wrap"]);
    assert_eq!(options[0].id, kept.id);
    assert_eq!(labels(&prices_of(options[0].id).await?), vec!["Small", "Large"]);
    let last = options.last().expect("the product has options");
    assert_eq!(labels(&prices_of(last.id).await?), vec!["Paper", "Box"]);

    assert!(
        ProductCustomizableOption::query()
            .filter(ProductCustomizableOption::id.eq(removed.id))
            .first()
            .await?
            .is_none(),
        "The option that was not sent is still there."
    );

    Ok(())
}

#[laravel::test]
async fn should_never_update_an_option_or_value_that_belongs_to_another_product(
    _app: Application,
) -> laravel::Result<()> {
    let (product, _) = product_with_select_option().await?;

    let (_, other_option) = product_with_select_option().await?;

    let other_first_price_id = prices_of(other_option.id).await?[0].id;
    let mut options = Map::new();
    let mut prices = Map::new();
    prices.insert(
        other_first_price_id.to_string(),
        json!({ "label": "Replaced", "price": 99, "sort_order": 0 }),
    );
    options.insert(
        other_option.id.to_string(),
        customizable_option_input("Replaced", "select", Value::Object(prices), 0),
    );
    save_customizable_options(json!({ "customizable_options": options }), &product).await?;

    assert_eq!(label_of(other_option.id).await?.as_deref(), Some("Size"));
    assert_eq!(labels(&prices_of(other_option.id).await?), vec!["Small", "Large"]);

    let mut product_labels = Vec::new();
    for option in ProductCustomizableOption::query()
        .filter(ProductCustomizableOption::product_id.eq(product.id))
        .get()
        .await?
    {
        product_labels.push(label_of(option.id).await?.unwrap_or_default());
    }
    assert_eq!(product_labels, vec!["Replaced"]);

    Ok(())
}
