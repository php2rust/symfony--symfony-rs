<?php

// Records filter_var($ip, FILTER_VALIDATE_IP, $flags) for the flags
// NoPrivateNetworkHttpClient uses: the IPv4/IPv6 family flags and the
// private and reserved range flags. The addresses are the first and last
// of every special-purpose range (and their neighbours), so that a port
// can derive and check the ranges PHP rejects.
//
// Run by `scripts/record.sh http-client-filter-ip`.

$v4Ranges = [
    '0.0.0.0/8', '10.0.0.0/8', '100.64.0.0/10', '127.0.0.0/8', '169.254.0.0/16',
    '172.16.0.0/12', '192.0.0.0/24', '192.0.2.0/24', '192.88.99.0/24', '192.168.0.0/16',
    '198.18.0.0/15', '198.51.100.0/24', '203.0.113.0/24', '224.0.0.0/4', '240.0.0.0/4',
];
$ips = [];
foreach ($v4Ranges as $range) {
    [$base, $bits] = explode('/', $range);
    $first = ip2long($base);
    $last = $first + 2 ** (32 - (int) $bits) - 1;
    foreach ([$first - 1, $first, $last, $last + 1] as $long) {
        if ($long >= 0 && $long <= 0xFFFFFFFF) {
            $ips[] = long2ip($long);
        }
    }
}
array_push(
    $ips,
    '::', '::1', '::2', '::fffe:ffff:ffff', '::ffff:0:0', '::ffff:0:1', '::ffff:1.2.3.4',
    '::ffff:ffff:ffff', '::1:0:0:0', '64:ff9b::1', '100::1', '2001::1', '2001:db8::1',
    '2002::1', 'fbff:ffff:ffff:ffff:ffff:ffff:ffff:ffff', 'fc00::', 'fc00::1', 'fd00::1',
    'fdff:ffff:ffff:ffff:ffff:ffff:ffff:ffff', 'fe00::', 'fe7f:ffff:ffff:ffff:ffff:ffff:ffff:ffff',
    'fe80::', 'fe80::1', 'febf:ffff:ffff:ffff:ffff:ffff:ffff:ffff', 'fec0::', 'ff00::1',
    '2606:4700:20::681a:e06', '3706:5700:20::ac43:4826', '104.26.14.6', '105.26.14.6',
    // not addresses
    '', 'localhost', '10-0-0-1', '[::1]', '1.2.3', '01.2.3.4', '1.2.3.256', '::ffff:1.2.3', 'fe80::1%eth0',
);

$flagSets = [
    0,
    FILTER_FLAG_IPV4,
    FILTER_FLAG_IPV6,
    FILTER_FLAG_NO_PRIV_RANGE,
    FILTER_FLAG_NO_RES_RANGE,
    FILTER_FLAG_IPV4 | FILTER_FLAG_NO_PRIV_RANGE | FILTER_FLAG_NO_RES_RANGE,
    FILTER_FLAG_IPV6 | FILTER_FLAG_NO_PRIV_RANGE | FILTER_FLAG_NO_RES_RANGE,
    FILTER_FLAG_IPV4 | FILTER_FLAG_IPV6 | FILTER_FLAG_NO_PRIV_RANGE | FILTER_FLAG_NO_RES_RANGE,
];

$cases = [];
foreach ($ips as $ip) {
    foreach ($flagSets as $flags) {
        $cases[] = ['ip' => $ip, 'flags' => $flags, 'valid' => false !== filter_var($ip, FILTER_VALIDATE_IP, $flags)];
    }
}

echo json_encode(['php' => PHP_VERSION, 'cases' => $cases], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
