//! Port of `tests/Datasets`: the shared Pest datasets, as `(case name, values)` tables a test
//! loops over.

/// `customer groups`: the seeded customer groups a promotion can target, with the group a shopper
/// must belong to to receive it; `None` browses the storefront as a guest.
pub const CUSTOMER_GROUPS: [(&str, &[u32], Option<u32>); 4] = [
    ("every customer group", &[1, 2, 3], None),
    ("guests only", &[1], None),
    ("general customers only", &[2], Some(2)),
    ("wholesale customers only", &[3], Some(3)),
];

/// `product types`: every product type the storefront can sell.
pub const PRODUCT_TYPES: [&str; 6] = ["simple", "virtual", "downloadable", "configurable", "grouped", "bundle"];

/// `stockable product types`: the types that need a shipping address and method before an order
/// can be placed.
pub const STOCKABLE_PRODUCT_TYPES: [&str; 4] = ["simple", "configurable", "grouped", "bundle"];

/// `non-stockable product types`: the types that skip shipping altogether.
pub const NON_STOCKABLE_PRODUCT_TYPES: [&str; 2] = ["virtual", "downloadable"];

/// `shoppers`: the two kinds of storefront visitor a checkout step must serve, and whether each
/// is signed in.
pub const SHOPPERS: [(&str, bool); 2] = [("guest", false), ("signed-in customer", true)];

/// `special price windows`: a special price of 800 on a product priced at 1000, with the days from
/// today its window opens and closes, and the price the shopper is charged as a result.
pub const SPECIAL_PRICE_WINDOWS: [(&str, Option<i64>, Option<i64>, f64); 4] = [
    ("inside its date range", Some(-1), Some(30), 800.0),
    ("after its date range ended", Some(-30), Some(-1), 1000.0),
    ("before its date range starts", Some(1), Some(30), 1000.0),
    ("with no date range", None, None, 800.0),
];
