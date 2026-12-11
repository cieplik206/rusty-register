use app::theme::slide_schedule::{prepare, visible_images};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

#[laravel::test]
async fn cached_home_page_changes_its_slides_at_the_boundary(app: Application) -> laravel::Result<()> {
    use app::models::theme::{Section, SectionTranslation};
    use laravel::model::create;
    use laravel::time::SignedDuration;
    let now = laravel::now();
    app.travel_to(now.clone());
    let boundary = now.timestamp() + SignedDuration::from_secs(60);
    let section = create!(Section::factory(){r#type:"image_carousel",status:true}).await?;
    create!(SectionTranslation {
        section_id: section.id,
        locale: "en",
        options: json!({"images":[
        {"title":"BeforeBoundaryMarker","image":"https://example.test/early.jpg","ends_at":boundary.to_string()},
        {"title":"AfterBoundaryMarker","image":"https://example.test/late.jpg","starts_at":boundary.to_string()}]})
    })
    .await?;
    let bench = crate::support::fpc::FpcBench::new();
    bench.use_isolated_page_cache();
    let before = app.get("/").await;
    before
        .assert_ok()
        .assert_see("BeforeBoundaryMarker")
        .assert_dont_see("AfterBoundaryMarker");
    bench
        .assert_page_cached(
            &bench.page_request("/", None, None).await?,
            "home should be cached before transition",
        )
        .await?;
    app.travel_to(now + SignedDuration::from_secs(60));
    app.get("/")
        .await
        .assert_ok()
        .assert_see("AfterBoundaryMarker")
        .assert_dont_see("BeforeBoundaryMarker");
    Ok(())
}

#[laravel::test]
async fn slide_boundaries_filter_only_the_storefront_and_choose_its_nearest_cache_deadline(
    _app: Application,
) -> laravel::Result<()> {
    let mut saved = json!({"images":[
        {"title":"always"},
        {"title":"open","starts_at":"2027-01-02T10:00:00+01:00","ends_at":"2027-01-02T11:00:00+01:00"},
        {"title":"next","starts_at":"2027-01-02T11:00:00+01:00"}
    ]});
    prepare(&mut saved)?;
    let now = "2027-01-02T09:00:00Z".parse::<Timestamp>()?;
    let boundary = "2027-01-02T10:00:00Z".parse::<Timestamp>()?;
    let mut live = saved.clone();
    assert_eq!(visible_images(&mut live, now), Some(boundary));
    assert_eq!(live["images"].as_array().unwrap().len(), 2);
    assert_eq!(live["images"][1]["title"], "open");
    let mut later = saved.clone();
    assert_eq!(visible_images(&mut later, boundary), None);
    assert_eq!(later["images"][1]["title"], "next");
    assert_eq!(saved["images"].as_array().unwrap().len(), 3);
    assert!(prepare(&mut json!({"images":[{"starts_at":"invalid"}]})).is_err());
    assert!(
        prepare(&mut json!({"images":[{"starts_at":"2027-01-02T12:00:00Z","ends_at":"2027-01-02T10:00:00Z"}]}))
            .is_err()
    );
    Ok(())
}
