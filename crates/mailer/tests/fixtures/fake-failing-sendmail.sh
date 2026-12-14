#!/bin/sh
# The fake sendmail of upstream's
# Tests/Transport/Fixtures/fake-failing-sendmail.php, as a shell script: it
# writes its arguments ($argv joined by spaces) to sendmail_args next to
# itself, prints "Sending failed" and exits with 42.
cat > /dev/null
printf '%s' "$0 $*" > "$(dirname "$0")/sendmail_args"
printf '%s' 'Sending failed'
exit 42
