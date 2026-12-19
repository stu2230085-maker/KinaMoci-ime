# 設定ファイル(settings.json)

**状態: 案(PR 2 で決める)。** 設定画面(`kinamoci-settings`)と、サーバー(`kinamoci-server`)の間の約束です。形の変更は、この文書を先に直します。
型の定義は、`kinamoci-ipc` クレート(設定画面からそのまま依存して使える)にあります(PR 2 で作る)。

## 場所と、だれが書くか

- 場所: `%APPDATA%\KinaMoci\settings.json`(Roaming。小さく、PC を移っても持ち越したい設定だけを置く)
- **書くのは、設定画面だけ。** サーバーは、読むだけで、ファイルを書き換えない(壊れていても、直さずに、既定値で動く)。書いたら、ReloadSettings で知らせる
- 学習データ(`%LOCALAPPDATA%\KinaMoci\learning\`)・ログ(`%LOCALAPPDATA%\KinaMoci\log\`)は、別の場所(Local。PC ごと)
- 文字コードは UTF-8(BOM なし)、JSON

## 書き込みと反映

**設定画面が `settings.json` を書き換えたあとは、必ず、管理用パイプ([ipc.md](ipc.md))に `ReloadSettings` を送る。** 反映の本筋は、これ。

1. 設定画面は、同じフォルダに一時ファイル(`settings.json.tmp`)を書いてから、`settings.json` に置き換える(途中の状態を、サーバーに読ませない)
2. **そのあと、`ReloadSettings` を送る。** サーバーは、ファイルを読み直して、すぐ反映する(候補ウィンドウは、次に開くときから。開いているものは、その場で)。応答の `warnings` に、捨てた項目が入る
3. サーバーが動いていなくて、パイプが開けないときは、`ReloadSettings` は送れない。ファイルだけ書いておけば、サーバーが、次に起動したときに読む
4. 保険として、サーバーは、`settings.json` の更新時刻を 1 秒ごとに調べて、変わっていたら読み直す。`ReloadSettings` を送り忘れても、手でファイルを書き換えても、最大 1 秒ほどで反映される。**ただし、これは保険。設定画面は、`ReloadSettings` に頼ること**(応答で、反映できたか・捨てた項目があるかが分かる)
5. 「変更はすぐ反映されます」(プレビューの下の文)は、1〜2 を、変更ごとに(200 ミリ秒まとめて)行うこと
## 形(version 1)

```json
{
  "format": "kinamoci-settings",
  "version": 1,
  "appearance": {
    "theme": "light",
    "accent": "#8A3B3B",
    "smooth_motion": true,
    "mode_popup": true,
    "candidate_window": {
      "corner_radius": 8,
      "font_size": 17,
      "page_size": 9,
      "frosted_glass": true,
      "show_reading": false
    }
  }
}
```

| キー | 型 | 範囲・値 | 既定値 | 設定画面の項目 |
|---|---|---|---|---|
| `appearance.theme` | 文字列 | `"light"` / `"dark"` / `"system"` | `"light"` | 見た目 > テーマ > 配色 |
| `appearance.accent` | 文字列 | `#RRGGBB`(大文字・小文字どちらも) | `"#8A3B3B"`(小豆色) | 見た目 > テーマ > アクセントの色 |
| `appearance.smooth_motion` | 真偽 | | `true` | 見た目 > 動き > なめらかな動き |
| `appearance.mode_popup` | 真偽 | | `true` | 見た目 > 入力モード > 切り替えたときに「あ」「A」を出す(設定画面の項目は、まだない) |
| `appearance.candidate_window.corner_radius` | 整数 | 0〜16(px) | `8` | 見た目 > 候補ウィンドウ > 角の丸さ |
| `appearance.candidate_window.font_size` | 整数 | 12〜22(px) | `17` | 見た目 > 候補ウィンドウ > 文字の大きさ |
| `appearance.candidate_window.page_size` | 整数 | `5` か `9` | `9` | 見た目 > 候補ウィンドウ > 一度に出す候補の数 |
| `appearance.candidate_window.frosted_glass` | 真偽 | | `true` | 見た目 > 候補ウィンドウ > すりガラス |
| `appearance.candidate_window.show_reading` | 真偽 | | `false` | 見た目 > 候補ウィンドウ > 候補の横に読みを出す(漢字などを含む候補にだけ出す。ひらがな・カタカナだけの候補と、英字の候補には出さない) |

- `frosted_glass` は、ぼかしの PR(最後)まで、効かない(値は、いまから読み書きできる)
- アクセントの色の選択肢(赤茶 `#8A3B3B`・緑 `#5E7A3E`・茶 `#8C5A33`・青 `#2F4F7A`・灰 `#4A4440`)は、設定画面の見た目の話で、ファイルには、色の値だけを入れる(ほかの色も、手で書ける)

### 学習

```json
{ "learning": { "enabled": true } }
```

| キー | 型・値 | 既定値 |
|---|---|---|
| `learning.enabled` | 真偽。選んだ候補を覚えて、次から上に出す(書かなければオン、`false` でオフ) | `true` |

- オフの間は、覚えず、覚えたものも使わない(消さない)。次のキーから効く
- 保存先は `%LOCALAPPDATA%\KinaMoci\learning\learning.tsv`(中身と考え方は [learning.md](learning.md))
- 設定画面に編集の項目ができるまで、**保存の処理(`apply_to`)は、`learning` を書き換えない**(手で書いた内容を消さないため)

### 打ち間違いの記録

```json
{ "typo_record": { "enabled": false } }
```

| キー | 型・値 | 既定値 |
|---|---|---|
| `typo_record.enabled` | 真偽。打ち間違いを直したときの出来事を、この PC の中に記録する(テストセットを作る材料。[typo-record.md](typo-record.md)) | `false` |

- 既定はオフ。オンにしたときだけ記録する。パスワードなど、学習しない欄では、オンでも記録しない
- 保存先は `%LOCALAPPDATA%\KinaMoci\typo-log\typo-log.tsv`。外には送らない
- 設定画面から、全部消せる(サーバーの `ClearTypoLog`)

### 変換

```json
{
  "conversion": { "live": true, "live_space": "last", "space_width": "follow", "prediction": true, "typo_absorption": true, "english_detect": true, "review_notice": true, "review_delay_ms": 800 }
}
```

| キー | 型・値 | 既定値 |
|---|---|---|
| `conversion.live` | 真偽。ライブ変換(打っている途中の読みを、変換して見せる) | `true` |
| `conversion.live_space` | `"last"` / `"first"`。ライブ変換中の Space で、最初に選ぶ文節 | `"last"` |
| `conversion.space_width` | `"follow"` / `"half"`。入力していないときの Space の幅。`"follow"` は入力モードに従う(ひらがなは全角、直接入力は半角。Shift+Space で逆)。`"half"` はいつも半角 | `"follow"` |
| `conversion.prediction` | 真偽。予測変換(入力中に、変換候補と予測を出し、Tab で選ぶ) | `true` |
| `conversion.typo_absorption` | 真偽。打ち間違いを直して変換する(隣のキー・抜け・余計な 1 文字・入れ替えを直した読みも試す。[ime.md](ime.md)) | `true` |
| `conversion.english_detect` | 真偽。日本語と英語の自動の見分け(ローマ字のまま打った英単語を、英語のまま残す。英単語の辞書 `english.kmdic` を使う。[ime.md](ime.md)) | `true` |
| `conversion.review_notice` | 真偽。送る前の誤変換の知らせ(手が止まったら、間違っていそうな文節の下線を変える。[misconversion-notice-plan.md](misconversion-notice-plan.md)) | `true` |
| `conversion.review_delay_ms` | 整数 200〜5000。手が止まってから、知らせるまでの時間(ミリ秒) | `800` |
| `conversion.review_margin` | 整数 0〜5000。知らせる境目(1 位と、近い候補の点の差がこれより小さい文節に印を付ける。小さいほど、印が少ない)。**設定画面には出さない裏の値**で、保存しても書き換えない | `800` |

- 次のキーから効く
- 設定画面の「変換」のページで変えられる。保存の処理(`apply_to`)は、ここに書いたキーだけを書き換える

### 更新

```json
{ "update": { "channel": "stable" } }
```

| キー | 型・値 | 既定値 |
|---|---|---|
| `update.channel` | `"stable"` / `"beta"` / `"alpha"`。どの版まで、更新を知らせるか([update.md](update.md)) | `"stable"` |

- 設定画面の「更新」のページで変えられる。使うのは設定画面だけで、サーバーは読まない。知らない値は `"stable"` とみなす
- ほかの設定の保存(`apply_to`)は、`update` を書き換えない
- 確かめるかどうかは、ここではなく、レジストリの `HKCU\Software\KinaMoci` の `UpdateCheck`(インストーラーと同じ値を使うため)

### キー

```json
{
  "keys": { "henkan": "ime_on", "muhenkan": "ime_off", "ctrl_space": "none" }
}
```

| キー | どのキーか | 既定値 |
|---|---|---|
| `keys.henkan` | 変換キー(入力中でないとき) | `"ime_on"` |
| `keys.muhenkan` | 無変換キー(入力中でないとき) | `"ime_off"` |
| `keys.ctrl_space` | Ctrl+Space | `"none"` |

値は、次の 4 つのどれか。

| 値 | 動き |
|---|---|
| `"ime_on"` | 日本語にする |
| `"ime_off"` | 英語にする |
| `"toggle"` | 日本語と英語を切り替える |
| `"none"` | アプリに渡す |

- 次のキーから効く。知らない値は、その項目だけ既定値にして、`warnings` に出す
- 入力中の変換(Space と同じ)と無変換(カタカナとひらがなの行き来)は決まっていて、この設定では変わらない([ime.md](ime.md))
- 半角/全角・ひらがな・英数キーは、いつも同じ動きで、設定にはない
- 設定画面に項目ができるまで、**保存の処理(`apply_to`)は、`keys` を書き換えない**(手で書いた内容を消さないため)。それまでは、ファイルを手で書き換える

### アプリごとの最初の入力モード

```json
{
  "app_modes": [
    { "match": ["exe:code"], "initial": "hiragana" },
    { "match": ["exe:notepad"], "initial": "direct" }
  ],
  "default_initial_mode": "hiragana"
}
```

| キー | 型・値 | 既定値 |
|---|---|---|
| `app_modes` | 配列。`match` はアプリの名前(「種類:値」。[ime.md](ime.md))の配列、`initial` は `"direct"` か `"hiragana"` | 空 |
| `default_initial_mode` | `"direct"` / `"hiragana"` | `"hiragana"` |

- 上から見て、最初に合った行を使う。利用者の行は、組み込みの一覧より先。大文字・小文字は区別しない
- 読めない行は、その行だけを捨てて、`warnings` に出す
- 新しく開いたアプリ(と、入力メソッドを選び直したアプリ)から効く
- 設定画面に編集の項目ができるまで、**保存の処理(`apply_to`)は、この 2 つのキーを書き換えない**(手で書いた内容を消さないため)

### これから足す項目(予約)

設定画面の「入力」「変換」「辞書パック」「学習」「ショートカット」は、対応する機能ができたときに、トップのキーとして足す
(`input`・`dictionaries`・`learning`・`shortcuts`)。**キーを足すだけなら、`version` は上げない。**
入力モードを変えるキーは、上の `keys` にある。ほかの操作のショートカットは、`"shortcuts": { "<操作の名前>": ["Ctrl+F7", ...] }` の形を考えているが、作るときに決める。

## 読み込みの決まり(サーバー側)

- **ないキーは、既定値。** 空の `{}` でも、ファイルがなくても、既定値で動く
- **知らないキーは、無視する**(読み飛ばすだけで、エラーにしない)
- **範囲外・型違いの値は、その項目だけ既定値にして、ほかの項目は使う。** どの項目を捨てたかは、`GetStatus` の `settings.warnings` で返す(設定画面の下のステータスバーに出せる)
- **JSON として読めないファイルは、全部を既定値にする。** これも、`warnings` で返す
- **`version` が、サーバーの知っているより大きいときは、既定値で動く**(新しい設定画面が書いたファイルを、古いサーバーが、中途半端に読まない)。`warnings` で返す
- **`format` が違う、または、ないときは、読み込まない**(別のファイルを、間違えて読まない)

## 設定画面側の決まり

- **知らないキーを、消さない。** 読んだ JSON を値のまま(`serde_json::Value`)覚えておいて、自分の知っているキーだけを書き換えて、書き戻す(新しいサーバーが足したキーを、古い設定画面が消さないため)
- 書き込む前に、範囲を直す(スライダーなどで、範囲外にならないようにする)
- 「初期値に戻す」は、そのページのキーを消す(既定値になる)か、既定値を書く。どちらでもよい
- ファイルが壊れていたら、上書きする前に、`settings.json.bak` に退避する

## バージョンの上げ方

- キーの追加(既定値つき)・範囲を広げる: `version` は同じ
- キーの名前・意味・型の変更、範囲を狭める: `version` を上げる。サーバーは、古い version のファイルを読んで、新しい形に直す(書き戻さない)。設定画面が、次に保存するときに、新しい形になる