//! Port of Symfony\Component\Notifier\Bridge\Discord\Embeds\DiscordEmbed.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/discord-notifier Embeds/DiscordEmbed.php

symfony_notifier::array_builder! {
    /// `class DiscordEmbed`.
    pub struct DiscordEmbed = "Symfony\\Component\\Notifier\\Bridge\\Discord\\Embeds\\DiscordEmbed";
    /// `title($title)`.
    title("title": &str);
    /// `description($description)`.
    description("description": &str);
    /// `url($url)`.
    url("url": &str);
    /// `color($color)`.
    color("color": i64);
}

impl super::DiscordEmbedInterface for DiscordEmbed {
    fn to_array(&self) -> php_value::PhpArray {
        self.array()
    }
}

impl DiscordEmbed {
    /// `timestamp($timestamp)`: the date as `DateTimeInterface::ISO8601`.
    #[must_use]
    pub fn timestamp(self, timestamp: &php_value::datetime::DateTimeImmutable) -> Self {
        self.set(
            "timestamp",
            php_value::Value::from(timestamp.format("Y-m-d\\TH:i:sO")),
        )
    }

    /// `footer($footer)`.
    #[must_use]
    pub fn footer(self, footer: &super::DiscordFooterEmbedObject) -> Self {
        self.set("footer", php_value::Value::Array(footer.array()))
    }

    /// `thumbnail($thumbnail)`.
    #[must_use]
    pub fn thumbnail(self, thumbnail: &super::DiscordMediaEmbedObject) -> Self {
        self.set("thumbnail", php_value::Value::Array(thumbnail.array()))
    }

    /// `image($image)`.
    #[must_use]
    pub fn image(self, image: &super::DiscordMediaEmbedObject) -> Self {
        self.set("image", php_value::Value::Array(image.array()))
    }

    /// `author($author)`.
    #[must_use]
    pub fn author(self, author: &super::DiscordAuthorEmbedObject) -> Self {
        self.set("author", php_value::Value::Array(author.array()))
    }

    /// `addField($field)`.
    #[must_use]
    pub fn add_field(mut self, field: &super::DiscordFieldEmbedObject) -> Self {
        push(
            self.options_mut(),
            "fields",
            php_value::Value::Array(field.array()),
        );
        self
    }
}

/// `$options[$key][] = $value` (`$options[$key]` starts as `[]`).
pub(crate) fn push(options: &mut php_value::PhpArray, key: &str, value: php_value::Value) {
    let key = php_value::Key::from(key);
    let mut list = match options.get(&key) {
        Some(php_value::Value::Array(list)) => list.clone(),
        _ => php_value::PhpArray::new(),
    };
    // Appending to a PHP array fails only past the last integer key.
    let _ = list.push(value);
    options.insert(key, php_value::Value::Array(list));
}
