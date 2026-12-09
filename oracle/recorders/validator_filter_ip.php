<?php
// Records filter_var($ip, FILTER_VALIDATE_IP, $flags) for the addresses
// of symfony/validator's IpValidatorTest and CidrValidatorTest and every
// family and range flag combination IpValidator::checkIp() uses, for
// crates/validator's php::filter_ip.
//
//   php oracle/recorders/validator_filter_ip.php > crates/validator/tests/data/filter_ip.json

$ips = [
    '0.0.0.0', '10.0.0.0', '123.45.67.178', '172.16.0.0', '192.168.1.0', '224.0.0.1',
    '255.255.255.255', '127.0.0.0', '8.0.0.0', '90.0.0.0', '110.0.0.110', '240.0.0.1',
    '0', '0.0', '0.0.0', '256.0.0.0', '0.256.0.0', '0.0.256.0', '0.0.0.256', '-1.0.0.0', 'foobar',
    '2001:0db8:85a3:0000:0000:8a2e:0370:7334', '2001:0DB8:85A3:0000:0000:8A2E:0370:7334',
    'fdfe:dcba:9876:ffff:fdc6:c46b:bb8f:7d4c', 'fdc6:c46b:bb8f:7d4c:fdc6:c46b:bb8f:7d4c',
    'fdc6:c46b:bb8f:7d4c:0000:8a2e:0370:7334', 'fe80:0000:0000:0000:0202:b3ff:fe1e:8329',
    'fe80:0:0:0:202:b3ff:fe1e:8329', 'fe80::202:b3ff:fe1e:8329', '0:0:0:0:0:0:0:0', '::', '0::',
    '::0', '0::0', '2001:0db8:85a3:0000:0000:8a2e:0.0.0.0', '::0.0.0.0', '::255.255.255.255',
    '::123.45.67.178', 'z001:0db8:85a3:0000:0000:8a2e:0370:7334', 'fe80', 'fe80:8329',
    'fe80:::202:b3ff:fe1e:8329', 'fe80::202:b3ff::fe1e:8329',
    '2001:0db8:85a3:0000:0000:8a2e:0370:0.0.0.0', '::0.0', '::0.0.0', '::256.0.0.0',
    '::0.256.0.0', '::0.0.256.0', '::0.0.0.256', '::1', '::ffff:1.2.3.4', 'fc00::1', 'fe80::1',
    '100.64.0.1', '169.254.1.1', '192.0.2.1', '', ' 1.2.3.4', '1.2.3.4 ', "1.2.3.4\n", '01.2.3.4',
];

$flagSets = [];
foreach ([0, FILTER_FLAG_IPV4, FILTER_FLAG_IPV6] as $family) {
    foreach ([0, FILTER_FLAG_NO_PRIV_RANGE, FILTER_FLAG_NO_RES_RANGE, FILTER_FLAG_NO_PRIV_RANGE | FILTER_FLAG_NO_RES_RANGE] as $range) {
        $flagSets[] = $family | $range;
    }
}

$cases = [];
foreach ($ips as $ip) {
    foreach ($flagSets as $flags) {
        $cases[] = ['ip' => $ip, 'flags' => $flags, 'valid' => false !== filter_var($ip, FILTER_VALIDATE_IP, $flags)];
    }
}

echo json_encode(['php' => PHP_VERSION, 'cases' => $cases], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
