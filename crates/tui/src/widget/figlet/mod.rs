//! `Symfony\Component\Tui\Widget\Figlet`: `FIGlet` fonts, which render text
//! as large ASCII art.
//!
//! Upstream: none

pub mod figlet_font;
pub mod figlet_renderer;
pub mod font_registry;

pub use figlet_font::FigletFont;
pub use figlet_renderer::FigletRenderer;
pub use font_registry::FontRegistry;
