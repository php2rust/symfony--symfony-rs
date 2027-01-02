<?php
// WebProfilerBundle's functional test kernel
// (Tests/Functional/WebProfilerBundleKernel.php) as ProfilerControllerTest
// and RouterControllerTest use it, on the install of
// symfony/web-profiler-bundle with its require-dev
// (lib/upstream_install.php), and what each of their kernel tests reads
// from its responses.
//
// The kernel's file needs no PHPUnit: it is loaded from a copy of the
// bundle's directory under /tmp (its composer.json included, so
// Kernel::getProjectDir() finds the bundle's root as it does in the
// checkout), because the checkout is mounted read-only.
// (scripts/record.sh web-profiler-bundle-functional-kernel)
//
// Records:
// - "versions", "extensions", "classes" and "functions", as
//   twig_bundle_functional_kernel.php records them;
// - "tests": for each test, what its assertions read (named below). A
//   profiler token is written as TOKEN.
//
// Paths are written from ROOT: upstream/ is ROOT/vendor, the bundle's
// copy ROOT/bundle, the system's temporary directory ROOT/tmp.
//
// Output: crates/web-profiler-bundle/tests/data/functional.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/upstream_install.php';
require __DIR__.'/lib/declared_classes.php';

const BUNDLE = '/work/upstream/symfony/web-profiler-bundle';
const COPY = '/tmp/web-profiler-bundle';

$versions = upstream_install('symfony/web-profiler-bundle');

use Symfony\Bundle\FrameworkBundle\KernelBrowser;
use Symfony\Bundle\WebProfilerBundle\Tests\Functional\WebProfilerBundleKernel;
use Symfony\Component\DomCrawler\Crawler;
use Symfony\Component\Filesystem\Filesystem;
use Symfony\Component\Routing\Route;

$fs = new Filesystem();
$fs->mirror(BUNDLE, COPY);
require COPY.'/Tests/Functional/WebProfilerBundleKernel.php';

$tmp = sys_get_temp_dir();
$root = static fn (string $s): string => str_replace([COPY, '/work/upstream', $tmp], ['ROOT/bundle', 'ROOT/vendor', 'ROOT/tmp'], $s);

/** A test's client on a new kernel; its directories are removed after it. */
$test = static function (callable $body, bool $interceptRedirects = false) use ($fs): array {
    $kernel = new WebProfilerBundleKernel($interceptRedirects);
    $client = new KernelBrowser($kernel);
    try {
        return $body($client);
    } finally {
        $dirs = [$kernel->getCacheDir(), $kernel->getLogDir()];
        $kernel->shutdown();
        $fs->remove($dirs);
    }
};

$response = static function (KernelBrowser $client): array {
    $response = $client->getResponse();

    return [
        'status' => $response->getStatusCode(),
        'content_type' => $response->headers->get('Content-Type'),
        'cache_control' => $response->headers->get('Cache-Control'),
        'location' => $response->headers->get('Location'),
    ];
};

$results = [];

// testHomeActionRedirect: the response of GET /_profiler/.
$results['testHomeActionRedirect'] = $test(static function (KernelBrowser $client) use ($response) {
    $client->request('GET', '/_profiler/');

    return $response($client);
});

// testPanelActionWithLatestTokenWhenNoTokensExist: whether the page says
// "No profiles found.".
$results['testPanelActionWithLatestTokenWhenNoTokensExist'] = $test(static function (KernelBrowser $client) use ($response) {
    $client->request('GET', '/_profiler/latest');

    return $response($client) + ['found' => str_contains($client->getResponse()->getContent(), 'No profiles found.')];
});

// testPanelActionWithLatestToken: whether the page names the homepage
// controller.
$results['testPanelActionWithLatestToken'] = $test(static function (KernelBrowser $client) use ($response) {
    $client->request('GET', '/');
    $client->request('GET', '/_profiler/latest');

    return $response($client) + ['found' => str_contains($client->getResponse()->getContent(), 'kernel::homepageController')];
});

// testPanelActionWithoutValidToken: whether the page says the token is
// not found.
$results['testPanelActionWithoutValidToken'] = $test(static function (KernelBrowser $client) use ($response) {
    $client->request('GET', '/_profiler/this-token-does-not-exist');

    return $response($client) + ['found' => str_contains($client->getResponse()->getContent(), 'Token &quot;this-token-does-not-exist&quot; not found.')];
});

// testPanelActionWithWrongPanel: the response.
$results['testPanelActionWithWrongPanel'] = $test(static function (KernelBrowser $client) use ($response) {
    $client->request('GET', '/');
    $client->request('GET', '/_profiler/latest?panel=this-panel-does-not-exist');

    return $response($client);
});

// testPanelActionWithValidPanelAndToken: the text of the first
// ".metrics .metric .value".
$results['testPanelActionWithValidPanelAndToken'] = $test(static function (KernelBrowser $client) use ($response) {
    $client->request('GET', '/');
    $crawler = $client->request('GET', '/_profiler/latest?panel=router');

    return $response($client) + ['value' => $crawler->filter('.metrics .metric .value')->eq(0)->text()];
});

// testToolbarStylesheetAction: the response.
$results['testToolbarStylesheetAction'] = $test(static function (KernelBrowser $client) use ($response) {
    $client->request('GET', '/_wdt/styles');

    return $response($client);
});

// testSearchBarActionDefaultPage: the text of each search input.
$results['testSearchBarActionDefaultPage'] = $test(static function (KernelBrowser $client) use ($response) {
    $crawler = $client->request('GET', '/_profiler/search_bar');
    $inputs = [];
    foreach (['ip', 'status_code', 'url', 'token', 'start', 'end'] as $searchCriteria) {
        $inputs[$searchCriteria] = $crawler->filter(\sprintf('form input[name="%s"]', $searchCriteria))->text();
    }

    return $response($client) + ['inputs' => $inputs];
});

// testSearchActionWithToken: the response, its location with the token
// as TOKEN.
$results['testSearchActionWithToken'] = $test(static function (KernelBrowser $client) use ($response) {
    $client->request('GET', '/');
    $token = $client->getResponse()->headers->get('x-debug-token');
    $client->request('GET', '/_profiler/search?token='.$token);
    $result = $response($client);
    $result['location'] = str_replace($token, 'TOKEN', $result['location']);

    return $result;
});

// testSearchActionWithoutToken: whether the page says "results found"
// and links the token.
$results['testSearchActionWithoutToken'] = $test(static function (KernelBrowser $client) use ($response) {
    $client->followRedirects();
    $client->request('GET', '/');
    $token = $client->getResponse()->headers->get('x-debug-token');
    $client->request('GET', '/_profiler/search?ip=&method=GET&status_code=&url=&token=&start=&end=&limit=10');
    $content = $client->getResponse()->getContent();

    return $response($client) + [
        'results_found' => str_contains($content, 'results found'),
        'link' => str_contains($content, \sprintf('<a href="/_profiler/%s">%s</a>', $token, $token)),
    ];
});

// testProfilerPageDoesNotDisableCspOfLaterRequests: whether the response
// of /csp keeps its Content-Security-Policy.
$results['testProfilerPageDoesNotDisableCspOfLaterRequests'] = $test(static function (KernelBrowser $client) use ($response) {
    $client->disableReboot();
    $client->request('GET', '/_profiler/latest');
    $client->request('GET', '/csp');

    return $response($client) + ['csp' => $client->getResponse()->headers->has('Content-Security-Policy')];
});

// testPanelActionLinksToHttpRefererOnly: for each referer, the number of
// links to it.
foreach (['http://localhost/form', 'HTTPS://localhost/form', 'javascript:alert(1)', ' javascript:alert(1)'] as $referer) {
    $results['testPanelActionLinksToHttpRefererOnly'][] = $test(static function (KernelBrowser $client) use ($response, $referer) {
        $client->request('POST', '/', [], [], ['HTTP_REFERER' => $referer]);
        $crawler = $client->request('GET', '/_profiler/latest');

        return $response($client) + ['links' => $crawler->filter('a.referer')->count()];
    });
}

// testToolbarRedirectLinksToHttpLocationOnly: for each location, the links
// of the page that shows the redirect.
foreach (['http://localhost/target', '/target', 'javascript:alert(1)', 'javascript://%0aalert(1)'] as $location) {
    $results['testToolbarRedirectLinksToHttpLocationOnly'][] = $test(static function (KernelBrowser $client) use ($response, $location) {
        $crawler = $client->request('GET', '/redirect', ['location' => $location]);

        return $response($client) + ['links' => $crawler->filter('.block-exception a')->extract(['href'])];
    }, true);
}

// testToolbarIsLoadedWithTheNoncesOfThePage: whether the page's script
// gives the nonces of the page to the request for the toolbar.
$results['testToolbarIsLoadedWithTheNoncesOfThePage'] = $test(static function (KernelBrowser $client) use ($response) {
    $client->request('GET', '/');
    $content = $client->getResponse()->getContent();
    preg_match('/<script nonce="([^"]+)"/', $content, $scriptNonce);
    preg_match('/<link rel="stylesheet" nonce="([^"]+)"/', $content, $styleNonce);

    return $response($client) + ['found' => [
        str_contains($content, "xhr.setRequestHeader('X-SymfonyProfiler-Script-Nonce', '".$scriptNonce[1]."');"),
        str_contains($content, "xhr.setRequestHeader('X-SymfonyProfiler-Style-Nonce', '".$styleNonce[1]."');"),
        str_contains($content, "script.nonce = '".$scriptNonce[1]."';"),
    ]];
});

// testToolbarHasNoJavascriptUrl: the number of links that clear the Ajax
// requests, and of links with a "javascript:" URL.
$results['testToolbarHasNoJavascriptUrl'] = $test(static function (KernelBrowser $client) use ($response) {
    $client->request('GET', '/');
    $crawler = $client->request('GET', '/_wdt/'.$client->getResponse()->headers->get('X-Debug-Token'));

    return $response($client) + [
        'clear' => $crawler->filter('a.sf-toolbar-ajax-clear')->count(),
        'javascript' => $crawler->filter('a[href^="javascript:"]')->count(),
    ];
});

// testSearchResultsLinkToTheOtherProfileType: the texts of the current tab
// and of the other tabs, for each of provideProfileTypes().
$results['testSearchResultsLinkToTheOtherProfileType'] = [];
foreach (['request', 'command'] as $type) {
    $results['testSearchResultsLinkToTheOtherProfileType'][] = $test(static function (KernelBrowser $client) use ($response, $type) {
        $crawler = $client->request('GET', '/_profiler/empty/search/results?limit=10&type='.$type);

        return $response($client) + [
            'current' => $crawler->filter('nav.tab-navigation > a[aria-current="page"]')->extract(['_text']),
            'other' => $crawler->filter('nav.tab-navigation > a:not([aria-current])')->extract(['_text']),
        ];
    });
}

// testDownloadFontAction: the response.
$results['testDownloadFontAction'] = $test(static function (KernelBrowser $client) use ($response) {
    $client->request('GET', '/_profiler/font/JetBrainsMono.woff2');

    return $response($client);
});

// RouterControllerTest::testFalseNegativeTrace: the number of
// "#router-logs .status-success td" cells whose text is the path.
$results['testFalseNegativeTrace'] = $test(static function (KernelBrowser $client) use ($response) {
    $path = '/foo/bar:123/baz';
    $client->disableReboot();
    $client->getKernel()->boot();
    $client->getContainer()->get('router')->getRouteCollection()->add('route1', new Route($path));
    $client->request('GET', $path);
    $crawler = $client->request('GET', '/_profiler/latest?panel=router&type=request');
    $cells = $crawler
        ->filter('#router-logs .status-success td')
        ->reduce(static fn (Crawler $td): bool => $td->text() === $path);

    return $response($client) + ['cells' => $cells->count()];
});

echo json_encode([
    'versions' => $versions,
    'extensions' => get_loaded_extensions(),
    'classes' => array_values(array_filter(
        declared_classes($root),
        // Not the classes of the containers the kernels dumped.
        static fn (array $class): bool => !str_starts_with($class['file'] ?? '', 'ROOT/tmp/'),
    )),
    'functions' => get_defined_functions()['internal'],
    'tests' => $results,
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
