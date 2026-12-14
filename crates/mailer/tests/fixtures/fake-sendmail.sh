#!/bin/sh
# The fake sendmail of upstream's Tests/Transport/Fixtures/fake-sendmail.php,
# as a shell script: it writes its arguments ($argv joined by spaces) to
# sendmail_args next to itself. It reads its input first, so that the
# transport's writes never meet a closed pipe.
cat > /dev/null
printf '%s' "$0 $*" > "$(dirname "$0")/sendmail_args"
