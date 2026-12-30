<p align="center">
  <img src="../logo.svg" width="140" alt="Chat Rule Checker">
</p>

<h1 align="center">Chat Rule Checker</h1>

<p align="center">
  Roblox ゲームのバグ、壊れたスクリプト、ハックされやすいコード、隠されたコード、チャットルールの問題を見つけて、<br>
  やさしい英語で説明します。Roblox Studio の中で使えて、無料です。
</p>

<p align="center">
  <img src="https://img.shields.io/badge/checks-57-e2441b?style=for-the-badge" alt="57 checks">
  <img src="https://img.shields.io/badge/made%20with-Rust-b7410e?style=for-the-badge&amp;logo=rust" alt="Made with Rust">
  <img src="https://img.shields.io/badge/plugin-Luau-2563eb?style=for-the-badge&amp;logo=lua" alt="Plugin in Luau">
  <img src="https://img.shields.io/badge/license-MIT%20or%20Apache%202.0-16a34a?style=for-the-badge" alt="License: MIT or Apache 2.0">
</p>

<p align="center">
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest"><img src="https://img.shields.io/github/v/release/Berserker181/chat-rule-checker?style=flat&amp;label=version" alt="Newest version"></a>
  <a href="https://github.com/Berserker181/chat-rule-checker/actions/workflows/test.yml"><img src="https://github.com/Berserker181/chat-rule-checker/actions/workflows/test.yml/badge.svg?branch=main" alt="Automatic tests"></a>
  <img src="https://img.shields.io/badge/for-Windows%20%7C%20Mac%20%7C%20Linux-0078d4?style=flat" alt="For Windows, Mac and Linux">
  <img src="https://img.shields.io/badge/price-free-16a34a?style=flat" alt="Free">
  <a href="https://github.com/Berserker181/chat-rule-checker/stargazers"><img src="https://img.shields.io/github/stars/Berserker181/chat-rule-checker?style=flat&amp;logo=github" alt="Stars on GitHub"></a>
  <a href="https://github.com/Berserker181/chat-rule-checker/commits/main"><img src="https://img.shields.io/github/last-commit/Berserker181/chat-rule-checker?style=flat" alt="Last update"></a>
</p>

<p align="center">
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe"><b>⬇ Windows 版をダウンロード</b></a> · <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-mac.zip"><b>Mac</b></a> · <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-linux.tar.gz"><b>Linux</b></a><br>
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest">新着情報とすべてのファイル</a>
</p>

<p align="center"><!-- languages -->
  <a href="../../README.md">English</a> · <a href="README.zh.md">中文</a> · <a href="README.ko.md">한국어</a> · <a href="README.es.md">Español</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a> · <a href="README.de.md">Deutsch</a> · <a href="README.id.md">Bahasa Indonesia</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center"><img src="../pictures/hero.webp" width="100%" alt="Chat Rule Checker"></p>

<p align="center">
  <a href="#does">できること</a> · <a href="#new">新機能</a> · <a href="#install">インストール</a> · <a href="../guide.md">ガイド(英語)</a> · <a href="#how">仕組み</a> · <a href="#mac">Mac と Linux</a> · <a href="#help">ヘルプ</a>
</p>

> プラグインとガイドは英語です。このページは[英語版](../../README.md)の翻訳です。

それぞれの問題について、場所、理由、対処方法がわかります。

- **ゲーム全体をチェックします。** 値の流れをスクリプトからスクリプトへと追います。
- **確認なしに何かを変えることはありません。** 修正内容を先に確認でき、元に戻すこともできます。
- **コードはあなたのパソコンの中だけにあります。** このプログラムは AI を使いません。

<a id="does"></a>

## できること

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/route-dark.webp"><img src="../pictures/route-light.webp" width="100%" alt="ハッカーに悪用される箇所を見つける"></picture>
<h3>ハッカーに悪用される箇所を見つける</h3>
プレイヤーが決められるコイン、ダメージ、価格、無料で手に入るアイテム、誰でも物を削除できるリモートなどです。プレイヤーから被害が出る場所までの道筋を、途中のスクリプトもすべて含めて表示します。</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/warning-dark.webp"><img src="../pictures/warning-light.webp" width="100%" alt="無料モデルについて警告する"></picture>
<h3>無料モデルについて警告する</h3>
隠されたコードを含むモデルを追加すると、すぐに警告が出ます。コードを見る、モデルを削除する、そのまま残す、のどれかを選べます。</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/fix-dark.webp"><img src="../pictures/fix-light.webp" width="100%" alt="変更する前に修正内容を見せる"></picture>
<h3>変更する前に修正内容を見せる</h3>
簡単な問題には <b>Fix it</b> ボタンがあります。それ以外の問題では、<b>Ask your AI</b> がどの AI にも貼り付けられる質問文を作ります。</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/filters-dark.webp"><img src="../pictures/filters-light.webp" width="100%" alt="長い一覧も使いやすい"></picture>
<h3>長い一覧も使いやすい</h3>
検索、絞り込み、検索の保存ができます。一覧は作業中に自動で更新され、プレイテストで出たエラーも追加されます。</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/causes-dark.webp"><img src="../pictures/causes-light.webp" width="100%" alt="1 つの原因は 1 つの項目に"></picture>
<h3>1 つの原因は 1 つの項目に</h3>
20 個のスクリプトが同じ間違った関数を呼んでいても、一覧には 1 回だけ表示され、それぞれの場所へのリンクが付きます。</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/gaps-dark.webp"><img src="../pictures/gaps-light.webp" width="100%" alt="チェックできなかった箇所"></picture>
<h3>チェックできなかった箇所</h3>
調べられなかった場所も表示します。一覧が空でも、完全に安全だと誤解しないためです。</td>
</tr>
</table>

<sub>画像は、小さなテスト用ゲームを開いたプラグインの実際のパネルです。Studio の外で、プラグインのコードから描画しています。</sub>

### 見つけられるもの

| 種類 | 例 |
|---|---|
| **チャットルール** | フィルターなしで表示されるプレイヤーの文章、1 分間の制限がない、または短すぎる箇所、古いチャットシステム、メッセージを送れる管理ツール、プレイヤーが入力できるすべての欄 |
| **ハックされやすいコード** | プレイヤーが決められるコイン、ダメージ、価格、偽のアイテム、無料で手に入るアイテム、誰でも攻撃またはキックできる処理、何でも削除できる処理、間違った場所で渡される有料アイテム |
| **隠されたコード** | 別のコードを読み込むスクリプト(偽装されたものも含む)、自分自身をコピーするスクリプト、見えない位置に追いやられたコード、難読化されたコード、名前が空白または既知のウイルス名のスクリプト |
| **壊れたスクリプト** | Roblox が読み取れず、まったく動かないコードや、名前の打ち間違いなどで必ずエラーになる行 |
| **バグ** | 保存や読み込みの失敗やサーバーの終了で失われる進行状況、ゲームを固まらせたり増え続けたりするループ、間違った側で変更されるステータス、今は何も返さない古いテキストフィルター |
| **壊れたつながり** | 呼び出し先のモジュールにない関数、`.` と `:` の取り違え、互いを永久に待ち続けるモジュール、誰も受け取らないリモート、二重に送られるプレイヤー |
| **スポーンとツール** | ふさがれている、固定されていない、ワールドの外にある、または誰も使えないスポーン、手に持てないツール、決して実行されない場所にあるスクリプト |
| **プレイテスト** | テスト中にスクリプトを止めるエラー、間違った場所に現れる、落下する、すぐに倒れるプレイヤー。設定をオンにすると、増え続けるものや、ゲームが重くなった時間も |
| **2027 年の変更** | Roblox が動かなくなると発表しているチャットとアバターのコード |

<details>
<summary><b>ラベルの意味</b></summary>

| ラベル | 意味 |
|---|---|
| **Fix this** | Roblox のチャットルールに書かれている禁止事項に当たる可能性がある |
| **Hackable** | チーターに悪用される可能性が高い |
| **Hidden code** | 見えにくいコードや別の場所から読み込まれるコード。バックドアによくある手口 |
| **Bug** | ゲームを壊したり、プレイヤーの進行状況を失わせたりする可能性が高い |
| **Check this** | 問題かもしれないので、自分で確認が必要 |
| **February 2027** | 2027 年 2 月 18 日に Roblox が R15 アバターを変更すると、動かなくなる可能性がある |
| **May 2027** | 新しいチャットシステムでは非対応と Roblox が示している |
| **Maybe** | ヒントにすぎません。公開プロジェクトでは、これらのチェックは間違うことが多すぎました |

</details>

<a id="new"></a>

## 2.3.0 の新機能

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/breaks-dark.webp"><img src="../pictures/breaks-light.webp" width="100%" alt="変更で何が壊れるかを確認"></picture>
<h3>変更で何が壊れるかを確認</h3>
新しい <b>Project</b> ページは、何がどこで使われているかを表示します。まずコピーの上で変更を試し、どこが動かなくなるかを確認できます。ゲームは何も変わりません。</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/hide-dark.webp"><img src="../pictures/hide-light.webp" width="100%" alt="ここだけ非表示"></picture>
<h3>ここだけ非表示</h3>
ある種類の問題を、1 つのフォルダーまたはゲーム全体で非表示にできます。ハッキングや隠しコードに関するものを非表示にしているときは、一覧がそのことを知らせます。</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/measured-dark.webp"><img src="../pictures/measured-light.webp" width="100%" alt="プレイテストを測定"></picture>
<h3>プレイテストを測定</h3>
オンにすると、プレイテストの後に、増え続けているもの、残ったままのもの、ゲームが重かった時間をパネルが知らせます。</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/tidy-dark.webp"><img src="../pictures/tidy-light.webp" width="100%" alt="整理できるところを表示"></picture>
<h3>整理できるところを表示</h3>
オンにすると、誰も使っていないコードや、もっと簡単に書けるコードも表示します。問題のほうが先に表示されます。</td>
</tr>
</table>

- **Mac と Linux にも対応:** それぞれのダウンロードがあります。
- **すべてのスクリプトの名前を一度に変更**できます(オンにした場合)。先にすべての場所を確認でき、1 回の操作で元に戻せます。
- **ゲームごとの自分のルール**を作れます。例:「このフォルダーのすべてのモジュールに Start 関数がある」。[このページ(英語)](../rules.md)に 8 つの例があります。
- **誤検出が減りました。** 数百の公開プロジェクトを調べた結果です。チェックも速くなりました。

すべての変更は[新着情報(英語)](https://github.com/Berserker181/chat-rule-checker/blob/main/CHANGELOG.md)にあります。

<a id="install"></a>

## インストール

1. [Windows](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe)、[Mac](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-mac.zip)、[Linux](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-linux.tar.gz) 用のいずれかを**ダウンロード**して開きます。プラグインが自動で Roblox Studio に入ります。[Mac](#mac) と [Linux](#linux) では、もう少し手順があります。
2. メッセージで **OK をクリック**します。Mac では **Keep running** です。プログラムはウィンドウなしで、バックグラウンドで動き続けます。
3. Studio で**自分のゲームを開きます**。すでに Studio を開いていた場合は、先に再起動してください。
4. **Plugins** タブの **Check game** をクリックし、次に **Check my game** をクリックします。プラグインが `localhost` に接続してよいか Studio に聞かれたら、許可してください。これはあなた自身のパソコンのことです。

プログラムに署名がないため、Windows が「作成者がわからない」と警告することがあります。ファイルが本物かどうかを確かめる方法は、[リリースページ](https://github.com/Berserker181/chat-rule-checker/releases/latest)にあります。警告にウイルスや脅威の名前が出た場合は、ファイルを開かずに[知らせてください](https://github.com/Berserker181/chat-rule-checker/issues)。

**初めての方へ:** [ガイド(英語)](../guide.md)で、最初のチェックを順を追って説明しています。大きなゲーム向けのヒントや、コードの例もあります。

<a id="mac"></a>

### Mac の場合

1. ChatRuleChecker-mac.zip を**展開**し、中のアプリを開きます。初回は、このアプリを確認できないと Mac が表示します。Apple の署名にお金を払っていないためです。**完了**(Done)をクリックします。
2. **システム設定 > プライバシーとセキュリティ**(System Settings > Privacy & Security)を開き、下にスクロールして**このまま開く**(Open Anyway)をクリックします。
3. **「書類」フォルダー(Documents)の使用を許可**します。Studio のプラグインはそこにあるためです。次に **Keep running** をクリックします。

アプリは両方の種類の Mac 向けに作られていますが、これまでに試したのは Intel チップの Mac だけです。Apple チップの Mac でも、本物の Studio と一緒でも、まだ試していません。動かない場合は[お知らせください](https://github.com/Berserker181/chat-rule-checker/issues)。

<a id="linux"></a>

### Linux の場合

[Vinegar](https://vinegarhq.org) で動く Roblox Studio が必要です。ChatRuleChecker-linux.tar.gz を展開し、ターミナルで `./ChatRuleChecker` を起動します。プラグインを使う間はターミナルを開いたままにし、止めるときは Ctrl+C を押します。このダウンロードも、本物の Studio ではまだ試していません。

<a id="how"></a>

## 仕組み

大きなゲームでは、被害が出るスクリプトと、間違いがあるスクリプトが別々なことがよくあります。1 つずつ読むと、どのスクリプトも正しく見えます。そこでこのプログラムは、まずすべてのスクリプトのつながりを調べ、次にプレイヤーが送る値を、問題が起きる場所まで追いかけます。

<p align="center"><img src="../checker-trace.svg" alt="ShopRemote, ShopService, Wallet"></p>

いろいろなゲームの作り方を理解します。モジュールとクラス、クラスの継承、シグナル、アクションテーブル、Knit、コマンド、reducer と middleware を使うストア、タグ、コンポーネント、属性、値オブジェクト、キュー、共有テーブルなどです。複数の問題が同じ関数から来ているときは、合流する場所を教えるので、1 つの修正でまとめて解決できることがあります。

### 私たちが作ったもの

目に見える部分がプラグインです。チェックは、Rust で書いた私たち自身のプログラムが行います。

<p align="center"><img src="../checker-map.svg" alt="Roblox Studio, Rust"></p>

| 項目 | 数字と事実 |
|---|---|
| **速さ** | 1,833 個のスクリプト、285,000 行を 1.2 秒でチェック。編集後の再チェックは 0.04 秒。[測定方法と他のツールとの比較（英語）](../benchmarks.md) |
| **自作の Luau エンジン** | Roblox のスクリプト言語 Luau を読み取って実行します。並べ替えやパターン検索など一部は、[Luau のオープンソースに沿っています](../../sharp-luau/NOTICE) |
| **安全な Rust** | `unsafe` コードはゼロ。コンパイラが拒否します |
| **テスト** | 模擬 Studio でのプラグインのテストが 346 件。さらに、壊れたスクリプト 18,900 個でもプログラムが落ちないことを確認します。テストは Windows、Linux、Mac で実行されます |

エンジンは Studio なしでも使えます。[`sharp-luau`](../../sharp-luau) は、コマンドラインから Luau ファイルの間違いを見つけたり、ファイルを実行したりできます。

<p align="center"><img src="../pictures/terminal.webp" width="760" alt="sharp-luau check, sharp-luau run"></p>

<a id="cant"></a>

## できないこと

- **ゲームが削除されない、ハックされないという保証はできません。** Roblox は検出の仕組みを公開していません。
- 見落とすことがあります。大きなゲームは作り方がそれぞれ違い、データの流れを追えないこともあります。テスト用に封印してある 14 個の自作ゲームでは、わざと入れた 48 個の問題のうち 39 個を見つけ、42 件の報告のうち 3 件が誤検出でした。実際のゲームはもっと複雑です。それまで一度も見たことのない公開プロジェクトでは、警告の 10 件中およそ 7 件が正しいものでした。
- ウイルス対策ソフトではありません。うまく隠されたバックドアは見逃すことがあります。
- ゲームの実行中に読み込まれるコードや、同じゲームの別のプレイスは見られません。
- 間違えることがあります。変更する前にコードを読んでください。
- 変更するのはスクリプトの文章と、あなたが新しい名前を頼んだときの名前だけです。ゲーム内の物を動かしたり、作ったりはしません。
- Studio を閉じると、それより前の修正は元に戻せなくなります。

Roblox の公式資料に基づいています: [チャットのガイドライン](https://create.roblox.com/docs/chat/guidelines)、[テキストのフィルター](https://create.roblox.com/docs/ui/text-filtering)、[セキュリティ](https://create.roblox.com/docs/scripting/security/security-tactics)、[2027 年 5 月の変更](https://devforum.roblox.com/t/4948433)。

これはコミュニティのプロジェクトです。Roblox が作成または承認したものではありません。

<a id="help"></a>

## ヘルプ

### ボタンが表示されないとき

- Studio のスタートページだけでなく、ゲームが開いていることを確認してください。
- **Manage Plugins** ではなく、**Plugins** タブを見てください。Manage Plugins には Roblox のストアのプラグインしか表示されません。
- Chat Rule Checker を開いた後に、Studio を再起動してください。
- それでも出ないときは、[`ChatRuleChecker.rbxmx`](../../dist/ChatRuleChecker.rbxmx) をダウンロードし、Studio の Plugins タブで **Plugins Folder** をクリックして、そのフォルダーにファイルを入れ、Studio を再起動してください。

### プログラムが動いていないと表示されるとき

Chat Rule Checker をもう一度開いてください。一覧は自動で更新されます。起動できない場合は、古い `sharp-luau` のウィンドウが開いたままかもしれません。先にそれを閉じてください。

### ほかの問題が起きたとき

パネルの **Help** を開き、**Copy details for help** をクリックして、その文章を[新しい報告](https://github.com/Berserker181/chat-rule-checker/issues)に貼り付けてください。ゲームのコードや名前は含まれません。

### 更新、停止、削除

- **更新:** 新しいバージョンをダウンロードして開きます。古いものと入れ替わり、プラグインも更新されます。
- **停止:** プログラムをもう一度開き、**Cancel** をクリックします。Mac では **Stop** です。
- **削除:** 停止してからプログラムを削除し、Studio のプラグインフォルダーから `ChatRuleChecker.rbxmx` を削除します。

## 開発者向け

ビルド、テスト、参加の方法は、[英語版のページ](../../README.md#for-developers)と [CONTRIBUTING.md](../../CONTRIBUTING.md) にあります。

## ライセンス

[MIT ライセンス](../../LICENSE-MIT)または [Apache ライセンス 2.0](../../LICENSE-APACHE) の、好きなほうを選べます (`MIT OR Apache-2.0`)。
