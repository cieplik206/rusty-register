//! Port of `packages/Webkul/ImageCache/src/Exceptions`: the faults the image cache reports, and the
//! container and image driver failures behind them.

use std::fmt;

use super::FilesystemOperationFailed;

/// Port of `Webkul\ImageCache\Exceptions\InvalidTemplate`: a template entry of a theme, or of
/// `config/imagecache.php`, the image cache cannot use.
#[derive(Debug, Clone)]
pub struct InvalidTemplate {
    message: String,
}

impl InvalidTemplate {
    /// `new InvalidTemplate($themeCode, $name, $reason)`: "Image template [{name}] of {owner} is
    /// invalid: {reason}.", the owner `config/imagecache.php` when no theme is given.
    pub fn new(theme_code: Option<&str>, name: &str, reason: &str) -> Self {
        let owner = match theme_code {
            None => "config/imagecache.php".to_owned(),
            Some(theme_code) => format!("theme [{theme_code}]"),
        };

        Self {
            message: format!("Image template [{name}] of {owner} is invalid: {reason}."),
        }
    }

    /// `getMessage()`.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for InvalidTemplate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for InvalidTemplate {}

/// `UnprocessableImage::context()`: which image, template and theme failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnprocessableImageContext {
    pub template: String,
    pub filename: String,
    pub theme: Option<String>,
    pub mime: String,
}

/// Port of `Webkul\ImageCache\Exceptions\UnprocessableImage`: a stored image of a type the image
/// driver processes that still failed to process.
#[derive(Debug)]
pub struct UnprocessableImage {
    message: String,
    context: UnprocessableImageContext,
    previous: laravel::Error,
}

impl UnprocessableImage {
    /// `new UnprocessableImage($template, $filename, $themeCode, $mime, $previous)`: "Image
    /// [{filename}] could not be processed through template [{template}]: {reason}.", the reason
    /// the failure's message, or the basename of its type when it carries none.
    pub fn new(template: &str, filename: &str, theme_code: Option<&str>, mime: &str, previous: laravel::Error) -> Self {
        let reason = reason(&previous.to_string(), || class_basename(previous.type_name()));

        Self {
            message: format!("Image [{filename}] could not be processed through template [{template}]: {reason}."),
            context: UnprocessableImageContext {
                template: template.to_owned(),
                filename: filename.to_owned(),
                theme: theme_code.map(str::to_owned),
                mime: mime.to_owned(),
            },
            previous,
        }
    }

    /// `getMessage()`.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// `getPrevious()`: the failure behind it.
    pub fn previous(&self) -> &laravel::Error {
        &self.previous
    }

    /// `throttleKey()`: the template, theme, type and kind of failure, never the file.
    pub fn throttle_key(&self) -> String {
        [
            std::any::type_name::<Self>(),
            &self.context.template,
            self.context.theme.as_deref().unwrap_or_default(),
            &self.context.mime,
            self.previous.type_name(),
        ]
        .join("|")
    }

    /// `context()`.
    pub fn context(&self) -> &UnprocessableImageContext {
        &self.context
    }
}

impl fmt::Display for UnprocessableImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for UnprocessableImage {}

/// `UnreadableImage::context()`: which image, disk and operation failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadableImageContext {
    pub disk: String,
    pub path: String,
    pub operation: String,
}

/// Port of `Webkul\ImageCache\Exceptions\UnreadableImage`: an image a disk failed to read, or
/// failed to say whether it holds.
#[derive(Debug)]
pub struct UnreadableImage {
    message: String,
    context: UnreadableImageContext,
    previous: FilesystemOperationFailed,
}

impl UnreadableImage {
    /// `new UnreadableImage($disk, $path, $failure)`: "Image [{path}] could not be read from disk
    /// [{disk}]: {reason}.".
    pub fn new(disk: &str, path: &str, failure: FilesystemOperationFailed) -> Self {
        let reason = reason(&failure.to_string(), || "FilesystemOperationFailed".to_owned());

        Self {
            message: format!("Image [{path}] could not be read from disk [{disk}]: {reason}."),
            context: UnreadableImageContext {
                disk: disk.to_owned(),
                path: path.to_owned(),
                operation: failure.operation().to_owned(),
            },
            previous: failure,
        }
    }

    /// `getMessage()`.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// `getPrevious()`: the disk's failure.
    pub fn previous(&self) -> &FilesystemOperationFailed {
        &self.previous
    }

    /// `throttleKey()`: the disk and the operation that failed, never the path.
    pub fn throttle_key(&self) -> String {
        [
            std::any::type_name::<Self>(),
            &self.context.disk,
            self.previous.operation(),
        ]
        .join("|")
    }

    /// `context()`.
    pub fn context(&self) -> &UnreadableImageContext {
        &self.context
    }
}

impl fmt::Display for UnreadableImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for UnreadableImage {}

/// `Illuminate\Contracts\Container\BindingResolutionException`: the container could not build a
/// class, naming what its constructor asks for.
#[derive(Debug, Clone, thiserror::Error)]
#[error("{0}")]
pub struct BindingResolution(pub String);

/// `Illuminate\Image\ImageException`: the image driver could not decode or encode an image.
#[derive(Debug, Clone, thiserror::Error)]
#[error("{0}")]
pub struct ImageException(pub String);

/// `rtrim($message, '.!? ') ?: class_basename($exception)`: a failure's message without its
/// closing punctuation, or the basename of its type when it carries none.
fn reason(message: &str, basename: impl FnOnce() -> String) -> String {
    let trimmed = message.trim_end_matches(['.', '!', '?', ' ']);

    if trimmed.is_empty() {
        basename()
    } else {
        trimmed.to_owned()
    }
}

/// `class_basename($class)`: the last segment of a type's path, without its generic arguments.
fn class_basename(type_name: &str) -> String {
    let path = type_name.split('<').next().unwrap_or(type_name);

    path.rsplit("::").next().unwrap_or(path).to_owned()
}
