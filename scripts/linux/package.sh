#!/usr/bin/env bash
# ビルド済みのバイナリと fcitx5 アドオンを dist/ に .tar.zst でまとめるスクリプト。
#
# 使い方:
#   scripts/linux/package.sh [--fcitx5-build DIR] [--version VER]

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' "${REPO_ROOT}/Cargo.toml" | head -n 1)"
FCITX5_BUILD=""

while [[ $# -gt 0 ]]; do
    case "$1" in
        --fcitx5-build)
            FCITX5_BUILD="$2"
            shift 2
            ;;
        --version)
            VERSION="$2"
            shift 2
            ;;
        *)
            echo "不明なオプションです: $1" >&2
            exit 2
            ;;
    esac
done

PKG_NAME="kinamoci-${VERSION}-linux-x86_64"
STAGE="${REPO_ROOT}/dist/${PKG_NAME}"
ARCHIVE="${REPO_ROOT}/dist/${PKG_NAME}.tar.zst"

rm -rf "${STAGE}"
mkdir -p \
    "${STAGE}/usr/bin" \
    "${STAGE}/usr/lib/fcitx5" \
    "${STAGE}/usr/share/fcitx5/addon" \
    "${STAGE}/usr/share/fcitx5/inputmethod" \
    "${STAGE}/usr/lib/systemd/user" \
    "${STAGE}/usr/share/licenses/kinamoci"

install -m 0755 "${REPO_ROOT}/target/release/kinamoci-server" "${STAGE}/usr/bin/"
install -m 0755 "${REPO_ROOT}/target/release/kinamoci-ctl" "${STAGE}/usr/bin/"

if [[ -n "${FCITX5_BUILD}" && -f "${FCITX5_BUILD}/kinamoci.so" ]]; then
    install -m 0755 "${FCITX5_BUILD}/kinamoci.so" "${STAGE}/usr/lib/fcitx5/"
    install -m 0644 "${FCITX5_BUILD}/kinamoci.conf" "${STAGE}/usr/share/fcitx5/addon/kinamoci.conf"
    install -m 0644 "${FCITX5_BUILD}/kinamoci-im.conf" "${STAGE}/usr/share/fcitx5/inputmethod/kinamoci.conf"
fi

sed "s|@BINDIR@|/usr/bin|g" \
    "${REPO_ROOT}/packaging/linux/kinamoci-server.service.in" \
    > "${STAGE}/usr/lib/systemd/user/kinamoci-server.service"
chmod 644 "${STAGE}/usr/lib/systemd/user/kinamoci-server.service"

install -m 0644 "${REPO_ROOT}/LICENSE-MIT" "${STAGE}/usr/share/licenses/kinamoci/"
install -m 0644 "${REPO_ROOT}/LICENSE-APACHE" "${STAGE}/usr/share/licenses/kinamoci/"
install -m 0644 "${REPO_ROOT}/docs/linux.md" "${STAGE}/README-linux.md"

tar -C "${REPO_ROOT}/dist" -cf - "${PKG_NAME}" | zstd -T0 -19 -f -o "${ARCHIVE}"
(cd "${REPO_ROOT}/dist" && sha256sum "${PKG_NAME}.tar.zst" > "${PKG_NAME}.tar.zst.sha256")
rm -rf "${STAGE}"

echo "作成しました: ${ARCHIVE}"
cat "${ARCHIVE}.sha256"
