<?php

// symfony/intl's answers on PHP 8.4.27 with ICU 78.3 (the php-icu78
// service), for src/Symfony/Component/Intl/tests/data/intl.json
// (scripts/record.sh intl):
//
// - "constants": the data constants of the PHPUnit test classes (and
//   ResourceBundleTestCase's locales and aliases), which the ported tests
//   assert with; PHPUnit itself is stubbed, only the constants are read;
// - "names": the key order getNames() (and the alpha-3 getNames()) leave
//   in each display locale of the list below: Collator::asort()'s order;
// - "calls": the result or the exception of hand-picked calls.
//
// symfony/intl is loaded from upstream/symfony/intl, with the default
// locale "en" and the default fallback "en", as ResourceBundleTestCase
// sets them.

namespace PHPUnit\Framework {
    abstract class TestCase
    {
    }
}

namespace {
    spl_autoload_register(static function (string $class): void {
        $prefix = 'Symfony\\Component\\Intl\\';
        if (str_starts_with($class, $prefix)) {
            $file = '/work/upstream/symfony/intl/'.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
            if (is_file($file)) {
                require $file;
            }
        }
    });

    use Symfony\Component\Intl\Countries;
    use Symfony\Component\Intl\Currencies;
    use Symfony\Component\Intl\Languages;
    use Symfony\Component\Intl\Locale;
    use Symfony\Component\Intl\Locales;
    use Symfony\Component\Intl\Scripts;
    use Symfony\Component\Intl\Timezones;

    \Locale::setDefault('en');
    Locale::setDefaultFallback('en');
    date_default_timezone_set('UTC');

    $constants = [];
    foreach (['ResourceBundleTestCase', 'CountriesTest', 'CountriesWithUserAssignedTest', 'CurrenciesTest', 'LanguagesTest', 'ScriptsTest', 'TimezonesTest', 'LocalesTest'] as $test) {
        $class = 'Symfony\\Component\\Intl\\Tests\\'.$test;
        $reflection = new ReflectionClass($class);
        $values = $reflection->getConstants();
        foreach ($reflection->getProperties(ReflectionProperty::IS_STATIC) as $property) {
            if ($property->getDeclaringClass()->getName() === $class && is_array($property->getValue())) {
                $values[$property->getName()] = $property->getValue();
            }
        }
        // PHP lists as lists, maps as objects (an empty one as {}).
        $constants[$test] = array_map(static fn ($v) => is_array($v) && !array_is_list($v) ? (object) $v : $v, $values);
    }

    $displayLocales = [
        'en', 'en_GB', 'en_001', 'de', 'de_AT', 'de_CH', 'fr', 'fr_CA', 'es', 'es_419', 'it', 'pt',
        'pt_BR', 'nl', 'sv', 'nb', 'no', 'fi', 'da', 'pl', 'cs', 'hu', 'ro', 'tr', 'ru', 'uk', 'el',
        'sr', 'sr_Latn', 'ar', 'he', 'fa', 'hi', 'th', 'vi', 'ja', 'ko', 'zh', 'zh_Hant', 'zh_TW',
    ];
    $names = [];
    foreach ($displayLocales as $locale) {
        $names['Countries::getNames'][$locale] = array_keys(Countries::getNames($locale));
        $names['Countries::getAlpha3Names'][$locale] = array_keys(Countries::getAlpha3Names($locale));
        $names['Currencies::getNames'][$locale] = array_keys(Currencies::getNames($locale));
        $names['Languages::getNames'][$locale] = array_keys(Languages::getNames($locale));
        $names['Languages::getAlpha3Names'][$locale] = array_keys(Languages::getAlpha3Names($locale));
        $names['Locales::getNames'][$locale] = array_keys(Locales::getNames($locale));
        $names['Scripts::getNames'][$locale] = array_keys(Scripts::getNames($locale));
        $names['Timezones::getNames'][$locale] = array_keys(Timezones::getNames($locale));
    }

    function thrown(Throwable $e): array
    {
        $out = ['class' => $e::class, 'message' => $e->getMessage()];
        if (null !== $e->getPrevious()) {
            $out['previous'] = thrown($e->getPrevious());
        }

        return $out;
    }

    $calls = [];
    $call = static function (string $name, array $args, callable $f) use (&$calls): void {
        try {
            $calls[] = ['call' => $name, 'args' => $args, 'result' => $f(...$args)];
        } catch (Throwable $e) {
            $calls[] = ['call' => $name, 'args' => $args, 'thrown' => thrown($e)];
        }
    };
    $locales = [null, 'en', 'de', 'fr_CA', 'nb', 'no', 'zh_TW', 'zh_Hant_TW', 'sr_Latn_ME', 'en_GB', 'xx', 'xx_YY', '', 'root', 'meta', '../en', 'en/../de'];
    foreach (['DE', 'NL', 'NO', 'VC', 'XK', 'ZZ', 'foo', 'de', ''] as $country) {
        foreach ($locales as $locale) {
            $call('Countries::getName', [$country, $locale], Countries::getName(...));
        }
        $call('Countries::exists', [$country], Countries::exists(...));
        $call('Countries::getAlpha3Code', [$country], Countries::getAlpha3Code(...));
        $call('Countries::getNumericCode', [$country], Countries::getNumericCode(...));
    }
    foreach (['DEU', 'NOR', 'ZZZ', 'XKK', 'deu'] as $code) {
        $call('Countries::getAlpha2Code', [$code], Countries::getAlpha2Code(...));
        $call('Countries::alpha3CodeExists', [$code], Countries::alpha3CodeExists(...));
        $call('Countries::getAlpha3Name', [$code, 'fr'], Countries::getAlpha3Name(...));
    }
    foreach (['250', '008', '036', '8', '667', '983', ''] as $code) {
        $call('Countries::getAlpha2FromNumeric', [$code], Countries::getAlpha2FromNumeric(...));
        $call('Countries::numericCodeExists', [$code], Countries::numericCodeExists(...));
    }
    foreach (['EUR', 'USD', 'JPY', 'CHF', 'BHD', 'XXX', 'ZZZ', 'eur', 'PTE', 'CLF'] as $currency) {
        foreach (['en', 'de', 'ja', 'fr_CA', 'xx', null] as $locale) {
            $call('Currencies::getName', [$currency, $locale], Currencies::getName(...));
            $call('Currencies::getSymbol', [$currency, $locale], Currencies::getSymbol(...));
        }
        $call('Currencies::exists', [$currency], Currencies::exists(...));
        $call('Currencies::getFractionDigits', [$currency], Currencies::getFractionDigits(...));
        $call('Currencies::getRoundingIncrement', [$currency], Currencies::getRoundingIncrement(...));
        $call('Currencies::getCashFractionDigits', [$currency], Currencies::getCashFractionDigits(...));
        $call('Currencies::getCashRoundingIncrement', [$currency], Currencies::getCashRoundingIncrement(...));
        $call('Currencies::getNumericCode', [$currency], Currencies::getNumericCode(...));
    }
    foreach ([32, 978, 8, 0, 999] as $numeric) {
        $call('Currencies::forNumericCode', [$numeric], Currencies::forNumericCode(...));
    }
    $date = static fn (string $d) => new DateTimeImmutable($d, new DateTimeZone('Etc/UTC'));
    foreach (['DE', 'CH', 'PT', 'CU', 'ZW', 'AQ', 'ZZ'] as $country) {
        foreach ([[true, true], [null, true], [true, null], [false, false], [null, null], [true, false]] as [$legal, $active]) {
            foreach (['1999-12-31', '2002-03-01', '2024-06-01'] as $day) {
                foreach ([true, false] as $undated) {
                    $call('Currencies::forCountry', [$country, $legal, $active, $day, $undated], static fn ($c, $l, $a, $d, $u) => Currencies::forCountry($c, $l, $a, $date($d), $u));
                }
            }
        }
    }
    foreach ([['DE', 'EUR'], ['DE', 'DEM'], ['PT', 'PTE'], ['CH', 'CHE'], ['US', 'EUR'], ['ZZ', 'EUR'], ['DE', 'ZZZ']] as [$country, $currency]) {
        foreach ([[true, true], [null, null], [false, null], [true, false]] as [$legal, $active]) {
            foreach (['1999-12-31', '2024-06-01'] as $day) {
                $call('Currencies::isValidInCountry', [$country, $currency, $legal, $active, $day, true], static fn ($c, $x, $l, $a, $d, $u) => Currencies::isValidInCountry($c, $x, $l, $a, $date($d), $u));
                $call('Currencies::isValidInAnyCountry', [$currency, $legal, $active, $day, true], static fn ($x, $l, $a, $d, $u) => Currencies::isValidInAnyCountry($x, $l, $a, $date($d), $u));
            }
        }
    }
    foreach (['en', 'de', 'zh', 'zh_Hans', 'zh_Hant', 'en_US', 'fr_CA', 'sr_Latn', 'nds_NL', 'mo', 'tl', 'xx', 'xx_YY', 'Zh', '', 'root'] as $language) {
        foreach (['en', 'de', 'fr', null] as $locale) {
            $call('Languages::getName', [$language, $locale], Languages::getName(...));
        }
        $call('Languages::exists', [$language], Languages::exists(...));
        $call('Languages::getAlpha3Code', [$language], Languages::getAlpha3Code(...));
    }
    foreach (['deu', 'ger', 'zho', 'nld', 'yue', 'zzz', 'de', 'gsw'] as $code) {
        $call('Languages::getAlpha2Code', [$code], Languages::getAlpha2Code(...));
        $call('Languages::alpha3CodeExists', [$code], Languages::alpha3CodeExists(...));
        $call('Languages::getAlpha3Name', [$code, 'en'], Languages::getAlpha3Name(...));
    }
    foreach (['en', 'en_GB', 'zh_TW', 'zh_Hant_TW', 'sr_YU', 'tl', 'in', 'xx', 'zh_Hans', ''] as $locale) {
        foreach (['en', 'de', 'zh', null] as $display) {
            $call('Locales::getName', [$locale, $display], Locales::getName(...));
        }
        $call('Locales::exists', [$locale], Locales::exists(...));
    }
    foreach (['Latn', 'Cyrl', 'Hans', 'Zzzz', 'latn', 'Xxxx'] as $script) {
        foreach (['en', 'de', 'ja', null] as $display) {
            $call('Scripts::getName', [$script, $display], Scripts::getName(...));
        }
        $call('Scripts::exists', [$script], Scripts::exists(...));
    }
    foreach (['Europe/Paris', 'America/New_York', 'Asia/Kolkata', 'Asia/Kathmandu', 'Etc/UTC', 'UTC', 'Etc/GMT+5', 'Australia/Lord_Howe', 'Pacific/Chatham', 'Mars/Base', 'europe/paris'] as $zone) {
        foreach (['en', 'fr', 'ar', 'de', null] as $display) {
            $call('Timezones::getName', [$zone, $display], Timezones::getName(...));
        }
        $call('Timezones::exists', [$zone], Timezones::exists(...));
        $call('Timezones::getCountryCode', [$zone], Timezones::getCountryCode(...));
        foreach ([0, 1_700_000_000, 1_720_000_000] as $timestamp) {
            $call('Timezones::getRawOffset', [$zone, $timestamp], Timezones::getRawOffset(...));
            foreach (['en', 'fr', 'ar', 'de', 'ja', 'fa', 'hi'] as $display) {
                $call('Timezones::getGmtOffset', [$zone, $timestamp, $display], Timezones::getGmtOffset(...));
            }
        }
    }
    foreach (['FR', 'US', 'AQ', 'BV', 'ZZ', 'fr', 'Fr', ''] as $country) {
        $call('Timezones::forCountryCode', [$country], Timezones::forCountryCode(...));
    }
    foreach (['en', 'en_GB', 'en_US_POSIX', 'de_DE_1996', 'zh_Hant_TW', 'sr_Latn_ME', 'root', 'meta', 'abcd', 'de', 'eng', 'en-GB', 'x', '', 'i-klingon', 'de@collation=phonebook', str_repeat('a', 200)] as $locale) {
        foreach (['en', 'de', null, 'root'] as $fallback) {
            Locale::setDefaultFallback($fallback);
            $call('Locale::getFallback', [$locale, $fallback], static fn ($l, $f) => Locale::getFallback($l));
        }
    }
    Locale::setDefaultFallback('en');

    echo json_encode([
        'icu' => INTL_ICU_VERSION,
        'constants' => $constants,
        'names' => $names,
        'calls' => $calls,
    ], JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION | JSON_THROW_ON_ERROR), "\n";
}
