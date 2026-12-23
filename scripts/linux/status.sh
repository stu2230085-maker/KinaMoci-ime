#!/usr/bin/env bash
# KinaMoci の Linux での動作状態を表示するスクリプト。

set -euo pipefail

PREFIX="${1:-${HOME}/.local}"
CTL="${PREFIX}/bin/kinamoci-ctl"
if [[ ! -x "${CTL}" ]] && command -v kinamoci-ctl >/dev/null 2>&1; then
    CTL="$(command -v kinamoci-ctl)"
fi

echo "=== kinamoci-server ==="
if [[ -x "${CTL}" ]]; then
    "${CTL}" status || true
else
    echo "kinamoci-ctl が見つかりません (${PREFIX}/bin/kinamoci-ctl)"
fi

echo ""
echo "=== systemd (user) ==="
if command -v systemctl >/dev/null 2>&1 && systemctl --user status >/dev/null 2>&1; then
    systemctl --user is-enabled kinamoci-server.service 2>/dev/null || echo "not enabled"
    systemctl --user is-active kinamoci-server.service 2>/dev/null || echo "not active"
else
    echo "systemd user session is not available"
fi

echo ""
echo "=== sockets ==="
if [[ -n "${XDG_RUNTIME_DIR:-}" ]]; then
    RUNTIME_DIR="${XDG_RUNTIME_DIR%/}/kinamoci"
else
    TMP_BASE="${TMPDIR:-/tmp}"
    RUNTIME_DIR="${TMP_BASE%/}/kinamoci-$(id -u)"
fi
for sock in control.sock ime.sock; do
    if [[ -S "${RUNTIME_DIR}/${sock}" ]]; then
        echo "  ok: ${RUNTIME_DIR}/${sock}"
    else
        echo "  missing: ${RUNTIME_DIR}/${sock}"
    fi
done

echo ""
echo "=== fcitx5 addon ==="
found=0
for path in \
    "${PREFIX}/lib/fcitx5/kinamoci.so" \
    "${PREFIX}/lib64/fcitx5/kinamoci.so" \
    "/usr/local/lib/fcitx5/kinamoci.so" \
    "/usr/lib/fcitx5/kinamoci.so" \
    "/usr/lib/x86_64-linux-gnu/fcitx5/kinamoci.so"; do
    if [[ -f "${path}" ]]; then
        echo "  found: ${path}"
        found=1
    fi
done
if [[ "${found}" -eq 0 ]]; then
    echo "  not found"
fi
