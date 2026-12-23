<?php

// What ext-intl's Transliterator does for the IDs symfony/string uses
// (AbstractUnicodeString::ascii(), locale{Lower,Upper,Title}(),
// AsciiSlugger), so crates/icu-transliterator can be checked against it
// (scripts/record.sh icu-transliterator). Needs ext-intl only: the oracle
// image's ICU 72.1.
//
// Output JSON:
// - versions: ICU and its Unicode;
// - create: [id, created id or null] for each id (Transliterator::create());
// - transliterate: [id, input, output] for each id that exists and each
//   sample input.

$slugger = ['Amharic', 'Arabic', 'Azerbaijani', 'Belarusian', 'Bulgarian', 'Bengali',
    'Greek', 'Persian', 'Hebrew', 'Armenian', 'Georgian', 'Kazakh', 'Kirghiz', 'Korean',
    'Macedonian', 'Mongolian', 'Oriya', 'Pashto', 'Russian', 'Serbian', 'Thai', 'Turkmen',
    'Ukrainian', 'Uzbek', 'Han'];

$ids = ['any-latin', 'any-latin/bgn', 'Any-Latin', 'Any-Latin/BGN', 'de-ASCII', 'Latin-ASCII',
    'latin-ascii', 'Any-Lower', 'Any-Upper', 'Any-Title', 'NFD', 'NFKD', 'NFC', 'NFKC', 'Null',
    'Cyrillic-Latin', 'Cyrillic-Latin/BGN', 'Greek-Latin', 'Greek-Latin/BGN', 'Han-Latin/BGN',
    'Katakana-Latin', 'Katakana-Latin/BGN', 'Hiragana-Latin', 'Hangul-Latin', 'Arabic-Latin',
    'Hebrew-Latin', 'Thai-Latin', 'Georgian-Latin', 'Armenian-Latin', 'Ethiopic-Latin',
    'Devanagari-Latin', 'Not-A-Transliterator', 'Bulgarian-Latin/Nope'];
foreach ($slugger as $name) {
    $ids[] = "$name-Latin";
    $ids[] = "$name-Latin/BGN";
}
foreach (['Lower', 'Upper', 'Title'] as $case) {
    foreach (['en', 'en_US', 'fr', 'de_AT', 'tr', 'tr_TR', 'az', 'az_AZ', 'lt', 'lt_LT', 'el', 'el_GR',
        'nl', 'nl_NL', 'nl_BE', 'sr_Cyrl', 'zh_Hant_HK', 'xx'] as $locale) {
        $ids[] = "$locale-$case";
    }
}

$inputs = [
    'Dieser Wert sollte größer oder gleich',
    'Стойността трябва да бъде лъжа',
    'Αυτή η τιμή πρέπει να είναι ψευδής',
    '该变量的值应为',
    '該變數的值應為',
    'ғ',
    'љђ Љубав Ђорђе',
    'Привет, мир! Ёлка и щука',
    'Слава Україні, їжак і ґанок',
    'カタカナ ひらがな 東京タワー',
    '한국어 서울',
    'مرحبا بالعالم',
    'שלום עולם',
    'สวัสดีครับ',
    'ქართული',
    'Հայաստան',
    'ሰላም ልዑል',
    'নমস্কার',
    'ଓଡ଼ିଆ',
    'Қазақстан Кыргызстан Монгол Түркменистан Oʻzbekiston Ўзбекистон',
    'سلام دنیا پښتو',
    'Azərbaycan Азәрбајҹан',
    'Беларусь Македонија',
    'ＡＢＣ　ｶﾀｶﾅ ｱｲｳ',
    'İ i ı I Į Ì Í Ĩ J́',
    'ά άδικος ΆΔΙΚΟΣ Σίσυφος ΌΣΟΣ',
    'ijssel IJSSEL hELLO wORLD',
    'Ünïcödé ½ © ß Æ œ ﬁ',
    'abc 123 Ab-cd',
    'a😺b',
    "l'été d'or, O'NEIL ijsland",
    'ﾀﾜｰ ｶﾞｷﾞ ｶﾟ ｶ･ｶ｡ ｶ｢ｶ｣ ｶ￥ ﾝｰ　ｶ ﾞ',
    'Ж１ 東！ 東１ Ж　Ж Жａ ᄀﾡ 한ﾡ ﾡ한 αＡ',
    // Script runs with a neighbour (Han-Latin looks at the letter before)
    'コードを見る',
    '한국東京 東京한국 Ж東 東Ж abc東京 東京abc é東 東京 タワー見る東',
];

$created = [];
$out = ['versions' => [
    'icu' => INTL_ICU_VERSION,
    'unicode' => implode('.', array_slice(IntlChar::getUnicodeVersion(), 0, 3)),
], 'create' => [], 'transliterate' => []];
foreach ($ids as $id) {
    $t = Transliterator::create($id);
    $out['create'][] = [$id, $t?->id];
    if (null !== $t) {
        foreach ($inputs as $input) {
            $out['transliterate'][] = [$id, $input, $t->transliterate($input)];
        }
    }
}

echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_UNICODE | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR), "\n";
