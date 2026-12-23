#!/usr/bin/env bash
# KinaMoci を Linux にビルド・配置するスクリプト。
#
# 使い方:
#   scripts/linux/install.sh [--prefix DIR] [--data-dir DIR] [--skip-fcitx5] [--skip-systemd]
#
# 既定の配置先:
#   バイナリ:          $HOME/.local/bin/kinamoci-server, kinamoci-ctl
#   辞書データ:        $HOME/.local/share/kinamoci/data/
#   fcitx5 アドオン:   $PREFIX/lib/fcitx5/kinamoci.so と $PREFIX/share/fcitx5/{addon,inputmethod}/kinamoci.conf
#   systemd サービス:  $XDG_CONFIG_HOME/systemd/user/kinamoci-server.service (既定: ~/.config/systemd/user/)

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
PREFIX="${HOME}/.local"
DATA_DIR=""
SKIP_FCITX5=0
SKIP_SYSTEMD=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --prefix)
            PREFIX="$2"
            shift 2
            ;;
        --data-dir)
            DATA_DIR="$2"
            shift 2
            ;;
        --skip-fcitx5)
            SKIP_FCITX5=1
            shift
            ;;
        --skip-systemd)
            SKIP_SYSTEMD=1
            shift
            ;;
        -h|--help)
            sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *)
            echo "不明なオプションです: $1" >&2
            exit 2
            ;;
    esac
done

BINDIR="${PREFIX}/bin"
DATADIR="${PREFIX}/share/kinamoci/data"
SYSTEMD_USER_DIR="${XDG_CONFIG_HOME:-${HOME}/.config}/systemd/user"

echo "[1/4] kinamoci-server と kinamoci-ctl をビルドします..."
(cd "${REPO_ROOT}" && cargo build --release --locked -p kinamoci-server)

install -d "${BINDIR}"
install -m 0755 "${REPO_ROOT}/target/release/kinamoci-server" "${BINDIR}/kinamoci-server"
install -m 0755 "${REPO_ROOT}/target/release/kinamoci-ctl" "${BINDIR}/kinamoci-ctl"
echo "  配置しました: ${BINDIR}/kinamoci-server, ${BINDIR}/kinamoci-ctl"

echo "[2/4] 辞書データを確認します..."
if [[ -z "${DATA_DIR}" && -d "${REPO_ROOT}/build" ]]; then
    DATA_DIR="${REPO_ROOT}/build"
fi
if [[ -n "${DATA_DIR}" && -d "${DATA_DIR}" ]]; then
    install -d "${DATADIR}"
    copied=0
    for f in "${DATA_DIR}"/*.kmdic "${DATA_DIR}"/*.kmcon "${DATA_DIR}"/*.kmlm; do
        if [[ -f "${f}" ]]; then
            install -m 0644 "${f}" "${DATADIR}/"
            copied=$((copied + 1))
        fi
    done
    if [[ "${copied}" -gt 0 ]]; then
        echo "  辞書ファイルを ${copied} 個コピーしました: ${DATADIR}"
    else
        echo "  注意: ${DATA_DIR} に .kmdic / .kmcon ファイルが見つかりませんでした。"
        echo "  あとで辞書を ${DATADIR} に置いてください。"
    fi
else
    echo "  注意: 辞書ディレクトリが見つかりません。あとで辞書を ${DATADIR} に置いてください。"
fi

if [[ "${SKIP_FCITX5}" -eq 0 ]]; then
    echo "[3/4] fcitx5 アドオンをビルド・配置します..."
    BUILD_DIR="$(mktemp -d)"
    trap 'rm -rf "${BUILD_DIR}"' EXIT
    cmake -S "${REPO_ROOT}/frontends/fcitx5" -B "${BUILD_DIR}" \
        -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_INSTALL_PREFIX="${PREFIX}" \
        -DKINAMOCI_BUILD_TESTS=OFF
    cmake --build "${BUILD_DIR}" -j"$(nproc)"
    cmake --install "${BUILD_DIR}"
    echo "  fcitx5 アドオンを ${PREFIX} に配置しました。"
    if [[ "${PREFIX}" != "/usr" && "${PREFIX}" != "/usr/local" ]]; then
        echo ""
        echo "  [重要] ユーザー領域 (${PREFIX}) に fcitx5 アドオンを入れたため、"
        echo "  ログイン環境変数に以下を設定してから fcitx5 を再起動してください:"
        echo "    export FCITX_ADDON_DIRS=\"${PREFIX}/lib/fcitx5:/usr/lib/x86_64-linux-gnu/fcitx5:/usr/lib/fcitx5\""
        echo "    export XDG_DATA_DIRS=\"${PREFIX}/share:\${XDG_DATA_DIRS:-/usr/local/share:/usr/share}\""
    fi
else
    echo "[3/4] fcitx5 アドオンのビルドをスキップしました (--skip-fcitx5)"
fi

if [[ "${SKIP_SYSTEMD}" -eq 0 ]]; then
    echo "[4/4] systemd ユーザーサービスを配置します..."
    install -d "${SYSTEMD_USER_DIR}"
    sed "s|@BINDIR@|${BINDIR}|g" \
        "${REPO_ROOT}/packaging/linux/kinamoci-server.service.in" \
        > "${SYSTEMD_USER_DIR}/kinamoci-server.service"
    if command -v systemctl >/dev/null 2>&1 && systemctl --user status >/dev/null 2>&1; then
        systemctl --user daemon-reload
        systemctl --user enable --now kinamoci-server.service
        echo "  kinamoci-server.service を有効化・起動しました。"
    else
        echo "  サービスファイルを配置しました: ${SYSTEMD_USER_DIR}/kinamoci-server.service"
        echo "  (systemd ユーザーセッションが動いていないため、自動起動はスキップしました)"
    fi
else
    echo "[4/4] systemd サービスの設定をスキップしました (--skip-systemd)"
fi

echo ""
echo "完了しました。状態の確認は scripts/linux/status.sh で行えます。"
