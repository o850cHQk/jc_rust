#!/usr/bin/env bash
# Compares the Rust port against the C reference, frame by frame.
#
# Both engines are run with a deterministic RNG seed and a per-frame RGB hash
# of the presented image; the hash sequences must be identical.
#
#   tools/compare.sh "ttm <NAME>" "ads <NAME> <TAG>" ...
#
# Each argument is one whole case, so quote it.
#
# Environment:
#   C_BIN   path to the reference C binary      (default: ./jc_reborn)
#   R_BIN   path to the Rust binary             (default: target/release/jc_reborn)
#   DATA    directory holding RESOURCE.MAP      (default: the current directory)

set -u

C_BIN=${C_BIN:-./jc_reborn}
R_BIN=${R_BIN:-target/release/jc_reborn}
DATA=${DATA:-.}
SEED=${SEED:-88172645463325252}
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

pass=0
fail=0

run_case() {
    local label="$1"; shift

    ( cd "$DATA" && SDL_VIDEODRIVER=dummy JC_FRAME_HASH=1 JC_DET_SEED=$SEED \
        timeout "${TIMEOUT:-180}" "$C_BIN" window nosound "$@" ) | grep FRAME > "$WORK/c.txt"
    ( cd "$DATA" && SDL_VIDEODRIVER=dummy JC_FRAME_HASH=1 JC_DET_SEED=$SEED \
        timeout "${TIMEOUT:-180}" "$R_BIN" window nosound "$@" ) | grep FRAME > "$WORK/r.txt"

    local c_frames r_frames
    c_frames=$(wc -l < "$WORK/c.txt")
    r_frames=$(wc -l < "$WORK/r.txt")

    if [ "$c_frames" -eq 0 ] || [ "$r_frames" -eq 0 ]; then
        echo "SKIP $label (no frames: C=$c_frames Rust=$r_frames)"
        fail=$((fail + 1))
        return
    fi

    if diff -q "$WORK/c.txt" "$WORK/r.txt" > /dev/null; then
        echo "PASS $label ($c_frames frames)"
        pass=$((pass + 1))
    else
        local n
        n=$(diff "$WORK/c.txt" "$WORK/r.txt" | grep -c '^<')
        echo "FAIL $label ($n/$c_frames frames differ)"
        diff "$WORK/c.txt" "$WORK/r.txt" | head -6 | sed 's/^/     /'
        fail=$((fail + 1))
    fi
}

for spec in "$@"; do
    read -r -a case_args <<< "$spec"
    run_case "$spec" "${case_args[@]}"
done

echo "---- $pass passed, $fail failed"
[ "$fail" -eq 0 ]
