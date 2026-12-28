//! Port of Symfony\Component\KeyManagement\KeyMaterial.php: key material
//! that no dump of its owner prints.
//!
//! PHP keeps the material in a `WeakMap` outside the object, because every
//! property is printed by some tool. A Rust value prints what its `Debug`
//! says, and a PHP view of an object lists what
//! [`PhpObject::properties`](php2rs_compatibility_tools::value::object::PhpObject) gives: neither
//! names the material here. The bytes are set to zero when the last holder
//! lets them go.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management KeyMaterial.php KeyMaterialHolder.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::Thrown;
use zeroize::Zeroizing;

use crate::exception::logic;

/// The material of one object, until it is wiped.
pub struct KeyMaterial(Mutex<Option<Arc<Zeroizing<Vec<u8>>>>>);

impl fmt::Debug for KeyMaterial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.is_kept() {
            "KeyMaterial(kept)"
        } else {
            "KeyMaterial(wiped)"
        })
    }
}

impl KeyMaterial {
    /// `keepMaterial($material)`.
    pub fn new(material: Vec<u8>) -> Self {
        Self(Mutex::new(Some(Arc::new(Zeroizing::new(material)))))
    }

    fn lock(&self) -> MutexGuard<'_, Option<Arc<Zeroizing<Vec<u8>>>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `hasMaterial()`.
    pub fn is_kept(&self) -> bool {
        self.lock().is_some()
    }

    /// `material()`: `None` once it is wiped. The bytes are shared with
    /// this holder, so they are wiped when the reader is done too.
    pub fn get(&self) -> Option<Arc<Zeroizing<Vec<u8>>>> {
        self.lock().clone()
    }

    /// `wipeMaterial()`.
    pub fn wipe(&self) {
        let material = self.lock().take();
        drop(material);
    }
}

/// What `__serialize()` throws.
pub fn not_serializable(class: &str) -> Thrown {
    logic(format!(
        "An instance of \"{class}\" cannot be serialized: it holds key material, which is deliberately kept out of the object."
    ))
}
