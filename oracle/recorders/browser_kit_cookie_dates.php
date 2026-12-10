<?php
// How symfony/browser-kit's Cookie reads `expires` dates, as vectors for
// crates/browser-kit/tests/data/cookie_dates.json (scripts/record.sh
// browser-kit-cookie-dates): for each text, what
// DateTimeImmutable::createFromFormat() gives for each of Cookie's
// DATE_FORMATS (in GMT), what date_create_immutable() gives (in GMT), and
// getExpiresTime() of Cookie::fromString('foo=bar; expires=<text>').
// A result is the Unix timestamp as a string, or null for false (or a
// thrown exception).

require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/browser-kit');

use Symfony\Component\BrowserKit\Cookie;

$formats = (new ReflectionClassConstant(Cookie::class, 'DATE_FORMATS'))->getValue();

$texts = [
    // the upstream tests
    'Fri, 31-Jul-2020 08:49:37 GMT',
    'Fri, 31 Jul 2020 08:49:37 GMT',
    'Fri, 31-07-2020 08:49:37 GMT',
    'Fri, 31-07-20 08:49:37 GMT',
    'Friday, 31-Jul-20 08:49:37 GMT',
    'Fri Jul 31 08:49:37 2020',
    "'Fri Jul 31 08:49:37 2020'",
    'Friday July 31st 2020, 08:49:37 GMT',
    'Flursday July 31st 2020, 08:49:37 GMT',
    'Fri, 20 May 2011 15:25:52 GMT',
    'Fri, 20-May-2011 15:25:52 GMT',
    'Fri, 31 Dec 2010 23:59:59 GMT',
    'Fri, 20 May 2099 15:25:52 GMT',
    'Thu, 01 Jan 1970 00:00:01 GMT',
    // the week day: other, long, lower case, missing
    'Mon, 31 Jul 2020 08:49:37 GMT',
    'Sun, 31 Jul 2020 08:49:37 GMT',
    'Friday, 31 Jul 2020 08:49:37 GMT',
    'fri, 31 jul 2020 08:49:37 gmt',
    'FRI, 31 JUL 2020 08:49:37 GMT',
    'Fr, 31 Jul 2020 08:49:37 GMT',
    '31 Jul 2020 08:49:37 GMT',
    ', 31 Jul 2020 08:49:37 GMT',
    // months: long, numeric, out of range
    'Fri, 31 July 2020 08:49:37 GMT',
    'Fri, 31-July-2020 08:49:37 GMT',
    'Fri, 31-7-2020 08:49:37 GMT',
    'Fri, 31-13-2020 08:49:37 GMT',
    'Fri, 31-Jux-2020 08:49:37 GMT',
    // days: one digit, out of range
    'Wed, 1 Jul 2020 08:49:37 GMT',
    'Wed, 01 Jul 2020 08:49:37 GMT',
    'Sat, 32 Jul 2020 08:49:37 GMT',
    'Fri, 31 Feb 2020 08:49:37 GMT',
    // years: two digits around 1970, three and five digits
    'Thu, 01-Jan-69 00:00:00 GMT',
    'Thu, 01-Jan-70 00:00:00 GMT',
    'Thu, 01-Jan-99 00:00:00 GMT',
    'Thu, 01-Jan-00 00:00:00 GMT',
    'Thu, 01-Jan-2000 00:00:00 GMT',
    'Thu, 01-Jan-020 00:00:00 GMT',
    'Thu, 01 Jan 20000 00:00:00 GMT',
    'Thu, 01 Jan 70 00:00:00 GMT',
    // times: one digit, out of range, missing seconds
    'Fri, 31 Jul 2020 8:49:37 GMT',
    'Fri, 31 Jul 2020 08:9:37 GMT',
    'Fri, 31 Jul 2020 08:49:7 GMT',
    'Fri, 31 Jul 2020 24:00:00 GMT',
    'Fri, 31 Jul 2020 23:60:00 GMT',
    'Fri, 31 Jul 2020 08:49 GMT',
    // zones
    'Fri, 31 Jul 2020 08:49:37 UTC',
    'Fri, 31 Jul 2020 08:49:37 utc',
    'Fri, 31 Jul 2020 08:49:37 CET',
    'Fri, 31 Jul 2020 08:49:37 EST',
    'Fri, 31 Jul 2020 08:49:37 Z',
    'Fri, 31 Jul 2020 08:49:37 +0200',
    'Fri, 31 Jul 2020 08:49:37 +02:00',
    'Fri, 31 Jul 2020 08:49:37 Europe/Paris',
    'Fri, 31 Jul 2020 08:49:37 XYZ',
    'Fri, 31 Jul 2020 08:49:37',
    'Fri, 31 Jul 2020 08:49:37 GMT ',
    'Fri, 31 Jul 2020 08:49:37 GMT x',
    // spacing
    'Fri,  31 Jul 2020 08:49:37 GMT',
    'Fri,31 Jul 2020 08:49:37 GMT',
    "Fri,\t31 Jul 2020 08:49:37 GMT",
    'Fri Jul  1 08:49:37 2020',
    'Fri Jul 31 8:49:37 2020',
    'Fri Jul 31 08:49:37 2020 GMT',
    'Fri Jul 31 08:49:37 20',
    // other texts
    '2020-07-31 08:49:37',
    '2020-07-31T08:49:37Z',
    '2020-07-31',
    '@1596185377',
    '1596185377',
    'garbage',
    'Friday July 31 2020 08:49:37 GMT',
    'July 31st 2020',
    'July 31, 2020',
    '31 July 2020',
    'Jul 31 2020 08:49:37',
];

$vectors = [];
foreach ($texts as $text) {
    $gmt = new DateTimeZone('GMT');
    $byFormat = [];
    foreach ($formats as $format) {
        $date = DateTimeImmutable::createFromFormat($format, $text, $gmt);
        $byFormat[$format] = false === $date ? null : $date->format('U');
    }
    try {
        $date = date_create_immutable($text, $gmt);
        $created = false === $date ? null : $date->format('U');
    } catch (Throwable) {
        $created = null;
    }
    try {
        $expires = Cookie::fromString('foo=bar; expires='.$text)->getExpiresTime();
    } catch (Throwable $e) {
        $expires = get_class($e).': '.$e->getMessage();
    }
    $vectors[] = [
        'text' => $text,
        'formats' => $byFormat,
        'date_create' => $created,
        'expires' => $expires,
    ];
}

echo json_encode($vectors, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
