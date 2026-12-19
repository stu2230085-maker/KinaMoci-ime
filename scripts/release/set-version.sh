#!/usr/bin/env bash
# Cargo.toml と Cargo.lock の、KinaMoci の版を書き換える。先行版のビルドの中だけで使う(コミットしない)。
# 使い方: set-version.sh <版(0.6.0-alpha.1 など)>     リポジトリのルートで実行する
#
# 実行ファイルの版・設定画面の表示・更新の確かめは、どれも Cargo の版(CARGO_PKG_VERSION)を見るので、ここだけ替えればそろう。
# 正式な版は、release-please が書き換える。
set -euo pipefail
version=${1:?使い方: set-version.sh <版>}
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-(alpha|beta)\.[0-9]+)?$ ]] || { echo "::error::版の形が違います: $version" >&2; exit 1; }

# Cargo.toml: 最初の version = "…"([workspace.package])
awk -v v="$version" '!done && /^version = "/ { sub(/"[^"]*"/, "\"" v "\""); done = 1 } { print } END { exit !done }' Cargo.toml > Cargo.toml.new
# Cargo.lock: kinamoci- で始まるクレートの version
awk -v v="$version" '
    /^\[\[package\]\]/ { ours = 0 }
    /^name = "kinamoci-/ { ours = 1 }
    ours && /^version = "/ { sub(/"[^"]*"/, "\"" v "\""); n++ }
    { print }
    END { exit !n }' Cargo.lock > Cargo.lock.new
mv Cargo.toml.new Cargo.toml
mv Cargo.lock.new Cargo.lock
echo "版を $version にしました" >&2
