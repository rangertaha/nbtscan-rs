#!/bin/sh
# Runs nbtscan and nbtscan-rs with the same arguments and compares stdout,
# stderr and exit codes.
#
# With a loopback target (the default, 127.0.0.1), everything runs inside a
# throwaway user and network namespace (unshare -rn), where
# tests/fakenbns.py answers on UDP port 137 of 127.0.0.1 to 127.0.0.8 with a
# different name table on each address. No packet leaves the namespace and
# no root is needed.
#
# Any other target is scanned for real, from this machine. Only give one you
# own or are allowed to scan.
#
# Usage: scripts/compare.sh [path/to/nbtscan-rs] [target]
#   NBTSCAN  the nbtscan to compare with (default: nbtscan)
#   VERBOSE  set to 1 to print both outputs for every case that differs
# Exit status is 1 if a case differs that isn't listed as a known difference.

set -u

RS=${1:-target/release/nbtscan-rs}
TARGET=${2:-127.0.0.1}
NBTSCAN=${NBTSCAN:-nbtscan}
here=$(dirname "$(realpath "$0")")

if [ "${NBTSCAN_COMPARE_NS:-}" != 1 ]; then
    command -v "$NBTSCAN" >/dev/null || { echo "nbtscan is not installed" >&2; exit 2; }
    [ -x "$RS" ] || { echo "$RS not found, run make build" >&2; exit 2; }
    RS=$(realpath "$RS")
    NBTSCAN=$(command -v "$NBTSCAN")
    export NBTSCAN
    case $TARGET in
        127.*)
            command -v python3 >/dev/null || { echo "python3 is needed for the fake responder" >&2; exit 2; }
            unshare -rn true 2>/dev/null || {
                echo "can't create a user and network namespace (unshare -rn)" >&2
                exit 2
            }
            export NBTSCAN_COMPARE_NS=1
            exec unshare -rn sh "$0" "$RS" "$TARGET"
            ;;
    esac
fi

tmp=$(mktemp -d)
fake=
cleanup() {
    [ -n "$fake" ] && kill "$fake" 2>/dev/null
    rm -rf "$tmp"
}
trap cleanup EXIT

if [ "${NBTSCAN_COMPARE_NS:-}" = 1 ]; then
    ip link set lo up
    mkfifo "$tmp/ready"
    python3 "$here/../tests/fakenbns.py" >"$tmp/ready" &
    fake=$!
    read -r _ <"$tmp/ready"
    T=127.0.0.1
    R=127.0.0.1-8
else
    T=$TARGET
    R=$TARGET
fi

printf '%s\n' "$T" 127.0.0.2 > "$tmp/hosts"
printf '# hosts\n%s\n\n127.0.0.2\n127.0.0.5-6\n' "$T" > "$tmp/hosts-comments"

# Known, intended differences (see README). Output is still shown with
# VERBOSE=1 but they don't fail the run.
W="-t 300"
# nbtscan prints "Incomplete packet, N bytes long." for the truncated reply
# from 127.0.0.4.
known="$W -v $R|$W -v -h $R|$W -q -v $R"
# -d: nbtscan prints the flags of each name with the bytes swapped, and the
# "Incomplete packet" line.
known="$known|$W -d $T|$W -d $R"
# Bad options and targets: nbtscan prints its message and the usage on
# stdout; nbtscan-rs prints one line on stderr.
known="$known|$W bad|$W 127.0.0.1-300|$W -h $T|$W -v -l $T|$W -v -e $T|-t 0 $T|$W -m x $T|"
# -f: nbtscan warns about comments and blank lines and doesn't take ranges.
known="$known|$W -f $tmp/hosts-comments"
# -r while the fake responder holds port 137: the error text differs.
known="$known|$W -r $T"
# -b 0: the warning text differs.
known="$known|$W -b 0 $T"
# Error text for a file that can't be opened.
known="$known|$W -f $tmp/nonexistent"

# Masks what changes from run to run (the transaction ID in -d) and drops
# message prefixes so the text is compared.
norm() {
    sed -E \
        -e 's#^nbtscan-rs: ##' \
        -e 's#^Transaction ID: 0x[0-9a-f]+ \([0-9]+\)$#Transaction ID: X#'
}

same=0
known_diff=0
diff_count=0

run_case() {
    args=$1
    # shellcheck disable=SC2086
    "$NBTSCAN" $args >"$tmp/a.out" 2>"$tmp/a.err"; a=$?
    # shellcheck disable=SC2086
    "$RS" $args >"$tmp/b.out" 2>"$tmp/b.err"; b=$?
    norm <"$tmp/a.out" >"$tmp/a.n"; norm <"$tmp/b.out" >"$tmp/b.n"
    norm <"$tmp/a.err" >"$tmp/a.en"; norm <"$tmp/b.err" >"$tmp/b.en"

    status=same
    if [ "$a" != "$b" ] || ! cmp -s "$tmp/a.n" "$tmp/b.n" || ! cmp -s "$tmp/a.en" "$tmp/b.en"; then
        status=differs
    fi
    case "|$known|" in
        *"|$args|"*) [ $status = differs ] && status="differs (known)" ;;
    esac
    case $status in
        same) same=$((same + 1)) ;;
        differs) diff_count=$((diff_count + 1)) ;;
        *) known_diff=$((known_diff + 1)) ;;
    esac
    printf '%-17s %s\n' "$status" "$(echo "$args" | sed "s#$tmp/##g")"
    if [ "$status" = differs ] || { [ "$status" != same ] && [ "${VERBOSE:-0}" = 1 ]; }; then
        echo "  exit: nbtscan $a, nbtscan-rs $b"
        diff -u "$tmp/a.n" "$tmp/b.n" | sed -e '1,2d' -e 's/^/  /'
        diff -u "$tmp/a.en" "$tmp/b.en" | sed -e '1,2d' -e 's/^/  /'
    fi
}

run_case "$T"
run_case "$W $R"
run_case "$W -v $R"
run_case "$W -v -h $R"
run_case "$W -s : $R"
run_case "$W -s ab $R"
run_case "$W -v -s : $R"
run_case "$W -v -h -s , $R"
run_case "$W -e $R"
run_case "$W -l $R"
run_case "$W -e -s : $T"
run_case "$W -l -s : $T"
run_case "$W -q $R"
run_case "$W -q -v $R"
run_case "$W -d $T"
run_case "$W -m 1 $R"
run_case "$W -b 100000 $R"
run_case "$W -f $tmp/hosts"
run_case "$W -f $tmp/hosts-comments"
run_case "$W -r $T"
if [ "${NBTSCAN_COMPARE_NS:-}" = 1 ]; then
    run_case "$W 127.0.0.0/29"
    run_case "$W 127.0.0.3"
    run_case "$W -v 127.0.0.6-7"
    run_case "$W -v -h 127.0.0.6-7"
    run_case "$W -s : 127.0.0.4-5"
fi
run_case "$W bad"
run_case "$W 127.0.0.1-300"
run_case "$W -h $T"
run_case "$W -v -l $T"
run_case "$W -v -e $T"
run_case "-t 0 $T"
run_case "$W -m x $T"
run_case "$W -b 0 $T"
run_case "$W -f $tmp/nonexistent"

echo
echo "$same same, $known_diff known differences, $diff_count unexpected differences"
[ "$diff_count" = 0 ]
