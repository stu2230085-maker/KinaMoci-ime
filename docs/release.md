# リリースの作り方

## 流れ

1. `main` にマージすると、[release-please](https://github.com/googleapis/release-please) がリリースの PR を作る(または更新する)。版と `CHANGELOG.md` は、Conventional Commits の題から決まる
2. その PR をマージすると、タグとリリースができる(0.x でも、Pre-release にしない正式なリリース。`release-please-config.json` の `prerelease`)
3. 同じワークフロー([release.yml](../.github/workflows/release.yml))が、Windows でビルドして、zip・`setup.exe`・`SHA256SUMS.txt`・ビルドの証明を付ける。証明の束(sigstore の bundle)も `KinaMoci-<版>.sigstore.json` として添付する(1 つの束が zip と setup.exe の両方を含む)。設定画面の更新の確かめ(0.6.0 から)は、GitHub に聞かずに、この束で本物かを確かめる

ワークフローは、リリースのページの本文の末尾に、[コード署名の方針](../README.md#コード署名の方針-code-signing-policy)へのリンクも足す。

3 が失敗したら、GitHub の画面で「Re-run failed jobs」を押す。

## 説明文の下書き(リリース PR の本文)

リリースの説明文は、リリース PR の本文に、下書きとして書き込まれる。マージすると、その下書きが、リリースの説明文になる。元になるものと書き方は、[release-notes/README.md](release-notes/README.md)。

流れ:

1. `main` に push があるたびに、release-please のあとで、`release.yml` の `notes` ジョブ(`release-notes.yml`)が、リリース PR の本文の末尾の、印(`kinamoci-notes:begin` と `end`)の間に、下書きを書く。release-please が本文を作り直しても、すぐ書き直す。何度回しても、印は 1 組
2. **持ち主が、リリース PR の本文(特に下書き)を読む。** それが、リリースの説明文の確認になる(CLAUDE.md)。直したいときは、本文の印の間を直すか、元(PR の欄、`docs/release-notes/`)を直す。印の間を直しても、次の `main` への push で、書き直される。最後に直すのは、マージの直前にする
3. マージすると、リリースができる。`package` ジョブが、リリース PR の下書きを取り出して、リリースの説明文にする。下書きがなければ、警告を出して、release-please の説明文のまま、関わった人を足す
4. 最後に、公開したファイルを取り直して、ハッシュ(`SHA256SUMS.txt`)と来歴(`gh attestation verify`。添付した束だけでも、このワークフローと `main` からの証明として通ること)、説明文の節(「入れ方」、署名の方針)を確かめる。合わなければ、ワークフローが赤になる

- 手で動かすとき: Actions の「Release notes draft」を実行する(リリース PR の番号は、省いてよい)
- 作るのは `scripts/release/build-notes.sh <版>`、PR の欄を読むのは `pr-section.sh`、本文に入れるのは `put-notes.sh`、取り出すのは `take-notes.sh`。どれも、GitHub には何も書き込まない(書き込むのはワークフローだけ。書き込み先は、リリース PR の本文と、リリースの説明文だけ)
- 「新しいもの」「直したもの」は、前のタグからマージされた PR の、「リリースに載せる一文」の欄から集める。`feat:`・`fix:` で欄が空だと、警告が出る
- 説明の最初の 1〜2 文(「0.5 では…」のような紹介)は、自動では作らない。マージの直前に、リリース PR の本文の下書きへ手で足す(そのあとに `main` への push があると、書き直されて消える)

## 説明文の「この版に関わった人」

リリースができると、Release ワークフローの「この版に関わった人を足す」の手順が、説明文に「この版に関わった人」の節を足す。前のタグからその版までにマージされた PR の作者を並べる(ボットは外し、初めての人は「はじめての方」に分ける)。節は、コード署名の方針のリンク(区切り線)の前に入る。

- 作るのは `scripts/release/contributors.sh <タグ>`、説明文に差し込むのは `scripts/release/insert-contributors.sh`。どちらも、GitHub には何も書き込まない(書き込むのはワークフローの手順だけ)
- 節がすでにあれば、何もしない。何度回しても同じ
- 調べられなくても、リリースは止まらない(警告が出る)。そのときは、手で足す
- **説明文を書き直して差し替えるときも、この節は消さない。** 今の説明文を読み込んで、必要なところだけ直す。書き直した文に節がなくなったときは、次で足し直す

```bash
scripts/release/contributors.sh v0.3.1 > contributors.md
gh release view v0.3.1 --json body --jq .body > notes.md     # 書き直した文でもよい
scripts/release/insert-contributors.sh notes.md contributors.md > notes-new.md
```

地名パック(`zipcode.kmdic`)は、リリースのビルドで、リポジトリの `data/packs/zipcode.tsv` から作る(`kinamoci-dictool build-pack`。ネットワークは使わない。郵便番号データは毎月更新され、古い版は配られないので、リリースのたびには取り直さない)。TSV を作り直すのは、`scripts/fetch/zipcode.sh` と `import-zipcode` で、[packs.md](packs.md) を見る。基本の辞書にある語を除くので、`--base` には、`base-mozc.kmdic` と `sudachi.kmdic` の両方を渡す。

英単語の辞書パック(`english.kmdic`)は、リリースのビルドで、EJDict-hand を取得して作る(`scripts/fetch/ejdict.sh` → `kinamoci-dictool import-ejdict` → `build-pack`)。活用形と、自作の技術用語(`data/english/terms.txt`)も入るので、`build-pack` には `--source ejdict --source kinamoci-terms` の 2 つを渡す。版は `sources.toml` のコミットの SHA で固定し、sha256 を確かめるので、毎回同じものになる。作り方は [english-pack.md](english-pack.md)。

言語モデル(`lm.kmlm`)は、ここでは作らない。モデル専用のリリース `lm-v1` から取得して、SHA-256 を照合してから入れる([corpus.md](corpus.md) の「配るモデル」。値は `release.yml` にもある)。

版は、`Cargo.toml` の `workspace.package.version` と、`Cargo.lock` の KinaMoci の crate を、release-please が書き換える。

実行ファイル・DLL・`setup.exe` のプロパティ(製品名・版・説明・著作権)も、この版から自動で入る([version_info.rs](../build-support/version_info.rs) と `kinamoci.iss`)。そろっていないと、[check-version-info.ps1](../packaging/check-version-info.ps1) が CI とパッケージの作成を止める。コード署名の条件なので、実行ファイルを足すときは、ここにも足す。

## 最初に必要な、リポジトリの設定

- 「Settings > Actions > General」の「Allow GitHub Actions to create and approve pull requests」を有効にする

## リリースの PR の CI

既定のトークン(`GITHUB_TOKEN`)で作った PR の CI は、承認待ちになる。PR の画面の「Approve workflows to run」を押すと動く(release-please が PR を更新するたび)。マージには `ci-ok` と `attribution` の成功が要るので、押さないとマージできない。

押さずに済むように、**GitHub App「KinaMoci」の鍵**で、トークンを作る(`actions/create-github-app-token`)。ワークフローは、次の順に使う。

1. GitHub App のトークン(シークレット `KINAMOCI_APP_ID` と `KINAMOCI_APP_PRIVATE_KEY`)
2. 個人アクセストークン(シークレット `RELEASE_PLEASE_TOKEN`。あれば)
3. `GITHUB_TOKEN`(上の 2 つがないとき。CI は承認待ちになる)

- App の権限: Contents・Pull requests・Issues を Read and write。入れる先は、このリポジトリだけ
- 鍵を作れなかったときは、ワークフローが警告を出して、次のトークンに戻る(リリースは止まらない)
- 鍵を作り直したときは、`KINAMOCI_APP_PRIVATE_KEY` を入れ直す
- `RELEASE_PLEASE_TOKEN`(fine-grained の個人アクセストークン)は、App が使えないときの予備。有効期限が切れると使えない

## 試す

「Actions > Release > Run workflow」で実行すると、zip と `setup.exe` を作って、実行の画面に残すだけ(リリースには何もしない)。

手元では、次のとおり(何も登録しない)。手元で作った実行ファイルには、手元のフォルダの名前が入るので、配らない。

```powershell
cargo build --release -p kinamoci-tsf -p kinamoci-server -p kinamoci-settings -p kinamoci-dictool
# 辞書を build\ に作る(README の「辞書を作る」)
gh release download lm-v1 --repo Ya-hari/KinaMoci-ime --pattern lm.kmlm --dir build   # 言語モデル
cargo about generate --workspace --locked --fail -o THIRD-PARTY-LICENSES.html packaging/about.hbs   # cargo install cargo-about --version 0.9.3 --locked --features cli
packaging\package.ps1 -Version 0.1.0 -ThirdPartyLicenses THIRD-PARTY-LICENSES.html          # dist\ にできる
```

## ウィザード(Inno Setup 6.7.4)

[packaging/kinamoci.iss](../packaging/kinamoci.iss) は、zip と同じ中身を一時フォルダに展開して `install.ps1` を呼ぶだけの殻。ライセンスの同意の画面の文は [packaging/wizard-license.txt](../packaging/wizard-license.txt)(`LICENSE-MIT`・`LICENSE-APACHE` を変えたら、ここも直す)。同意と「情報」の画面の文は、日本語と英語の 2 つがある。ウィザードは `install.ps1 -Report` を窓を出さずに動かし、出力の `##STEP`・`##WARN`・`##ERROR` の行を画面の文にする(行を足すときは、`kinamoci.iss` の両方の言語にも足す)。`install.ps1` の呼び方と終了コードの扱いは、[packaging/test-wizard.ps1](../packaging/test-wizard.ps1) が、偽の中身で確かめる(CI でも動く)。

「アプリと機能」の項目は、ウィザードではなく `install.ps1` が作る。登録から解除までの流れは、[scripts/windows/test-install.ps1](../scripts/windows/test-install.ps1) が、偽の登録で確かめる(CI でも動く)。
