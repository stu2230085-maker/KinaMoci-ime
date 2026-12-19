#!/usr/bin/env bash
# next-prerelease.sh と set-version.sh のテスト。使い方: bash scripts/release/test-prerelease.sh
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
fail=0
tags=$'v0.5.2\nv0.5.10\nlm-v1\nv0.6.0-alpha.2\nv0.6.0-alpha.10\nv0.6.0-alpha.9\nv0.7.0-beta.1\nv0.7.0-alpha.3\nv0x6.0-beta.5'

next() { # 期待(失敗なら ng) 通道 版
    local got
    got=$(bash "$here/next-prerelease.sh" "$2" "$3" <<<"$tags" 2>/dev/null) || got=ng
    [ "$got" = "$1" ] || { echo "NG: $2 $3 は $1 のはずが $got"; fail=1; }
}
next 0.6.0-alpha.11 alpha 0.6.0   # 数の順で最大の次(9 と 10 を、文字の順で比べない)
next 0.6.0-beta.1 beta 0.6.0      # 「.」を「何でもよい 1 文字」と扱わない(v0x6.0-beta.5)
next 0.7.0-beta.2 beta 0.7.0
next ng alpha 0.7.0               # beta のあとの alpha
next ng alpha 0.5.2               # もう出した版
next ng alpha 0.5.9               # 最新の正式な版(0.5.10)より古い
next 0.5.11-alpha.1 alpha 0.5.11
next ng stable 0.6.0
next ng alpha 0.6
next ng alpha '0.6.0; echo x'
next ng alpha 0.6.0-alpha.1

dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
printf '[workspace.package]\nversion = "0.5.2"\n\n[workspace.dependencies]\nserde = "1"\n\n[x]\nversion = "9.9.9"\n' > "$dir/Cargo.toml"
printf '[[package]]\nname = "kinamoci-core"\nversion = "0.5.2"\n\n[[package]]\nname = "serde"\nversion = "1.0.0"\n\n[[package]]\nname = "kinamoci-update"\nversion = "0.5.1"\ndependencies = [\n "serde",\n]\n' > "$dir/Cargo.lock"
(cd "$dir" && bash "$here/set-version.sh" 0.6.0-alpha.1 2>/dev/null) || { echo 'NG: set-version.sh が失敗しました'; fail=1; }
[ "$(grep -h '^version' "$dir/Cargo.toml" | tr '\n' ' ')" = 'version = "0.6.0-alpha.1" version = "9.9.9" ' ] || { echo 'NG: Cargo.toml'; cat "$dir/Cargo.toml"; fail=1; }
[ "$(grep -h '^version' "$dir/Cargo.lock" | tr '\n' ' ')" = 'version = "0.6.0-alpha.1" version = "1.0.0" version = "0.6.0-alpha.1" ' ] || { echo 'NG: Cargo.lock'; cat "$dir/Cargo.lock"; fail=1; }
if (cd "$dir" && bash "$here/set-version.sh" 0.6.0-rc.1 2>/dev/null); then echo 'NG: rc を受け付けました'; fail=1; fi

if [ "$fail" -eq 0 ]; then echo 'test-prerelease.sh: OK'; fi
exit "$fail"
