//! Port of Symfony\Component\Translation\DataCollector\TranslationDataCollector.php:
//! the translator's locale, fallback locales and global parameters, and,
//! late, the messages a [`DataCollectorTranslator`] collected, merged per
//! locale, domain and id, with the count of each state.
//!
//! Upstream's `sanitizeCollectedMessages()` writes the sanitized
//! translation to the input array it then unsets, so the messages keep
//! their translation as it is; `sanitizeString()` has no visible effect
//! and is not ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation DataCollector/TranslationDataCollector.php

use std::sync::Arc;

use php_value::{Key, PhpArray, PhpString, Thrown, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::data_collector::DataCollector;
use symfony_http_kernel::data_collector::data_collector_interface::DataCollectorInterface;
use symfony_http_kernel::data_collector::late_data_collector_interface::LateDataCollectorInterface;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::profiler::ProfiledCollector;
use symfony_translation_contracts::TranslatorInterface;
use symfony_var_dumper::Data;

use crate::data_collector_translator::{
    DataCollectorTranslator, MESSAGE_DEFINED, MESSAGE_EQUALS_FALLBACK, MESSAGE_MISSING,
    TranslatorBag,
};

/// `TranslationDataCollector`.
#[derive(Clone)]
pub struct TranslationDataCollector {
    base: DataCollector,
    /// `None` for a collector read back from a storage.
    translator: Option<Arc<DataCollectorTranslator>>,
}

impl std::fmt::Debug for TranslationDataCollector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TranslationDataCollector")
            .field("data", &self.base.data)
            .finish_non_exhaustive()
    }
}

/// `$array[$key] ?? null`.
fn entry<'a>(array: &'a PhpArray, key: &str) -> Option<&'a Value> {
    array.get(&Key::from(key))
}

impl TranslationDataCollector {
    /// `TranslationDataCollector::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Translation\\DataCollector\\TranslationDataCollector";

    /// `new TranslationDataCollector($translator)`.
    pub fn new(translator: Arc<DataCollectorTranslator>) -> Self {
        Self {
            base: DataCollector::new(),
            translator: Some(translator),
        }
    }

    /// The collector made again from its `__serialize()` data (a profile
    /// read back from a storage).
    pub fn from_serialized(data: &PhpArray) -> Self {
        let mut base = DataCollector::new();
        base.unserialize(data);
        Self {
            base,
            translator: None,
        }
    }

    /// `$this->data[$key] ?? null`, on the array or the `Data` of a clone.
    fn data(&self, key: &Key) -> Value {
        match &self.base.data {
            Value::Array(data) => data.get(key).cloned().unwrap_or(Value::Null),
            data => Data::from_value(data).map_or(Value::Null, |data| data.get(key)),
        }
    }

    fn count(&self, state: i64) -> i64 {
        match self.data(&Key::Int(state)) {
            Value::Null => 0,
            count => php_value::ops::to_int(&count),
        }
    }

    /// `getMessages()`: the merged messages (a `Data` after
    /// `lateCollect()`), or `[]`.
    pub fn get_messages(&self) -> Value {
        match self.data(&Key::from("messages")) {
            Value::Null => Value::Array(PhpArray::new()),
            messages => messages,
        }
    }

    /// `getCountMissings()`.
    pub fn get_count_missings(&self) -> i64 {
        self.count(MESSAGE_MISSING)
    }

    /// `getCountFallbacks()`.
    pub fn get_count_fallbacks(&self) -> i64 {
        self.count(MESSAGE_EQUALS_FALLBACK)
    }

    /// `getCountDefines()`.
    pub fn get_count_defines(&self) -> i64 {
        self.count(MESSAGE_DEFINED)
    }

    /// `getLocale()`: `null` when empty.
    pub fn get_locale(&self) -> Option<PhpString> {
        let locale = self.data(&Key::from("locale"));
        if locale.is_truthy() {
            locale.to_php_string()
        } else {
            None
        }
    }

    /// `getFallbackLocales()`: `[]` when there are none.
    pub fn get_fallback_locales(&self) -> Value {
        let locales = self.data(&Key::from("fallback_locales"));
        let count = match &locales {
            Value::Array(locales) => locales.len(),
            other => Data::from_value(other)
                .and_then(|data| data.count().ok())
                .and_then(|count| usize::try_from(count).ok())
                .unwrap_or(0),
        };
        if count > 0 {
            locales
        } else {
            Value::Array(PhpArray::new())
        }
    }

    /// `getGlobalParameters()`.
    pub fn get_global_parameters(&self) -> Value {
        match self.data(&Key::from("global_parameters")) {
            Value::Null => Value::Array(PhpArray::new()),
            parameters => parameters,
        }
    }

    /// `sanitizeCollectedMessages($messages)`: by locale, domain and id,
    /// with the count and the list of non-empty parameters.
    fn sanitize_collected_messages(messages: &PhpArray) -> PhpArray {
        let mut result = PhpArray::new();
        for message in messages.values() {
            let Some(message) = message.as_array() else {
                continue;
            };
            let mut message_id = Vec::new();
            for part in ["locale", "domain", "id"] {
                if let Some(text) = entry(message, part).and_then(Value::to_php_string) {
                    message_id.extend_from_slice(text.as_bytes());
                }
            }
            let message_id = Key::from_bytes(&message_id);
            let parameters = entry(message, "parameters").cloned().unwrap_or(Value::Null);
            match result.get(&message_id).and_then(Value::as_array).cloned() {
                None => {
                    let mut message = message.clone();
                    message.insert("count", Value::Int(1));
                    let list = if parameters.is_truthy() {
                        PhpArray::list([parameters])
                    } else {
                        PhpArray::new()
                    };
                    message.insert("parameters", Value::Array(list));
                    result.insert(message_id, Value::Array(message));
                }
                Some(mut existing) => {
                    if parameters.is_truthy() {
                        let mut list = entry(&existing, "parameters")
                            .and_then(Value::as_array)
                            .cloned()
                            .unwrap_or_default();
                        // `$a[] = ...` does nothing when the next index is taken.
                        let _ = list.push(parameters);
                        existing.insert("parameters", Value::Array(list));
                    }
                    let count = entry(&existing, "count").map_or(0, php_value::ops::to_int);
                    existing.insert("count", Value::Int(count.saturating_add(1)));
                    result.insert(message_id, Value::Array(existing));
                }
            }
        }
        result
    }

    /// `computeCount($messages)`.
    fn compute_count(messages: &PhpArray) -> PhpArray {
        let mut count = PhpArray::new();
        for state in [MESSAGE_DEFINED, MESSAGE_MISSING, MESSAGE_EQUALS_FALLBACK] {
            count.insert(Key::Int(state), Value::Int(0));
        }
        for message in messages.values() {
            let state = message
                .as_array()
                .and_then(|m| entry(m, "state"))
                .map_or(0, php_value::ops::to_int);
            let current = count
                .get(&Key::Int(state))
                .map_or(0, php_value::ops::to_int);
            count.insert(Key::Int(state), Value::Int(current.saturating_add(1)));
        }
        count
    }
}

impl LateDataCollectorInterface for TranslationDataCollector {
    fn late_collect(&mut self) {
        let Some(translator) = &self.translator else {
            return;
        };
        let messages = Self::sanitize_collected_messages(&translator.get_collected_messages());
        let mut data = match &self.base.data {
            Value::Array(data) => data.clone(),
            _ => PhpArray::new(),
        };
        // `$this->data += $this->computeCount($messages)`.
        for (state, count) in Self::compute_count(&messages).iter() {
            if data.get(state).is_none() {
                data.insert(state.clone(), count.clone());
            }
        }
        data.insert("messages", Value::Array(messages));
        let cloned = self.base.clone_var(&Value::Array(data));
        self.base.data = cloned.to_value();
    }
}

impl DataCollectorInterface for TranslationDataCollector {
    fn collect(
        &mut self,
        _request: &Request,
        _response: &Response,
        _exception: Option<&Throwable>,
    ) {
        let Some(translator) = &self.translator else {
            return;
        };
        let mut data = match &self.base.data {
            Value::Array(data) => data.clone(),
            _ => PhpArray::new(),
        };
        data.insert("locale", Value::from(translator.get_locale()));
        let fallback_locales =
            TranslatorBag::get_fallback_locales(translator.as_ref()).unwrap_or_default();
        data.insert(
            "fallback_locales",
            Value::Array(PhpArray::list(
                fallback_locales.into_iter().map(Value::from),
            )),
        );
        data.insert(
            "global_parameters",
            Value::Array(
                TranslatorBag::get_global_parameters(translator.as_ref()).unwrap_or_default(),
            ),
        );
        self.base.data = Value::Array(data);
    }

    fn get_name(&self) -> String {
        "translation".to_owned()
    }

    fn reset(&mut self) {
        self.base.data = Value::Array(PhpArray::new());
    }
}

impl ProfiledCollector for TranslationDataCollector {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn template_methods(&self) -> Vec<&'static str> {
        vec![
            "getMessages",
            "getCountMissings",
            "getCountFallbacks",
            "getCountDefines",
            "getLocale",
            "getFallbackLocales",
            "getGlobalParameters",
        ]
    }

    fn call_template_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getmessages" => self.get_messages(),
            "getcountmissings" => Value::Int(self.get_count_missings()),
            "getcountfallbacks" => Value::Int(self.get_count_fallbacks()),
            "getcountdefines" => Value::Int(self.get_count_defines()),
            "getlocale" => self.get_locale().map_or(Value::Null, Value::String),
            "getfallbacklocales" => self.get_fallback_locales(),
            "getglobalparameters" => self.get_global_parameters(),
            _ => return None,
        }))
    }

    fn serialize(&self) -> PhpArray {
        self.base.serialize()
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(self.clone())
    }

    fn late_collect(&mut self) -> bool {
        LateDataCollectorInterface::late_collect(self);
        true
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
