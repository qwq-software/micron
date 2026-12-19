#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
unset MICRON_TEST_SCENE
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
isolate() {
    export MICRON_PROJECTS_DIR="$scratch/$1/projects" MICRON_SETTINGS_DIR="$scratch/$1/settings"
    mkdir -p "$MICRON_PROJECTS_DIR" "$MICRON_SETTINGS_DIR"
}
run_suite() {
    # The runner bundles one entry per scene. Fail if a new file is omitted.
    for file in tests/ui/"$1"/*.test.tsx; do
        [ "${file##*/}" = all.test.tsx ] && continue
        name=${file##*/}
        grep -Fqx "import \"./${name%.tsx}\";" "tests/ui/$1/all.test.tsx" || {
            echo "Missing test module in $1/all.test.tsx: $name" >&2
            exit 1
        }
    done
    isolate "$1"
    MICRON_TEST_SCENE="$1" nsh test "tests/ui/$1/all.test.tsx"
}
isolate welcome
cargo test --locked -p micron-ui-tests --lib first_launch_profile -- --ignored
run_suite blank
run_suite seeded
isolate desktop
MICRON_TEST_SCENE=seeded cargo test --locked -p micron-ui-tests --lib desktop:: -- --ignored --test-threads=1
