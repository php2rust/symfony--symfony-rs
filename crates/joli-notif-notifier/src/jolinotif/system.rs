//! What the drivers ask jolicode/php-os-helper.
//!
//! Upstream: none

use std::sync::LazyLock;

/// The operating system, as far as the drivers need it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperatingSystem {
    /// `OsHelper::isWindows()`. Rust programs need Windows 10 or higher.
    Windows,
    /// `OsHelper::isWindowsSubsystemForLinux()`.
    WindowsSubsystemForLinux,
    /// `OsHelper::isMacOS()`. Rust programs need macOS 11 or higher.
    MacOs,
    /// Another Unix.
    Unix,
}

impl OperatingSystem {
    /// The system of this process.
    #[must_use]
    pub fn current() -> Self {
        static CURRENT: LazyLock<OperatingSystem> = LazyLock::new(|| {
            if cfg!(windows) {
                OperatingSystem::Windows
            } else if cfg!(target_os = "macos") {
                OperatingSystem::MacOs
            } else if is_kernel_of_microsoft() && !is_docker() {
                OperatingSystem::WindowsSubsystemForLinux
            } else {
                OperatingSystem::Unix
            }
        });
        *CURRENT
    }
}

/// `str_contains(strtolower(php_uname()), 'microsoft')`.
fn is_kernel_of_microsoft() -> bool {
    std::fs::read_to_string("/proc/version")
        .is_ok_and(|version| version.to_lowercase().contains("microsoft"))
}

/// `OsHelper::isDocker()`.
fn is_docker() -> bool {
    std::path::Path::new("/.dockerenv").exists()
        || std::fs::read_to_string("/proc/self/cgroup")
            .is_ok_and(|groups| groups.contains("docker"))
}
