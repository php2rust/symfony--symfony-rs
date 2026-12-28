//! The `PhpObject` side of this crate's token classes.
//!
//! Upstream: none

/// Implements `PhpObject` for a token class: its name, its parents and
/// interfaces, the methods PHP code calls, and `__serialize()`.
macro_rules! token_php_object {
    ($type:ty, $class:expr, [$($parent:expr),* $(,)?], $firewall:expr) => {
        impl php2rs_compatibility_tools::value::PhpObject for $type {
            fn class(&self) -> &str {
                $class
            }

            fn properties(&self) -> php2rs_compatibility_tools::value::PhpArray {
                $crate::authentication::token::TokenInterface::serialize_data(self)
            }

            fn magic_serialize(&self) -> Option<php2rs_compatibility_tools::value::PhpArray> {
                Some($crate::authentication::token::TokenInterface::serialize_data(self))
            }

            fn to_php_string(&self) -> Option<php2rs_compatibility_tools::value::PhpString> {
                Some($crate::authentication::token::TokenInterface::to_string(self).into())
            }

            fn instance_of(&self, class: &str) -> bool {
                let class = class.trim_start_matches('\\');
                [
                    $($parent,)*
                    $crate::authentication::token::token_interface::TOKEN_INTERFACE,
                    "Stringable",
                ]
                .iter()
                .any(|c| c.eq_ignore_ascii_case(class))
            }

            fn methods(&self) -> Vec<String> {
                $crate::authentication::token::abstract_token::token_methods($firewall)
            }

            fn call_method(
                &self,
                name: &str,
                arguments: &[php2rs_compatibility_tools::value::Value],
            ) -> Option<Result<php2rs_compatibility_tools::value::Value, php2rs_compatibility_tools::value::Thrown>> {
                $crate::authentication::token::abstract_token::call_token_method(self, name, arguments)
            }
        }
    };
}

pub(crate) use token_php_object;
