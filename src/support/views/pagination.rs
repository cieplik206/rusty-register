//! `$paginator->links()` of a `LengthAwarePaginator`: the storefront's
//! `Paginator::defaultView('shop::partials.pagination')`, given the paginator and the
//! `UrlWindow` elements. A handler hands the page's numbers and URLs to the view through
//! [`pagination_data`], and the converted view calls `pagination_links(...)` on them.

use std::sync::Arc;

use laravel::pagination::Paginator;
use minijinja::value::{Object, Value};
use minijinja::{Error, ErrorKind, State};
use serde_json::json;

/// `$paginator->onEachSide`, Laravel's default.
const ON_EACH_SIDE: u64 = 3;

/// What `links()` and the pagination view read of `paginator`, holding `count` items on its page.
pub fn pagination_data<T>(paginator: &Paginator<T>) -> serde_json::Value {
    let current_page = paginator.current_page();
    let last_page = paginator.last_page();
    let count = paginator.items().len() as u64;

    let first_item = (count > 0).then(|| (current_page - 1) * paginator.per_page() + 1);

    let elements: Vec<serde_json::Value> = url_window(current_page, last_page)
        .into_iter()
        .map(|element| match element {
            Element::Dots => json!("..."),
            Element::Pages(pages) => serde_json::Value::Object(
                pages
                    .map(|page| (page.to_string(), json!(paginator.url(page))))
                    .collect(),
            ),
        })
        .collect();

    json!({
        "total": paginator.total(),
        "per_page": paginator.per_page(),
        "current_page": current_page,
        "last_page": last_page,
        "first_item": first_item,
        "last_item": first_item.map(|first| first + count - 1),
        "previous_page_url": paginator.previous_page_url(),
        "next_page_url": paginator.next_page_url(),
        "elements": elements,
    })
}

enum Element {
    Dots,
    Pages(std::ops::RangeInclusive<u64>),
}

/// `UrlWindow::make($paginator)` as `Paginator::elements()` lays it out: every page when there are
/// few, else the start, the pages around the current one and the finish, with `...` between.
fn url_window(current: u64, last: u64) -> Vec<Element> {
    if last < ON_EACH_SIDE * 2 + 8 {
        return vec![Element::Pages(1..=last)];
    }

    let window = ON_EACH_SIDE + 4;
    let start = || Element::Pages(1..=2);
    let finish = || Element::Pages(last - 1..=last);

    if current <= window {
        vec![Element::Pages(1..=window + ON_EACH_SIDE), Element::Dots, finish()]
    } else if current > last - window {
        vec![
            start(),
            Element::Dots,
            Element::Pages(last - (window + ON_EACH_SIDE - 1)..=last),
        ]
    } else {
        vec![
            start(),
            Element::Dots,
            Element::Pages(current - ON_EACH_SIDE..=current + ON_EACH_SIDE),
            Element::Dots,
            finish(),
        ]
    }
}

/// `$paginator->links()`: the pagination view, rendered for the [`pagination_data`] given.
pub fn pagination_links(state: &State, data: Value) -> Result<Value, Error> {
    let elements = data.get_attr("elements")?;

    let html = super::composed_template(state.env(), "shop::partials.pagination")?.render(minijinja::context! {
        paginator => Value::from_object(PaginatorObject(data)),
        elements => elements,
    })?;

    Ok(Value::from_safe_string(html))
}

/// The `LengthAwarePaginator` methods the pagination view calls.
#[derive(Debug)]
struct PaginatorObject(Value);

impl Object for PaginatorObject {
    fn call_method(self: &Arc<Self>, _state: &State<'_, '_>, method: &str, _args: &[Value]) -> Result<Value, Error> {
        let attr = |name: &str| self.0.get_attr(name);
        let number = |name: &str| attr(name).ok().and_then(|value| value.as_i64()).unwrap_or_default();

        Ok(match method {
            "hasPages" => Value::from(number("current_page") != 1 || number("current_page") < number("last_page")),
            "onFirstPage" => Value::from(number("current_page") <= 1),
            "hasMorePages" => Value::from(number("current_page") < number("last_page")),
            "currentPage" => attr("current_page")?,
            "lastPage" => attr("last_page")?,
            "perPage" => attr("per_page")?,
            "total" => attr("total")?,
            "firstItem" => attr("first_item")?,
            "lastItem" => attr("last_item")?,
            "previousPageUrl" => attr("previous_page_url")?,
            "nextPageUrl" => attr("next_page_url")?,
            _ => {
                return Err(Error::new(
                    ErrorKind::UnknownMethod,
                    format!("the paginator has no method {method}"),
                ));
            }
        })
    }
}
