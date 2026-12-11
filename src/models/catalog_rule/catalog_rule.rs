//! Port of `packages/Webkul/CatalogRule/src/Models/CatalogRule.php`.

use laravel::model::{BelongsToMany, Faker, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::{Timestamp, ToSpan, civil};

use crate::events::CatalogRuleUpdated;
use crate::models::core::Channel;
use crate::models::customer::CustomerGroup;

#[model]
pub struct CatalogRule {
    pub id: u32,
    pub name: Option<String>,
    pub description: Option<String>,
    pub starts_from: Option<civil::Date>,
    pub ends_till: Option<civil::Date>,
    #[default]
    pub status: bool,
    #[default]
    pub condition_type: i8,
    pub conditions: Option<serde_json::Value>,
    #[default]
    pub end_other_rules: bool,
    pub action_type: Option<String>,
    #[default]
    pub discount_amount: Decimal,
    #[default]
    pub sort_order: u32,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to_many(table = "catalog_rule_channels")]
    pub channels: BelongsToMany<Channel>,
    #[belongs_to_many(table = "catalog_rule_customer_groups")]
    pub customer_groups: BelongsToMany<CustomerGroup>,
}

/// Port of `CatalogRule/src/Database/Factories/CatalogRuleFactory.php`.
#[factory(CatalogRule)]
pub struct CatalogRuleFactory;

impl CatalogRuleFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<CatalogRule> {
        let starts_from = fake.future_date(30.days());
        let latest_end = starts_from
            .checked_add(30.days())
            .expect("30 days after a date in the next month is a valid date");
        let ends_by = fake.date_between(starts_from, latest_end);

        create!(CatalogRule {
            starts_from: fake.past_date(1.month()),
            ends_till: fake.date_between(starts_from, ends_by),
            status: fake.boolean(50),
            name: fake.words(3),
            description: fake.sentence(),
            action_type: "by_percent",
            discount_amount: fake.decimal(1..=50, 0),
        })
    }

    /// `withIndex()`: the rule in channel 1 for customer groups 1, 2 and 3, indexed.
    pub fn with_index(self) -> Self {
        self.with_index_for(&[1], &[1, 2, 3])
    }

    /// `withIndex($channelIds, $customerGroupIds)`: syncs the rule's channels and customer groups,
    /// then dispatches `promotions.catalog_rule.update.after`, which indexes its prices. The event
    /// comes after the sync, or the indexer finds no channels and skips the products.
    pub fn with_index_for(self, channel_ids: &[u32], customer_group_ids: &[u32]) -> Self {
        let channel_ids = channel_ids.to_vec();
        let customer_group_ids = customer_group_ids.to_vec();

        self.after_creating(move |catalog_rule| {
            let channel_ids = channel_ids.clone();
            let customer_group_ids = customer_group_ids.clone();

            async move {
                catalog_rule.channels().sync(&channel_ids).await?;
                catalog_rule.customer_groups().sync(&customer_group_ids).await?;

                CatalogRuleUpdated { catalog_rule }.dispatch().await
            }
        })
    }
}
