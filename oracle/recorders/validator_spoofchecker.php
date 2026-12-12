<?php
// Texts are base64 (some are not UTF-8); code points are integers.
//
// Records \Spoofchecker (ICU 78.3) for crates/validator's php::spoofchecker,
// which NoSuspiciousCharacters uses:
//   - "sc": the Script property of every code point, as ranges
//     [first, last, script];
//   - "mn": the code points of general category Mn (nonspacing marks);
//   - "nd": the runs of general category Nd, [first, last], each with the
//     digit value of its first code point;
//   - "lead": the code points that hide a following U+0307 (HIDDEN_OVERLAY
//     flags "<cp>\u{0307}"), among those of combining class 0 or 230;
//   - "locales": the scripts setAllowedLocales($locales) allows (the
//     script of each script's first code point passes CHAR_LIMIT);
//   - "levels": the lowest restriction level each text passes, as an index
//     in ASCII, SINGLE_SCRIPT_RESTRICTIVE, HIGHLY_RESTRICTIVE,
//     MODERATELY_RESTRICTIVE, MINIMALLY_RESTRICTIVE, UNRESTRICTIVE;
//   - "cases": isSuspicious($text, $errorCode) for given checks,
//     restriction level and allowed locales (null: not set).
//
//   php oracle/recorders/validator_spoofchecker.php > crates/validator/tests/data/spoofchecker.json

ini_set('memory_limit', '1G');

$scriptName = static fn (int $script): string => IntlChar::getPropertyValueName(IntlChar::PROPERTY_SCRIPT, $script, IntlChar::SHORT_PROPERTY_NAME);

$sc = [];
$mn = [];
$nd = [];
$lead = [];
$first = [];
$overlay = new Spoofchecker();
$overlay->setChecks(Spoofchecker::HIDDEN_OVERLAY);
$push = static function (array &$ranges, int $cp, ?string $value = null): void {
    $last = array_key_last($ranges);
    if (null !== $last && $ranges[$last][1] + 1 === $cp && ($ranges[$last][2] ?? null) === $value) {
        ++$ranges[$last][1];

        return;
    }
    $ranges[] = null === $value ? [$cp, $cp] : [$cp, $cp, $value];
};
for ($cp = 0; $cp <= 0x10FFFF; ++$cp) {
    if ($cp >= 0xD800 && $cp <= 0xDFFF) {
        continue;
    }
    $script = IntlChar::getIntPropertyValue($cp, IntlChar::PROPERTY_SCRIPT);
    $push($sc, $cp, $scriptName($script));
    $first[$script] ??= $cp;
    $type = IntlChar::charType($cp);
    if (IntlChar::CHAR_CATEGORY_NON_SPACING_MARK === $type) {
        $push($mn, $cp);
    }
    if (IntlChar::CHAR_CATEGORY_DECIMAL_DIGIT_NUMBER === $type) {
        $last = array_key_last($nd);
        if (null !== $last && $nd[$last][1] + 1 === $cp) {
            ++$nd[$last][1];
        } else {
            $nd[] = [$cp, $cp, IntlChar::charDigitValue($cp)];
        }
    }
    $char = IntlChar::chr($cp);
    $class = IntlChar::getCombiningClass($cp);
    if ((0 === $class || 230 === $class) && $overlay->isSuspicious($char."\u{0307}")) {
        $push($lead, $cp);
    }
}

// Allowed scripts by locale list
$localeLists = array_merge(ResourceBundle::getLocales(''), [
    '', ',', ' en', 'en, fr', 'en,,fr', 'fr,xx', 'en,el_GR', 'en,zh_Hant_TW', 'en,hy_AM', 'en,ja', 'xx', 'und', 'und_TW', 'und_Hant',
    'EN', 'en-US', 'en_us', 'zh_TW', 'zh_HK', 'zh_MO', 'zh_SG', 'zh_Hans_TW', 'zh_Hani', 'zh_Bopo', 'yue_Hant_TW', 'ja_Latn', 'ko_Kore',
    'Hani', 'Hant', 'Hans', 'Bopo', 'Jpan', 'Kore', 'Hanb', 'Zyyy', 'Zinh', 'Latn', 'Latin', 'latin', 'Cyrillic', 'Kana', 'Hira', 'Hang',
    'aa@x=y', 'de_DE@collation=phonebook', 'sr_Latn_RS', 'zh_Hant_TW_x', 'mn_Mong_CN', 'pa_Arab', 'az_Arab',
]);
$allowedByList = [];
foreach ($localeLists as $list) {
    $checker = new Spoofchecker();
    $checker->setAllowedLocales($list);
    $checker->setChecks(Spoofchecker::CHAR_LIMIT);
    $allowed = [];
    foreach ($first as $script => $cp) {
        if (!$checker->isSuspicious(IntlChar::chr($cp))) {
            $allowed[] = $scriptName($script);
        }
    }
    $allowedByList[$list] = \count($allowed) > 100 ? ['*'] : $allowed;
}

// Restriction levels of mixed-script texts
$levelValues = [
    Spoofchecker::ASCII, Spoofchecker::SINGLE_SCRIPT_RESTRICTIVE, Spoofchecker::HIGHLY_RESTRICTIVE,
    Spoofchecker::MODERATELY_RESTRICTIVE, Spoofchecker::MINIMALLY_RESTRICTIVE, Spoofchecker::UNRESTRICTIVE,
];
$levelCheckers = [];
foreach ($levelValues as $value) {
    $checker = new Spoofchecker();
    $checker->setAllowedLocales('');
    $checker->setRestrictionLevel($value);
    $checker->setChecks(16);
    $levelCheckers[] = $checker;
}
$levelOf = static function (string $text) use ($levelCheckers): int {
    foreach ($levelCheckers as $index => $checker) {
        if (!$checker->isSuspicious($text)) {
            return $index;
        }
    }

    return -1;
};
$reps = array_map(IntlChar::chr(...), array_values($first));
// characters whose Script_Extensions name several scripts, and the
// augmented Han, Japanese, Korean and Bopomofo scripts
$extra = ["\u{0660}", "\u{0964}", "\u{3001}", "\u{30FC}", "\u{0951}", "\u{1CD0}", "\u{064B}", "\u{0640}", "\u{3031}", "\u{302A}", "\u{FF70}", "\u{1100}", "\u{3105}", "\u{4E00}", "\u{3042}", "\u{30A2}", "\u{AC00}", "\u{0410}", "\u{03B1}", "\u{13A0}", "\u{0531}", "\u{16A0}", "\u{0780}", "\u{10D0}", "\u{1C90}", "\u{2D00}", 'a', 'Z', '1', ' ', "\u{00E0}", "\u{0300}", "\u{2764}\u{FE0F}"];
$levels = [];
foreach (array_merge($reps, $extra) as $a) {
    $levels[] = [base64_encode($a), $levelOf($a)];
    foreach (array_merge($reps, $extra) as $b) {
        $levels[] = [base64_encode($a.$b), $levelOf($a.$b)];
    }
}
foreach ($extra as $a) {
    foreach ($extra as $b) {
        foreach (['a', "\u{4E00}", "\u{3042}", "\u{AC00}", "\u{3105}", "\u{0410}", "\u{0660}"] as $c) {
            $levels[] = [base64_encode($c.$a.$b), $levelOf($c.$a.$b)];
        }
    }
}

// isSuspicious() with checks, levels and locales
$cases = [];
$record = static function (string $text, ?int $checks, ?int $level, ?string $locales) use (&$cases): void {
    $checker = new Spoofchecker();
    if (null !== $locales) {
        $checker->setAllowedLocales($locales);
    }
    if (null !== $level) {
        $checker->setRestrictionLevel($level);
    }
    if (null !== $checks) {
        $checker->setChecks($checks);
    }
    $suspicious = $checker->isSuspicious($text, $code);
    $cases[] = ['text' => base64_encode($text), 'checks' => $checks, 'level' => $level, 'locales' => $locales, 'suspicious' => $suspicious, 'code' => $code];
};
// NoSuspiciousCharactersValidatorTest
$all = Spoofchecker::INVISIBLE | Spoofchecker::MIXED_NUMBERS | Spoofchecker::HIDDEN_OVERLAY;
foreach ([
    ['I ❤️ Unicode', $all | 16, Spoofchecker::SINGLE_SCRIPT_RESTRICTIVE, ''],
    ['àㄚԱπ৪', $all | 16, Spoofchecker::MINIMALLY_RESTRICTIVE, ''],
    ['à', $all | 16, Spoofchecker::ASCII, ''],
    ['àㄚ', $all | 16, Spoofchecker::SINGLE_SCRIPT_RESTRICTIVE, 'en,zh_Hant_TW'],
    ['àԱ', $all | 16, Spoofchecker::HIGHLY_RESTRICTIVE, 'en,hy_AM'],
    ['àπ', $all | 16, Spoofchecker::MODERATELY_RESTRICTIVE, 'en,el_GR'],
    ['àπ', $all | 16, Spoofchecker::MINIMALLY_RESTRICTIVE, 'en'],
    ['à̀', Spoofchecker::INVISIBLE | 16, Spoofchecker::MODERATELY_RESTRICTIVE, ''],
    ['8৪', Spoofchecker::MIXED_NUMBERS | 16, Spoofchecker::MODERATELY_RESTRICTIVE, ''],
    ['i̇', Spoofchecker::HIDDEN_OVERLAY | 16, Spoofchecker::MODERATELY_RESTRICTIVE, ''],
    ['i̇', Spoofchecker::HIDDEN_OVERLAY | 16, Spoofchecker::ASCII, ''],
    ['abc', $all | 16, Spoofchecker::MODERATELY_RESTRICTIVE, 'en,fr,de'],
] as [$text, $checks, $level, $locales]) {
    $record($text, $checks, $level, $locales);
}
// Defaults, every check bit, and the CHAR_LIMIT that setAllowedLocales() adds
foreach (['abc', 'aπ', 'aД', "a\u{0300}\u{0300}", '1١', "i\u{0307}", "\xFF", "a\xFFb", "\xC3", 'π'] as $text) {
    $record($text, null, null, null);
    $record($text, 0x1FF, Spoofchecker::UNRESTRICTIVE, null);
    $record($text, null, null, 'en');
    $record($text, 64, Spoofchecker::UNRESTRICTIVE, 'en');
    $record($text, 0, null, null);
    $record($text, 1 | 2 | 4 | 8, Spoofchecker::ASCII, null);
}
// Invisible: runs of nonspacing marks, precomposed letters
$marks = ["\u{0300}", "\u{0301}", "\u{0316}", "\u{05B0}", "\u{093C}", "\u{0E31}", "\u{20D2}"];
foreach (['a', "\u{00E0}", "\u{1EA0}", '1', ''] as $base) {
    foreach ($marks as $m1) {
        $record($base.$m1, Spoofchecker::INVISIBLE, null, null);
        foreach ($marks as $m2) {
            $record($base.$m1.$m2, Spoofchecker::INVISIBLE, null, null);
            foreach ($marks as $m3) {
                $record($base.$m1.$m2.$m3, Spoofchecker::INVISIBLE, null, null);
                $record($base.$m1.'b'.$m2.$m3, Spoofchecker::INVISIBLE, null, null);
            }
        }
    }
}
// Mixed numbers: two digits of every pair of digit runs
foreach ($nd as [$start]) {
    foreach ($nd as [$other]) {
        $record(IntlChar::chr($start + 1).'x'.IntlChar::chr($other + 2), Spoofchecker::MIXED_NUMBERS, null, null);
    }
}
// Hidden overlay: leads, other characters and marks between
foreach (['i', 'j', 'l', 'ı', 'I', '1', 'a', 'ï', 'ǐ', 'і', "\u{1D422}", 'x'] as $base) {
    foreach (['', "\u{0316}", "\u{0300}", "\u{0301}", "\u{0308}", "\u{0307}", "\u{05B0}"] as $between) {
        $record($base.$between."\u{0307}", Spoofchecker::HIDDEN_OVERLAY, null, null);
        $record($base.$between."\u{0307}x", Spoofchecker::HIDDEN_OVERLAY, null, null);
    }
}
$record("\u{0307}", Spoofchecker::HIDDEN_OVERLAY, null, null);
$record("\u{1E0B}", Spoofchecker::HIDDEN_OVERLAY, null, null);
$record("\u{0130}", Spoofchecker::HIDDEN_OVERLAY, null, null);
// Allowed locales with restriction levels
foreach (['abc', 'àπ', 'a漢', 'aㄚ', 'a한', 'aひ', 'aД', 'Дa', 'π', '漢ㄚ', "\u{0660}\u{0780}"] as $text) {
    foreach (['', 'en', 'en,el_GR', 'zh_Hant_TW', 'ja', 'ko', 'ru', 'dv', 'xx', 'en,xx'] as $list) {
        foreach ([Spoofchecker::SINGLE_SCRIPT_RESTRICTIVE, Spoofchecker::MINIMALLY_RESTRICTIVE, Spoofchecker::UNRESTRICTIVE] as $level) {
            $record($text, 16, $level, $list);
            $record($text, 16 | 64, $level, $list);
        }
    }
}

echo json_encode([
    'php' => PHP_VERSION,
    'icu' => INTL_ICU_VERSION,
    'unicode' => IntlChar::UNICODE_VERSION,
    'sc' => $sc,
    'mn' => $mn,
    'nd' => $nd,
    'lead' => $lead,
    'locales' => $allowedByList,
    'levels' => $levels,
    'cases' => $cases,
], JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
