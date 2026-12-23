#!/usr/bin/env bash
# KinaMoci を Linux からアンインストールするスクリプト。
# 既定では設定・ユーザー辞書・学習データは残します。消すときは --remove-user-data を付けます。
#
# 使い方:
#   scripts/linux/uninstall.sh [--prefix DIR] [--remove-user-data]

set -euo pipefail

PREFIX="${HOME}/.local"
REMOVE_USER_DATA=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --prefix)
            PREFIX="$2"
            shift 2
            ;;
        --remove-user-data)
            REMOVE_USER_DATA=1
            shift
            ;;
        -h|--help)
            sed -n '2,6p' "$0" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *)
            echo "不明なオプションです: $1" >&2
            exit 2
            ;;
    esac
done

SYSTEMD_USER_DIR="${XDG_CONFIG_HOME:-${HOME}/.config}/systemd/user"
SERVICE_FILE="${SYSTEMD_USER_DIR}/kinamoci-server.service"

if command -v systemctl >/dev/null 2>&1 && systemctl --user status >/dev/null 2>&1; then
    systemctl --user disable --now kinamoci-server.service 2>/dev/null || true
fi

if [[ -x "${PREFIX}/bin/kinamoci-ctl" ]]; then
    "${PREFIX}/bin/kinamoci-ctl" stop >/dev/null 2>&1 || true
fi

rm -f "${SERVICE_FILE}"
if command -v systemctl >/dev/null 2>&1 && systemctl --user status >/dev/null 2>&1; then
    systemctl --user daemon-reload 2>/dev/null || true
fi

rm -f "${PREFIX}/bin/kinamoci-server"
rm -f "${PREFIX}/bin/kinamoci-ctl"
rm -f "${PREFIX}/lib/fcitx5/kinamoci.so"
rm -f "${PREFIX}/lib64/fcitx5/kinamoci.so"
rm -f "${PREFIX}/share/fcitx5/addon/kinamoci.conf"
rm -f "${PREFIX}/share/fcitx5/inputmethod/kinamoci.conf"
rm -rf "${PREFIX}/share/kinamoci/data"
rmdir "${PREFIX}/share/kinamoci" 2>/dev/null || true

if [[ "${REMOVE_USER_DATA}" -eq 1 ]]; then
    rm -rf "${XDG_DATA_HOME:-${HOME}/.local/share}/kinamoci"
    rm -rf "${XDG_STATE_HOME:-${HOME}/.local/state}/kinamoci"
    rm -f "${XDG_CONFIG_HOME:-${HOME}/.config}/kinamoci/user-dictionary.tsv"
    echo "学習・記録・ユーザー辞書も削除しました(settings.json は残しています)。"
else
    echo "設定・ユーザー辞書・学習データは残しています。"
fi

echo "アンインストールが完了しました。fcitx5 を使っている場合は fcitx5 -r で再起動してください。"
