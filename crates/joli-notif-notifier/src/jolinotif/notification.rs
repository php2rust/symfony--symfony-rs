//! Port of Joli\JoliNotif\Notification.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_finder::fs::realpath;

use super::OperatingSystem;

/// `class Notification`.
#[derive(Debug, Clone, Default)]
pub struct Notification {
    title: Option<String>,
    body: Option<String>,
    icon: Option<String>,
    options: PhpArray,
}

impl Notification {
    /// `new Notification()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `getTitle()`.
    #[must_use]
    pub fn get_title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// `setTitle($title)`.
    #[must_use]
    pub fn set_title(mut self, title: &str) -> Self {
        self.title = Some(title.to_owned());
        self
    }

    /// `getBody()`.
    #[must_use]
    pub fn get_body(&self) -> Option<&str> {
        self.body.as_deref()
    }

    /// `setBody($body)`.
    #[must_use]
    pub fn set_body(mut self, body: &str) -> Self {
        self.body = Some(body.to_owned());
        self
    }

    /// `getIcon()`: an absolute path.
    #[must_use]
    pub fn get_icon(&self) -> Option<&str> {
        self.icon.as_deref()
    }

    /// `setIcon($icon)`: no icon when the file does not exist.
    #[must_use]
    pub fn set_icon(self, icon: &str) -> Self {
        self.set_icon_on(icon, OperatingSystem::current())
    }

    fn set_icon_on(mut self, icon: &str, system: OperatingSystem) -> Self {
        self.icon = if system == OperatingSystem::WindowsSubsystemForLinux {
            Some(windows_path(icon))
        } else {
            realpath(icon.as_bytes()).and_then(|path| String::from_utf8(path).ok())
        };
        self
    }

    /// `getOption($key)`.
    #[must_use]
    pub fn get_option(&self, key: &str) -> Option<&Value> {
        self.options.get(&Key::from(key))
    }

    /// `addOption($key, $option)`: a string or an integer.
    #[must_use]
    pub fn add_option(mut self, key: &str, option: impl Into<Value>) -> Self {
        self.options.insert(key, option.into());
        self
    }
}

/// `preg_replace('/^\/mnt\/([a-z])\//', '$1:\\', $icon, 1)`.
fn windows_path(path: &str) -> String {
    let drive = path
        .strip_prefix("/mnt/")
        .and_then(|rest| rest.split_once('/'))
        .filter(|(drive, _)| matches!(drive.as_bytes(), [b'a'..=b'z']));
    drive.map_or_else(
        || path.to_owned(),
        |(drive, rest)| format!("{drive}:\\{rest}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_of_a_windows_drive() {
        let icon = |path| {
            Notification::new()
                .set_icon_on(path, OperatingSystem::WindowsSubsystemForLinux)
                .icon
        };
        assert_eq!(Some("c:\\a/b.png".to_owned()), icon("/mnt/c/a/b.png"));
        assert_eq!(Some("/mnt/cd/b.png".to_owned()), icon("/mnt/cd/b.png"));
        assert_eq!(Some("/home/b.png".to_owned()), icon("/home/b.png"));
    }
}
