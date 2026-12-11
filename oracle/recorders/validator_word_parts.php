<?php
// Strings and parts are base64 (some strings are not UTF-8).
//
// Records the parts of IntlBreakIterator::createWordInstance($locale)
// ->getPartsIterator() for the strings of symfony/validator's
// WordCountValidatorTest and a spread of scripts and punctuation, for
// crates/validator's php::word_parts.
//
//   php oracle/recorders/validator_word_parts.php > crates/validator/tests/data/word_parts.json

$strings = [
    // WordCountValidatorTest
    'my ascii string', "   with a\nnewline", '皆さん、こんにちは。', '你好，世界！这是一个测试。',
    'my ûtf 8', 'My String 0', 'my beautiful ascii string',
    // Latin text, numbers and punctuation
    "don't stop", 'e-mail me at foo@example.com', 'version 3.14 and 1,000 items', 'U.S.A. is big',
    'hello...world', '"quoted" (words) [here]', "tabs\tand\r\nlines", 'snake_case and camelCase', '#hash @user',
    'café naïve façade', 'Straße über', 'ﬁnancial', '½ ¼ 3²', '  ', "\u{00A0}nbsp\u{00A0}", 'a/b\\c',
    'http://example.com/path?x=1', '$100 €50 ¥20', '2024-01-02T03:04:05', '日本語のテキストです',
    // Other scripts
    'สวัสดีครับ ยินดีต้อนรับ', 'ພາສາລາວ', 'ភាសាខ្មែរ', 'မြန်မာဘာသာ', '안녕하세요 세계', 'Привет, мир!',
    'مرحبا بالعالم', 'שלום עולם', 'Γειά σου Κόσμε', 'नमस्ते दुनिया', 'カタカナ ひらがな 漢字',
    '中文和English混合123', '😀 emoji 👍🏽 test', "e\u{0301}cole", 'ＡＢＣ　全角',
    // Invalid UTF-8: ICU reads each bad sequence as U+FFFD
    "ab\xFFcd ef", "x\xC3 y\xE2\x82",
];
$locales = [null, 'en', 'ja', 'zh', 'th', 'fi', 'sv', 'de', 'fr'];

$cases = [];
foreach ($locales as $locale) {
    foreach ($strings as $string) {
        $iterator = \IntlBreakIterator::createWordInstance($locale);
        $iterator->setText($string);
        $parts = iterator_to_array($iterator->getPartsIterator());
        $cases[] = ['locale' => $locale, 'string' => base64_encode($string), 'parts' => array_map(base64_encode(...), $parts)];
    }
}

echo json_encode(['php' => PHP_VERSION, 'icu' => INTL_ICU_VERSION, 'default_locale' => \Locale::getDefault(), 'cases' => $cases], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
