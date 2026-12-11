//! Port of `packages/Webkul/Category/tests/Unit/CategoryTimestampCascadeTest.php`.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use app::models::category::Category;
use app::support::core;
use laravel::db::{self, col, values};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Dates;

/// `categoryChain($depth)`: a chain of categories of the depth under the current channel's root,
/// outermost last.
async fn category_chain(depth: usize) -> laravel::Result<Vec<u32>> {
    let mut parent_id = core::load()
        .await?
        .current_channel()
        .and_then(|channel| channel.root_category_id)
        .ok_or_else(|| laravel::Error::msg("The current channel has no root category."))?;

    let mut chain = Vec::new();

    for _ in 0..depth {
        parent_id = create!(Category::factory() { parent_id: parent_id }).await?.id;
        chain.push(parent_id);
    }

    Ok(chain)
}

/// `datedBack($categoryIds)`: the categories dated back a day, to the start of the second, so a
/// timestamp that moves is visible within the same second. Returns the date they were given.
async fn dated_back(category_ids: &[u32]) -> laravel::Result<String> {
    let past = laravel::now().minus(1.day()).format("%Y-%m-%d %H:%M:%S").to_string();

    db::table("categories")
        .filter(col("id").is_in(category_ids.to_vec()))
        .update(values! { updated_at: past.clone() })
        .await?;

    Ok(past)
}

/// `updatedAtOf($categoryIds)`: the `updated_at` of each category, keyed by id.
async fn updated_at_of(category_ids: &[u32]) -> laravel::Result<BTreeMap<u32, String>> {
    let categories = Category::query()
        .filter(Category::id.is_in(category_ids.to_vec()))
        .get()
        .await?;

    Ok(categories
        .into_iter()
        .map(|category| {
            let updated_at = category
                .updated_at
                .map(|updated_at| updated_at.format("%Y-%m-%d %H:%M:%S").to_string())
                .unwrap_or_default();
            (category.id, updated_at)
        })
        .collect())
}

/// `statementsWhileSaving($category)`: the category saved, and the statements that ran, so the cost
/// of the cascade is measurable.
async fn statements_while_saving(mut category: Category) -> laravel::Result<Vec<String>> {
    let statements = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&statements);

    db::listen(move |query| {
        recorded
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(query.sql.to_string());
    });

    category.save().await?;

    let statements = statements.lock().unwrap_or_else(PoisonError::into_inner).clone();
    Ok(statements)
}

// Descendant Timestamps

#[laravel::test]
async fn should_move_the_last_modified_date_of_every_descendant_when_an_ancestor_is_saved(
    _app: Application,
) -> laravel::Result<()> {
    let chain = category_chain(3).await?;
    let (parent_id, child_id, grand_child_id) = (chain[0], chain[1], chain[2]);

    let past = dated_back(&[child_id, grand_child_id]).await?;

    Category::query().find_or_fail(parent_id).await?.save().await?;

    for updated_at in updated_at_of(&[child_id, grand_child_id]).await?.values() {
        assert_ne!(updated_at, &past);
    }
    Ok(())
}

#[laravel::test]
async fn should_reach_a_descendant_several_levels_down_not_only_the_direct_children(
    _app: Application,
) -> laravel::Result<()> {
    let chain = category_chain(4).await?;

    let descendants = &chain[1..];

    let past = dated_back(descendants).await?;

    Category::query().find_or_fail(chain[0]).await?.save().await?;

    for (id, updated_at) in updated_at_of(descendants).await? {
        assert_ne!(updated_at, past, "category {id} was left behind");
    }
    Ok(())
}

#[laravel::test]
async fn should_leave_a_sibling_subtree_alone(_app: Application) -> laravel::Result<()> {
    let branch = category_chain(2).await?;
    let sibling = category_chain(2).await?;

    let past = dated_back(&[branch.clone(), sibling.clone()].concat()).await?;

    Category::query().find_or_fail(branch[0]).await?.save().await?;

    assert_ne!(updated_at_of(&[branch[1]]).await?[&branch[1]], past);
    for updated_at in updated_at_of(&sibling).await?.values() {
        assert_eq!(updated_at, &past);
    }
    Ok(())
}

#[laravel::test]
async fn should_leave_every_other_category_alone_when_a_leaf_is_saved(_app: Application) -> laravel::Result<()> {
    let branch = category_chain(2).await?;

    let past = dated_back(&branch).await?;

    Category::query().find_or_fail(branch[1]).await?.save().await?;

    assert_eq!(updated_at_of(&[branch[0]]).await?[&branch[0]], past);
    Ok(())
}

// Cost Of The Cascade

#[laravel::test]
async fn should_touch_the_whole_subtree_in_one_statement_rather_than_one_per_descendant(
    _app: Application,
) -> laravel::Result<()> {
    let shallow = category_chain(2).await?;
    let deep = category_chain(6).await?;

    dated_back(&[shallow.clone(), deep.clone()].concat()).await?;

    let count_updates = |statements: &[String]| {
        statements
            .iter()
            .filter(|sql| sql.to_lowercase().starts_with("update"))
            .count()
    };

    let shallow_updates =
        count_updates(&statements_while_saving(Category::query().find_or_fail(shallow[0]).await?).await?);
    let deep_updates = count_updates(&statements_while_saving(Category::query().find_or_fail(deep[0]).await?).await?);

    assert_eq!(deep_updates, shallow_updates);
    assert!(deep_updates <= 2);
    Ok(())
}
