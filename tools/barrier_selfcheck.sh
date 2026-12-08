#!/bin/bash
# barrier_selfcheck.sh -- reproduce the T11.57.1.4 fail-closed controls for
# tools/sealed_readbarrier.sh. It only creates fixtures under /tmp, runs no
# build, and never touches a sealed target.
#
# Usage: bash tools/barrier_selfcheck.sh
set -u
cd "$(dirname "$0")/.." || exit 1
RB="tools/sealed_readbarrier.sh"
SHA="$(sha256sum /usr/bin/bwrap | cut -d' ' -f1)"

echo "bwrap: $(command -v bwrap)"
echo "bwrap sha256: $SHA"
echo "TEKMERION_BWRAP_SHA256 in env: ${TEKMERION_BWRAP_SHA256-<unset>}"

printf 'this is a secret\n' > /tmp/secret.txt
mkdir -p /tmp/rbwork
rm -f /tmp/SHOULD_NOT_EXIST /tmp/rb1.log /tmp/rb2.log /tmp/rb3.log \
      /tmp/rb4.log /tmp/rb5.log /tmp/rb6.log /tmp/rbwork/x

echo
echo "=== 1. log required (no --log) -> expect 2 ==="
echo "\$ $RB --allow /etc/hostname -- cat /etc/hostname"
$RB --allow /etc/hostname -- cat /etc/hostname
rc=$?
echo "rc=$rc"

echo
echo "=== 2. allowed read succeeds -> expect 0 + exit_status 0 ==="
echo "\$ $RB --allow /etc/hostname --log /tmp/rb1.log -- cat /etc/hostname"
$RB --allow /etc/hostname --log /tmp/rb1.log -- cat /etc/hostname
rc=$?
echo "rc=$rc"
echo "--- /tmp/rb1.log ---"
cat /tmp/rb1.log
python3 -c 'import json; d=json.load(open("/tmp/rb1.log")); print("exit_status =", d["exit_status"]); print("keys =", sorted(d))'

echo
echo "=== 3. denied read refused -> expect non-zero recorded ==="
echo "\$ $RB --allow /etc/hostname --deny /tmp/secret.txt --log /tmp/rb2.log -- cat /tmp/secret.txt"
$RB --allow /etc/hostname --deny /tmp/secret.txt --log /tmp/rb2.log -- cat /tmp/secret.txt
rc=$?
echo "rc=$rc"
echo "--- /tmp/rb2.log ---"
cat /tmp/rb2.log
python3 -c 'import json; d=json.load(open("/tmp/rb2.log")); print("exit_status =", d["exit_status"])'

echo
echo "=== 4. allow inside deny -> expect 2 ==="
echo "\$ $RB --allow /tmp/secret.txt --deny /tmp --log /tmp/rb3.log -- true"
$RB --allow /tmp/secret.txt --deny /tmp --log /tmp/rb3.log -- true
rc=$?
echo "rc=$rc"

echo
echo "=== 5. --registered with wrong pin -> expect 3, command not run ==="
echo "\$ TEKMERION_BWRAP_SHA256=deadbeef $RB --registered --allow /etc/hostname --log /tmp/rb4.log -- cat /etc/hostname"
env TEKMERION_BWRAP_SHA256=deadbeef $RB --registered --allow /etc/hostname --log /tmp/rb4.log -- cat /etc/hostname
rc=$?
echo "rc=$rc"

echo
echo "=== 6. --registered with no pin -> expect 3 ==="
echo "\$ env -u TEKMERION_BWRAP_SHA256 $RB --registered --allow /etc/hostname --log /tmp/rb5.log -- cat /etc/hostname"
env -u TEKMERION_BWRAP_SHA256 $RB --registered --allow /etc/hostname --log /tmp/rb5.log -- cat /etc/hostname
rc=$?
echo "rc=$rc"

echo
echo "=== 7. --registered with correct pin -> expect 0 ==="
echo "\$ TEKMERION_BWRAP_SHA256=$SHA $RB --registered --allow /etc/hostname --log /tmp/rb6.log -- cat /etc/hostname"
env TEKMERION_BWRAP_SHA256="$SHA" $RB --registered --allow /etc/hostname --log /tmp/rb6.log -- cat /etc/hostname
rc=$?
echo "rc=$rc"

echo
echo "=== 8. logging failure aborts before exec -> expect non-zero, marker absent ==="
echo "\$ $RB --allow /etc/hostname --log /proc/nonexistent/x.log -- sh -c 'touch /tmp/SHOULD_NOT_EXIST'"
$RB --allow /etc/hostname --log /proc/nonexistent/x.log -- sh -c 'touch /tmp/SHOULD_NOT_EXIST'
rc=$?
echo "rc=$rc"
if [ -e /tmp/SHOULD_NOT_EXIST ]; then
  echo "MARKER PRESENT: /tmp/SHOULD_NOT_EXIST exists (command ran)"
else
  echo "marker absent: /tmp/SHOULD_NOT_EXIST does not exist (command did not run)"
fi

echo
echo "=== 9. read-write workdir still works -> expect 0 + 'hi' ==="
echo "\$ $RB --allow-rw /tmp/rbwork --log /tmp/rb7.log -- sh -c 'echo hi > /tmp/rbwork/x && cat /tmp/rbwork/x'"
$RB --allow-rw /tmp/rbwork --log /tmp/rb7.log -- sh -c 'echo hi > /tmp/rbwork/x && cat /tmp/rbwork/x'
rc=$?
echo "rc=$rc"

echo
echo "=== bash -n ==="
bash -n "$RB"
echo "bash -n rc=$?"
