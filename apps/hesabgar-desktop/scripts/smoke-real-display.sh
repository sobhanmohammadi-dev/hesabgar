#!/usr/bin/env bash
# Manual real-display smoke test for hesabgar-desktop.
# Run on a machine with X11 or Wayland and OpenGL. It starts the app for a
# few seconds and fails if it exits before the timeout or cannot start.
set -u

if [ -z "${DISPLAY:-}" ] && [ -z "${WAYLAND_DISPLAY:-}" ]; then
    echo "smoke-real-display: no DISPLAY or WAYLAND_DISPLAY; run on a desktop session" >&2
    exit 2
fi

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
cd "$root" || exit 1

timeout 8s cargo run -p hesabgar-desktop --locked
status=$?
if [ "$status" -eq 124 ]; then
    echo "smoke-real-display: app stayed open for 8 seconds"
    exit 0
fi
echo "smoke-real-display: app exited with status $status" >&2
exit "$status"
