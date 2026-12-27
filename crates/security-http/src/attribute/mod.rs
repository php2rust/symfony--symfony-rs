//! The attributes of controllers and their arguments.
//!
//! Upstream: none

pub mod current_user;
pub mod firewall_listener_order;
pub mod is_csrf_token_valid;
pub mod is_granted;
pub mod is_granted_context;

pub use current_user::CurrentUser;
pub use firewall_listener_order::FirewallListenerOrder;
pub use is_csrf_token_valid::IsCsrfTokenValid;
pub use is_granted::IsGranted;
pub use is_granted_context::IsGrantedContext;

/// The `$methods` of an attribute: split at the commas, upper-cased, and
/// `HEAD` added when `GET` is one.
fn methods<S: AsRef<str>>(methods: impl IntoIterator<Item = S>) -> Vec<String> {
    let space = |c: char| c.is_ascii_whitespace() || c == '\x0B';
    let mut split = Vec::new();
    for method in methods {
        let method = method.as_ref().to_ascii_uppercase();
        // preg_split('/\s*,\s*/', $method)
        let parts: Vec<&str> = method.split(',').collect();
        let last = parts.len() - 1;
        split.extend(parts.iter().enumerate().map(|(i, part)| {
            let part = if i == 0 {
                part
            } else {
                part.trim_start_matches(space)
            };
            let part = if i == last {
                part
            } else {
                part.trim_end_matches(space)
            };
            part.to_owned()
        }));
    }
    if split.iter().any(|method| method == "GET") {
        split.push("HEAD".to_owned());
    }
    split
}
