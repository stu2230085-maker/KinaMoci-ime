<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/brand/banner-dark.svg">
  <img alt="KinaMoci — きなこもち？いや KinaMoci" src="assets/brand/banner-light.svg">
</picture>

# KinaMoci

KinaMoci-IME(きなもち)は、Rust で一から書いている日本語入力(IME)です。変換エンジンも自作で、Mozc のフォークではありません。

## いまの段階

開発中です。配布版(zip・インストーラー)は、まだありません。

- **できること(ソースからビルドして使う):** Windows の入力メソッドとして登録し、ローマ字で打って Space で、文節ごとに変換する。← → で文節を移り、Shift+← → で文節の長さを変え、Enter で確定する。変換中は候補ウィンドウが出て、数字キー(1〜9)でも候補を選べる。半角/全角キーで、ひらがなと直接入力を切り替える(ターミナルや VSCode などでは、直接入力から始まる)。対象は 64 ビットのアプリ
- **まだないもの:** 学習。語のつながりの統計(3-gram)は、変換にまだ使わない

## 名前

| 表記 | 使う場面 |
|---|---|
| **KinaMoci** | 固有名詞として呼ぶとき(文章の中、リポジトリ名など)。読みは「きなもち」 |
| **KinaMoci-IME** | 何のソフトかを示したいとき(説明文、OS の入力方式の一覧に出す名前など) |
| `kinamoci` | コードやコマンドの中(クレート名 `kinamoci-*`、実行ファイル名 `kinamoci`) |

## 構成

| クレート | 役割 |
|---|---|
| [`kinamoci-dict`](crates/kinamoci-dict) | 辞書形式の読み書き、ダブル配列トライ |
| [`kinamoci-core`](crates/kinamoci-core) | ローマ字変換、ラティス、ビタビ探索、N-best、公開 API |
| [`kinamoci-dictool`](crates/kinamoci-dictool) | 元データ(Mozc・SudachiDict など)から辞書を作るツール |
| [`kinamoci-cli`](crates/kinamoci-cli) | ターミナルで試す CLI(`kinamoci` コマンド) |
| [`kinamoci-eval`](crates/kinamoci-eval) | 変換の正解率を測る評価ツール |
| [`kinamoci-corpus`](crates/kinamoci-corpus) | Wikipedia などから、コーパス・評価セット・n-gram を作るツール |
| [`kinamoci-ipc`](crates/kinamoci-ipc) | 設定ファイルと、プロセス間の通信(名前付きパイプ)の型とクライアント |
| [`kinamoci-server`](crates/kinamoci-server) | 変換エンジンを持つ別プロセス。状態の表示と停止の `kinamoci-ctl` も入る |
| [`kinamoci-tsf`](crates/kinamoci-tsf) | Windows の入力メソッド(TSF の DLL) |
| [`kinamoci-settings`](crates/kinamoci-settings) | 設定画面(GPUI) |

`data/` には、リポジトリに入れる小さいデータ(ローマ字表、品詞の対応表、テスト用の辞書、評価用のテストセット)を置きます。
辞書の元データや生成した辞書は大きいのでリポジトリに入れず、`work/` と `build/` に置きます(どちらも `.gitignore` で除外)。

辞書は `.kmdic`、連接表は `.kmcon` という独自のバイナリ形式です。形式の説明は [docs/format.md](docs/format.md) にあります。

今後の予定は [ROADMAP.md](ROADMAP.md) にあります。

## ビルド

Rust 1.95 以降(edition 2024)が必要です。設定画面(`kinamoci-settings`)だけは、1.100 以降が必要です。Linux では、設定画面のビルドに `libfontconfig1-dev libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev libx11-xcb-dev libxcb1-dev libvulkan-dev libzstd-dev libssl-dev`(Ubuntu の名前)も要ります。

```sh
cargo build
cargo test
```

## 辞書を作る

辞書の元データはリポジトリに入れず、取得スクリプトで `work/sources/` に取得します。取得するバージョンとライセンスは [sources.toml](sources.toml)、ファイルごとの sha256 は `scripts/fetch/*.sha256` にあります。

```sh
scripts/fetch/mozc.sh                                    # Mozc の辞書を取得(約 93MB。bash・curl が必要)
cargo run --release -p kinamoci-dictool -- import-mozc   # build/base-mozc.kmdic と build/mozc.kmcon を作る
cargo run --release -p kinamoci-dictool -- lookup build/base-mozc.kmdic きょう --connection build/mozc.kmcon
```

SudachiDict の名詞(基本の辞書にない語)は、別の辞書パック `build/sudachi.kmdic` にします。基本の辞書と連接表を先に作ってください。

```sh
scripts/fetch/sudachi.sh                                    # SudachiDict(core)を取得(約 35MB。展開すると約 270MB)
cargo run --release -p kinamoci-dictool -- import-sudachi   # build/sudachi.kmdic を作る(約 78 万語)
cargo run --release -p kinamoci-cli -- convert --dict build/base-mozc.kmdic --dict build/sudachi.kmdic mokushoku
```

`--dict` を2回渡すと、2つの辞書を合わせて変換します。

Windows では、取得スクリプトは Git Bash で、`cargo` は PowerShell で実行してください。

## 変換を試す

辞書を作ったら、ローマ字かひらがなを変換できます。

```sh
cargo run --release -p kinamoci-cli -- convert kyouhaiitenkidesune          # 今日はいい天気ですね
cargo run --release -p kinamoci-cli -- convert --segments きょうはいいてんき  # 語の区切り・品詞・コストも表示
cargo run --release -p kinamoci-cli -- convert -n 5 kisya                   # 上位5件の候補
cargo run --release -p kinamoci-cli -- interactive                          # 対話モード
```

対話モードでは、1行入れて Enter を押すたびに候補を出します。`:s 番号` でその候補の語の区切りと品詞、`:n 数` で候補の数の変更、`:q` で終わります。

Mozc の辞書を取得しなくても、テスト用のミニ辞書(`data/testdict/`、34語)で試せます。

```sh
cargo run --release -p kinamoci-dictool -- build-connection data/testdict/mini-connection.tsv -o build/mini.kmcon
cargo run --release -p kinamoci-dictool -- build data/testdict/mini.tsv -o build/mini.kmdic --name mini --connection build/mini.kmcon
cargo run --release -p kinamoci-cli -- convert --dict build/mini.kmdic --connection build/mini.kmcon kyoutoasobu
```

## Windows で使う(開発版)

配布版(zip)の入れ方は [docs/install.md](docs/install.md)、リリースの作り方は [docs/release.md](docs/release.md) です。以下は、ソースから作って使う手順です。

**開発中のものです。** 登録や解除の失敗で、日本語が入力できなくなるおそれがあります。先に [docs/recovery.md](docs/recovery.md)(戻し方)を読んでください。Microsoft IME が日本語の言語リストにないと、登録は止まります。

上の「辞書を作る」で `build/` に辞書を作ってから、PowerShell で実行します。

```powershell
cargo build --release -p kinamoci-tsf -p kinamoci-server
scripts\windows\install.ps1      # 登録する(管理者権限。昇格を求められる)
scripts\windows\status.ps1       # 状態を調べる
scripts\windows\uninstall.ps1    # 登録を消す
```

登録しても、既定の入力方式は変わりません。Win+Space で「日本語 - KinaMoci」に切り替えます。詳しくは [docs/windows.md](docs/windows.md) です。

## 評価

テストセット(`data/eval/*.tsv`)を変換して、1位の正解率・N位以内の正解率などを測ります。形式・指標・基準値は [data/eval/README.md](data/eval/README.md) にあります。

```sh
cargo run --release -p kinamoci-eval -- --failures --compare data/eval/baseline/mozc.json
```

## コーパスを作る

Wikipedia 日本語版を Sudachi で解析し、KinaMoci の語の単位に区切り直したコーパスと、評価セットを作ります。語のつながりの統計(n-gram)と連接コストの数え直しに使います。重い処理なので Linux の VM で動かす想定で、作り方は [docs/corpus.md](docs/corpus.md) にあります。

Wikipedia の文章は CC BY-SA 4.0 なので、作ったもの(`work/corpus/`)はリポジトリに入れません。

## 貢献

Issue と Pull Request を歓迎します。貢献は、MIT OR Apache-2.0 で受け取ります。詳しくは [CONTRIBUTING.md](CONTRIBUTING.md) です。参加するときは、[行動規範](CODE_OF_CONDUCT.md)を守ってください。脆弱性は、[SECURITY.md](SECURITY.md) の非公開の報告で受けます。

## ライセンス

コードは **MIT OR Apache-2.0** です。[LICENSE-MIT](LICENSE-MIT) と [LICENSE-APACHE](LICENSE-APACHE) の、どちらか好きな方の条件で使えます。著作権は ya-hari にあります。

第三者の著作物の表示は [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) にあります。組み込みのローマ字表(`data/romaji/default.tsv`)は、Mozc の表(BSD-3-Clause)をもとにしています。

**辞書やデータのパック**(辞書パック・n-gram など)には、コードのライセンスは及びません。それぞれの元データのライセンスに従います(下の表)。

リポジトリに入れている自作のテストデータ(`data/eval/sample.tsv`、`data/testdict/` など)も、コードと同じ MIT OR Apache-2.0 です。ただし、`data/eval/sudachi-sample.tsv`(SudachiDict の語)と、その語を含む `data/eval/baseline/` の評価結果は、元データである SudachiDict(Apache-2.0)のライセンスに従います([data/eval/README.md](data/eval/README.md))。

辞書データには、それぞれの出典のライセンスが適用されます。出典とライセンスは [sources.toml](sources.toml) にまとめてあり、辞書ファイルの META にも同梱が必要な文書ごと入ります。パックごとのライセンスの一覧は、`kinamoci-dictool licenses <ファイル>` で出せます(使い方は [docs/packs.md](docs/packs.md))。

| 出典 | ライセンス | 備考 |
|---|---|---|
| Mozc の辞書(`src/data/dictionary_oss`) | BSD-3-Clause、NAIST-2003(IPAdic)、沖縄辞書(パブリックドメイン) | 配布するときは、Mozc の LICENSE と dictionary_oss/README.txt の文面を同梱する |
| SudachiDict(core の small_lex・core_lex) | Apache-2.0(UniDic の一部は BSD-3-Clause) | 配布するときは、LICENSE-2.0.txt と LEGAL の文面を同梱する。LEGAL には UniDic・NEologd とその元データ(はてなキーワード・郵便番号データなど)の表示がある |
| Wikipedia 日本語版(CirrusSearch のダンプ) | CC-BY-SA-4.0 | ここから作るデータ(n-gram など)も CC BY-SA として扱い、base とは別のパックにする。コーパスと評価セットは、リポジトリに入れない。配布するときは、執筆者の表示(sources.toml の attribution)を同梱する |

## コード署名の方針 (Code signing policy)

Windows 版の実行ファイルとインストーラーは、[SignPath Foundation](https://signpath.org) から無償で提供されるコード署名証明書で署名します(申請中)。

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org)

- 署名するのは、このリポジトリのソースから GitHub Actions でビルドしたものだけです
- 作者・レビュー・署名の承認: [Ya-hari](https://github.com/Ya-hari)
- プライバシー: KinaMoci は、入力した内容も、利用状況も、外部に送りません。変換は、すべて PC の中で動きます。新しい版の確認のときだけ、設定画面のプログラムが GitHub のリリース一覧を読みます(設定で止められます)
