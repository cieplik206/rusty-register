//! Port of `packages/Webkul/Category/tests/Unit/CategoryTest.php`.

use app::models::attribute::{Attribute, AttributeOption};
use app::models::category::Category;
use app::models::core::Channel;
use app::support::core;
use laravel::db::{self, values};
use laravel::model::create;
use laravel::testing::prelude::*;

use crate::support::product::default_channel;

/// `selectAttribute($filterable, $optionSortOrders)`: a select attribute, filterable or not, with
/// an option per given sort order.
async fn select_attribute(filterable: bool, option_sort_orders: &[i32]) -> laravel::Result<Attribute> {
    let attribute = create!(Attribute::factory() {
        r#type: "select",
        is_filterable: filterable,
    })
    .await?;

    for sort_order in option_sort_orders {
        create!(AttributeOption::factory() {
            attribute_id: attribute.id,
            sort_order: *sort_order,
        })
        .await?;
    }

    Ok(attribute)
}

/// `categoryUnder($parentId)`: a category under the parent, the current channel's root when `None`.
async fn category_under(parent_id: Option<u32>) -> laravel::Result<Category> {
    let parent_id = match parent_id {
        Some(parent_id) => parent_id,
        None => current_root_category_id().await?,
    };

    create!(Category::factory() { parent_id: parent_id }).await
}

/// `core()->getCurrentChannel()->root_category_id`.
async fn current_root_category_id() -> laravel::Result<u32> {
    core::load()
        .await?
        .current_channel()
        .and_then(|channel| channel.root_category_id)
        .ok_or_else(|| laravel::Error::msg("The current channel has no root category."))
}

/// `core()->getCurrentChannel()->id`.
async fn current_channel_id() -> laravel::Result<u32> {
    core::load()
        .await?
        .current_channel()
        .map(|channel| channel.id)
        .ok_or_else(|| laravel::Error::msg("There is no current channel."))
}

/// `$category->filterableAttributes()->attach($attributeIds)`.
async fn attach_filterable_attributes(category: &Category, attribute_ids: &[u32]) -> laravel::Result<()> {
    for attribute_id in attribute_ids {
        db::table("category_filterable_attributes")
            .insert(values! { category_id: category.id, attribute_id: *attribute_id })
            .await?;
    }

    Ok(())
}

// Filterable Attributes

#[laravel::test]
async fn should_list_only_the_filterable_attributes_attached_to_the_category(_app: Application) -> laravel::Result<()> {
    let category = category_under(None).await?;

    let mut filterable_ids = vec![
        select_attribute(true, &[]).await?.id,
        select_attribute(true, &[]).await?.id,
    ];

    let unfilterable_id = select_attribute(false, &[]).await?.id;
    attach_filterable_attributes(&category, &[filterable_ids[0], filterable_ids[1], unfilterable_id]).await?;

    let mut listed: Vec<u32> = category
        .filterable_attributes()
        .await?
        .iter()
        .map(|attribute| attribute.id)
        .collect();

    listed.sort_unstable();
    filterable_ids.sort_unstable();
    assert_eq!(listed, filterable_ids);
    Ok(())
}

#[laravel::test]
async fn should_list_the_options_of_a_filterable_attribute_in_their_sort_order(
    _app: Application,
) -> laravel::Result<()> {
    let category = category_under(None).await?;

    let attribute = select_attribute(true, &[3, 1, 2]).await?;
    attach_filterable_attributes(&category, &[attribute.id]).await?;

    let attributes = category.filterable_attributes().await?;
    let first = attributes.first().expect("the category lists the attribute");
    let sort_orders: Vec<Option<i32>> = first.options.iter().map(|option| option.sort_order).collect();

    assert_eq!(sort_orders, vec![Some(1), Some(2), Some(3)]);
    Ok(())
}

#[laravel::test]
async fn should_list_no_filterable_attributes_for_a_category_none_is_attached_to(
    _app: Application,
) -> laravel::Result<()> {
    assert!(category_under(None).await?.filterable_attributes().await?.is_empty());
    Ok(())
}

// Channel Availability

#[laravel::test]
async fn should_be_available_in_the_channel_whose_root_category_it_sits_under(
    _app: Application,
) -> laravel::Result<()> {
    let category = category_under(None).await?;

    assert!(category.is_available_in_channel(None).await?);
    assert!(
        category
            .is_available_in_channel(Some(current_channel_id().await?))
            .await?
    );
    Ok(())
}

#[laravel::test]
async fn should_be_available_in_a_channel_as_that_channel_root_category(_app: Application) -> laravel::Result<()> {
    let channel_id = current_channel_id().await?;
    let root = Category::query()
        .find_or_fail(current_root_category_id().await?)
        .await?;

    assert!(root.is_available_in_channel(Some(channel_id)).await?);
    Ok(())
}

#[laravel::test]
async fn should_be_available_only_in_the_channels_whose_tree_it_sits_in(_app: Application) -> laravel::Result<()> {
    let other_root = create!(Category::factory() { parent_id: None::<u32> }).await?;

    let category = category_under(Some(other_root.id)).await?;

    let default_channel = default_channel().await?;

    let other_channel = create!(Channel::factory() {
        root_category_id: other_root.id,
        default_locale_id: default_channel.default_locale_id,
        base_currency_id: default_channel.base_currency_id,
    })
    .await?;

    core::refresh().await?;

    assert!(category.is_available_in_channel(Some(other_channel.id)).await?);
    assert!(!category.is_available_in_channel(Some(default_channel.id)).await?);
    assert!(!other_root.is_available_in_channel(Some(default_channel.id)).await?);
    Ok(())
}

#[laravel::test]
async fn should_not_be_available_in_a_channel_that_does_not_exist(_app: Application) -> laravel::Result<()> {
    let missing_id = Channel::query().max(Channel::id).await?.unwrap_or(0) + 1000;

    assert!(
        !category_under(None)
            .await?
            .is_available_in_channel(Some(missing_id))
            .await?
    );
    Ok(())
}
