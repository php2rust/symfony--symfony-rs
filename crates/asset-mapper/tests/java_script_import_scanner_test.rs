//! Port of Compiler/Parser/JavaScriptImportScannerTest.php.
//!
//! The provider rows are recorded (tests/data/providers.json).
//!
//! Upstream: symfony/asset-mapper Tests/Compiler/Parser/JavaScriptImportScannerTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_asset_mapper::compiler::parser::JavaScriptImportScanner;

use crate::common::{bytes, provider, s};

#[test]
fn testScan() {
    for (name, args) in provider("JavaScriptImportScannerTest", "testScan") {
        let code = bytes(&args[0]);

        let imports = JavaScriptImportScanner::scan(&code)
            .into_iter()
            .map(|import| {
                let end = import.offset + import.text.len();
                assert_eq!(import.text, &code[import.offset..end], "{name}");
                let specifier = Value::string(import.text.to_vec());
                Value::Array(PhpArray::list([specifier, Value::Bool(import.is_dynamic)]))
            });

        let imports = Value::Array(PhpArray::list(imports));
        assert_eq!(args[1], imports, "{name}: {}", s(&code));
    }
}
