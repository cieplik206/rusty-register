//! Visibility windows for the individual images of a carousel, inclusive start and exclusive end.
use laravel::time::Timestamp;
use serde_json::Value;

#[derive(Clone, Copy, Debug)]
pub struct CacheUntil(pub Timestamp);

fn moment(value: &Value) -> Result<Option<Timestamp>, ()> {
    match value {
        Value::Null => Ok(None),
        Value::String(s) if s.trim().is_empty() => Ok(None),
        Value::String(s) => crate::support::php::parse_date(s)
            .map(|d| Some(d.timestamp()))
            .ok_or(()),
        _ => Err(()),
    }
}

fn window(slide: &Value) -> Result<(Option<Timestamp>, Option<Timestamp>), ()> {
    let start = moment(&slide["starts_at"])?;
    let end = moment(&slide["ends_at"])?;
    if start.zip(end).is_some_and(|(s, e)| e <= s) {
        return Err(());
    }
    Ok((start, end))
}

pub fn prepare(options: &mut Value) -> laravel::Result<()> {
    let Some(images) = options.get_mut("images") else {
        return Ok(());
    };
    let slides: Vec<_> = match images {
        Value::Array(values) => values.iter_mut().collect(),
        Value::Object(values) => values.values_mut().collect(),
        _ => return Ok(()),
    };
    for slide in slides {
        let (start, end) = window(slide).map_err(|()| {
            laravel::abort_with(
                422,
                crate::support::translator::trans("admin::app.appearance.sections.edit.invalid-schedule", &[]),
            )
        })?;
        for (key, timestamp) in [("starts_at", start), ("ends_at", end)] {
            if let Some(value) = slide.get_mut(key) {
                *value = serde_json::json!(timestamp.map(|ts| ts.to_string()));
            }
        }
    }
    Ok(())
}

/// Returns the earliest future change. Draft previews use the original unfiltered options.
pub fn visible_images(options: &mut Value, now: Timestamp) -> Option<Timestamp> {
    let images = options.get_mut("images")?;
    let mut next = None;
    let mut visible = |slide: &Value| {
        let Ok((start, end)) = window(slide) else {
            return false;
        };
        for when in [start, end].into_iter().flatten().filter(|t| *t > now) {
            next = Some(next.map_or(when, |v: Timestamp| v.min(when)));
        }
        start.is_none_or(|s| s <= now) && end.is_none_or(|e| e > now)
    };
    match images {
        Value::Array(slides) => slides.retain(&mut visible),
        Value::Object(slides) => slides.retain(|_, slide| visible(slide)),
        _ => {}
    }
    next
}
