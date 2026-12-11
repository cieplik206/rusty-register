//! Port of `packages/Webkul/Category/src/Models/Category.php`.

use laravel::db::{self, col, values};
use laravel::model::{Draft, Faker, HasMany, Hooks, IntoCreate, Relation, create, factory, model, update};
use laravel::time::Timestamp;

use super::CategoryTranslation;
use crate::models::attribute::{Attribute, AttributeOption};
use crate::support::core;

#[model(hooks)]
pub struct Category {
    pub id: u32,
    #[default]
    pub position: i32,
    pub logo_path: Option<String>,
    #[default]
    pub status: bool,
    pub display_mode: Option<String>,
    #[default]
    pub _lft: u32,
    #[default]
    pub _rgt: u32,
    pub parent_id: Option<u32>,
    pub additional: Option<serde_json::Value>,
    pub banner_path: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[has_many]
    pub translations: HasMany<CategoryTranslation>,
}

impl Category {
    /// `Category::PATH_SEPARATOR`: what separates a category from its parent in a path.
    pub const PATH_SEPARATOR: &str = " › ";

    /// `Category::PATH_DELIMITER`: what separates one category from the next where several are
    /// read together.
    pub const PATH_DELIMITER: &str = ", ";

    /// `$category->filterableAttributes`: the filterable attributes attached to the category
    /// (`category_filterable_attributes`), with their options loaded in sort order.
    pub async fn filterable_attributes(&self) -> laravel::Result<Vec<Attribute>> {
        let attached = db::table("category_filterable_attributes")
            .filter(col("category_id").eq(self.id))
            .select(["attribute_id"]);

        Attribute::query()
            .filter(Attribute::id.is_in(attached))
            .filter(Attribute::is_filterable.eq(true))
            .with(Attribute::options.query(|options| {
                options
                    .order_by(AttributeOption::sort_order)
                    .order_by(AttributeOption::id)
            }))
            .order_by(Attribute::id)
            .get()
            .await
    }

    /// Port of `Webkul\Category\Models\Category::isAvailableInChannel`: whether the category sits
    /// in the tree of the channel's root category, the current channel's when `None`.
    pub async fn is_available_in_channel(&self, channel_id: Option<u32>) -> laravel::Result<bool> {
        let core = core::load().await?;

        let channel = match channel_id {
            Some(channel_id) => core.channel_by_id(channel_id),
            None => core.current_channel(),
        };

        let Some(root_id) = channel.and_then(|channel| channel.root_category_id) else {
            return Ok(false);
        };

        let Some(root) = Category::find(root_id).await? else {
            return Ok(false);
        };

        Ok(self._lft >= root._lft && self._lft < root._rgt)
    }

    /// `$category->save()`: writes the category and runs
    /// `Webkul\Category\Observers\CategoryObserver::saved`, which touches every descendant.
    pub async fn save(&mut self) -> laravel::Result<()> {
        let mut stored = Category::find_or_fail(self.id).await?;

        update!(stored {
            position: self.position,
            logo_path: self.logo_path.clone(),
            status: self.status,
            display_mode: self.display_mode.clone(),
            parent_id: self.parent_id,
            additional: self.additional.clone(),
            banner_path: self.banner_path.clone(),
        })
        .await?;

        *self = stored;

        // `$category->descendants()->touch()`: the subtree in one statement.
        db::table("categories")
            .filter(col("_lft").gt(self._lft))
            .filter(col("_lft").le(self._rgt))
            .update(values! { updated_at: laravel::now().timestamp() })
            .await?;

        Ok(())
    }
}

impl Hooks for Category {
    /// Places the new category in the nested set, as `kalnoy/nestedset`'s `NodeTrait` does on
    /// save: the last child of its parent, or a root after the last tree.
    async fn creating(category: &mut Draft<Self>) -> laravel::Result<()> {
        let parent_id = category.get(Category::parent_id).copied().flatten();
        let lft = match parent_id {
            Some(parent_id) => {
                let cut = Category::find_or_fail(parent_id).await?._rgt;
                make_gap(cut, 2).await?;
                cut
            }
            None => Category::query().max(Category::_rgt).await?.unwrap_or(0) + 1,
        };

        category.set(Category::_lft, lft);
        category.set(Category::_rgt, lft + 1);

        Ok(())
    }
}

/// Moves the bounds at or after `cut` up by `height`, opening room for new nodes.
async fn make_gap(cut: u32, height: u32) -> laravel::Result<()> {
    db::table("categories")
        .filter(col("_lft").ge(cut))
        .update(values! { _lft: col("_lft") + height })
        .await?;
    db::table("categories")
        .filter(col("_rgt").ge(cut))
        .update(values! { _rgt: col("_rgt") + height })
        .await?;

    Ok(())
}

/// Port of `Category/src/Database/Factories/CategoryFactory.php`.
#[factory(Category)]
pub struct CategoryFactory;

impl CategoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Category> {
        create!(Category {
            status: true,
            position: fake.number(0..=9),
            parent_id: 1u32,
        })
    }

    pub fn inactive(self) -> Self {
        self.state(|category, _| category.status(false))
    }

    /// `Category::factory()->hasTranslations()`.
    pub fn has_translations(self) -> Self {
        self.has(Category::translations, CategoryTranslation::factory())
    }
}
