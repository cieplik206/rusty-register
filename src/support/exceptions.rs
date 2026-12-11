//! Port of Laravel's `Exceptions` facade fake (`Exceptions::fake()`), which records every error the
//! application reports, in a request or out of one, for a test to assert on.
//!
//! The application passes every reported failure to [`record`] (a reporter registered in
//! `src/app.rs`), which keeps it while a fake is alive.

use std::error::Error as StdError;
use std::sync::{Arc, Mutex, PoisonError};

/// The errors reported so far, in the order they were reported.
type Reports = Arc<Mutex<Vec<Arc<laravel::Error>>>>;

/// The application's recorder: the reports of the fake alive in it, if any. Registered in the
/// application's configuration, so each test's application records its own.
#[derive(Debug, Default)]
pub struct Recorder {
    active: Mutex<Option<Reports>>,
}

/// The reporter the application registers: keeps a reported error while a fake is alive.
pub fn record(error: &laravel::Error) {
    let Some(reports) = active() else {
        return;
    };

    reports
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(Arc::new(error.clone()));
}

fn active() -> Option<Reports> {
    laravel::context::Context::current()?;

    let config = laravel::config();
    let recorder = config.get::<Recorder>()?;

    recorder.active.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// The recorder `Exceptions::fake()` installs for the rest of the test's application.
#[must_use = "the fake records reports only while it is alive"]
pub struct ExceptionsFake {
    reports: Reports,
}

/// `Exceptions::fake()`: records the errors the application reports instead of passing them on.
///
/// # Panics
///
/// Panics outside an application.
pub fn fake() -> ExceptionsFake {
    let config = laravel::config();
    let recorder = config
        .get::<Recorder>()
        .expect("the application registers the exceptions recorder");

    let reports = Reports::default();
    *recorder.active.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::clone(&reports));

    ExceptionsFake { reports }
}

impl Drop for ExceptionsFake {
    fn drop(&mut self) {
        if laravel::context::Context::current().is_none() {
            return;
        }

        let config = laravel::config();
        let Some(recorder) = config.get::<Recorder>() else {
            return;
        };

        let mut active = recorder.active.lock().unwrap_or_else(PoisonError::into_inner);
        if active
            .as_ref()
            .is_some_and(|reports| Arc::ptr_eq(reports, &self.reports))
        {
            *active = None;
        }
    }
}

impl ExceptionsFake {
    fn all(&self) -> Vec<Arc<laravel::Error>> {
        self.reports.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// `collect(Exceptions::reported())->whereInstanceOf(E::class)`, each read through `read`, in
    /// the order they were reported.
    pub fn reported<E, T>(&self, read: impl Fn(&E) -> T) -> Vec<T>
    where
        E: StdError + Send + Sync + 'static,
    {
        self.all()
            .iter()
            .filter_map(|error| error.downcast_ref::<E>().map(&read))
            .collect()
    }

    /// `Exceptions::assertReported(E::class)`.
    #[track_caller]
    pub fn assert_reported<E>(&self)
    where
        E: StdError + Send + Sync + 'static,
    {
        assert!(
            !self.reported(|_: &E| ()).is_empty(),
            "the expected [{}] exception was not reported; reported: {}",
            std::any::type_name::<E>(),
            self.summary()
        );
    }

    /// `Exceptions::assertReported(fn (E $exception) => ...)`.
    #[track_caller]
    pub fn assert_reported_where<E>(&self, check: impl Fn(&E) -> bool)
    where
        E: StdError + Send + Sync + 'static,
    {
        assert!(
            self.reported(check).into_iter().any(|matched| matched),
            "the expected [{}] exception was not reported; reported: {}",
            std::any::type_name::<E>(),
            self.summary()
        );
    }

    /// `Exceptions::assertNothingReported()`.
    #[track_caller]
    pub fn assert_nothing_reported(&self) {
        assert!(
            self.all().is_empty(),
            "the following exceptions were reported: {}",
            self.summary()
        );
    }

    fn summary(&self) -> String {
        let reported: Vec<String> = self
            .all()
            .iter()
            .map(|error| format!("[{}] {error}", error.type_name()))
            .collect();

        if reported.is_empty() {
            "none".to_owned()
        } else {
            reported.join(", ")
        }
    }
}
