# 第三者のライセンス

KinaMoci のリポジトリと実行ファイルに含まれる、第三者の著作物と、その表示です。**バイナリを配るときは、このファイルも一緒に配ります。**

ここに書かないもの:

- 辞書パックの元データ: [sources.toml](sources.toml) と、各ファイルの中の表示(`kinamoci-dictool licenses` で一覧を出せます)
- 依存している Rust の crate: 許可するライセンスは [deny.toml](deny.toml)

## 言語モデル(`lm.kmlm`)

**このファイルは、KinaMoci のコード(MIT OR Apache-2.0)とは別のライセンスです。**

- 対象: 配布するパッケージの `data\lm.kmlm`(リポジトリには入っていません)
- 中身: Wikipedia 日本語版の文章から数えた、単語の 3-gram の統計。文章を語に区切り直して、出現の回数から確率を求め、少ないものを間引いています(元の文章は含みません)
- 出典: Wikipedia 日本語版の執筆者(<https://ja.wikipedia.org/>)。2025-12-29 の CirrusSearch のダンプ(content)
- ライセンス: Creative Commons 表示-継承 4.0 国際(CC BY-SA 4.0)。<https://creativecommons.org/licenses/by-sa/4.0/deed.ja>
- 無保証です。条件は、上のライセンスのとおりです

## Mozc のローマ字表と、記号・絵文字・顔文字・単漢字・異体字の表

- 対象: [data/romaji/default.tsv](data/romaji/default.tsv)。Mozc の `src/data/preedit/romanji-hiragana.tsv` をもとに、形式と並びを変え、項目を足し引きしています
- 対象: [data/candidates/](data/candidates/) の表。Mozc の `src/data/symbol/symbol.tsv`・`src/data/emoji/emoji_data.tsv`・`src/data/emoticon/emoticon.tsv`・`src/data/single_kanji/single_kanji.tsv`・`src/data/single_kanji/variant_rule.txt` から、読みで引ける形に作り直し、一部を除いています(`kinamoci-dictool import-candidates`)
- 実行ファイルに組み込まれます(`kinamoci-core` を含むもの)
- 入手先: <https://github.com/google/mozc>
- ライセンス: BSD-3-Clause

```text
Copyright 2010-2018, Google Inc.
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

  * Redistributions of source code must retain the above copyright
    notice, this list of conditions and the following disclaimer.
  * Redistributions in binary form must reproduce the above
    copyright notice, this list of conditions and the following disclaimer
    in the documentation and/or other materials provided with the
    distribution.
  * Neither the name of Google Inc. nor the names of its
    contributors may be used to endorse or promote products derived from
    this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```
