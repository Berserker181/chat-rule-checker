<p align="center">
  <img src="../logo.svg" width="140" alt="Chat Rule Checker">
</p>

<h1 align="center">Chat Rule Checker</h1>

<p align="center">
  找出你的 Roblox 游戏里的 bug、损坏的脚本、容易被黑的代码、隐藏代码和聊天规则问题，<br>
  并用简单的英语说明。直接在 Roblox Studio 里使用，免费。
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
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe"><b>⬇ 下载 Windows 版</b></a> · <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-mac.zip"><b>Mac</b></a> · <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-linux.tar.gz"><b>Linux</b></a><br>
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest">更新内容和所有文件</a>
</p>

<p align="center"><!-- languages -->
  <a href="../../README.md">English</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.es.md">Español</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a> · <a href="README.de.md">Deutsch</a> · <a href="README.id.md">Bahasa Indonesia</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center"><img src="../pictures/hero.webp" width="100%" alt="Chat Rule Checker"></p>

<p align="center">
  <a href="#does">功能</a> · <a href="#new">新功能</a> · <a href="#install">安装</a> · <a href="../guide.md">指南（英文）</a> · <a href="#how">工作原理</a> · <a href="#mac">Mac 和 Linux</a> · <a href="#help">帮助</a>
</p>

> 插件和指南是英文的。本页是[英文页面](../../README.md)的翻译。

每个问题都会告诉你它在哪里、为什么重要、该怎么做。

- **检查整个游戏，** 从一个脚本到另一个脚本追踪一个值。
- **未经询问绝不改动任何内容。** 你会先看到每个修复，并且可以撤销。
- **代码留在你的电脑上。** 本程序不使用 AI。

<a id="does"></a>

## 功能

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/route-dark.webp"><img src="../pictures/route-light.webp" width="100%" alt="找出黑客能利用的地方"></picture>
<h3>找出黑客能利用的地方</h3>
由玩家决定的金币、伤害或价格，免费获得的物品，以及让任何人都能删除东西的 remote。你能看到从玩家到造成损害之处的完整路线，包括中间的每个脚本。</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/warning-dark.webp"><img src="../pictures/warning-light.webp" width="100%" alt="提醒你注意免费模型"></picture>
<h3>提醒你注意免费模型</h3>
当你添加带有隐藏代码的模型时，会立刻出现警告。你可以查看代码、移除模型或保留它。</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/fix-dark.webp"><img src="../pictures/fix-light.webp" width="100%" alt="改动之前先展示修复内容"></picture>
<h3>改动之前先展示修复内容</h3>
简单的问题有 <b>Fix it</b> 按钮。对于其他问题，<b>Ask your AI</b> 会写好一个问题，你可以粘贴到任何 AI 里。</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/filters-dark.webp"><img src="../pictures/filters-light.webp" width="100%" alt="长列表也很好用"></picture>
<h3>长列表也很好用</h3>
可以搜索、筛选并保存搜索。你工作时列表会自动更新，试玩中出现的错误也会加进来。</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/causes-dark.webp"><img src="../pictures/causes-light.webp" width="100%" alt="一个原因，一个条目"></picture>
<h3>一个原因，一个条目</h3>
如果 20 个脚本调用了同一个错误的函数，列表只会说一次，并附上每个位置的链接。</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/gaps-dark.webp"><img src="../pictures/gaps-light.webp" width="100%" alt="没有检查的内容"></picture>
<h3>没有检查的内容</h3>
程序会告诉你哪些地方它无法查看，以免空的列表让人过于放心。</td>
</tr>
</table>

<sub>图片展示的是插件的真实面板，里面打开了一个小型测试游戏。图片由插件的代码在 Studio 之外绘制。</sub>

### 它会查找的所有内容

| 类别 | 例子 |
|---|---|
| **聊天规则** | 未经过滤就显示的玩家文字、缺少或过短的一分钟限制、旧的聊天系统、能发送消息的管理员工具，以及玩家可以输入文字的每个输入框 |
| **容易被黑的代码** | 由玩家决定的金币、伤害或价格、伪造的物品、免费获得的物品、攻击或踢出任何人、删除任何东西，以及在错误的地方发放的付费物品 |
| **隐藏代码** | 加载其他代码的脚本（即使经过伪装）、会复制自己的脚本、被推到视线之外的代码、混淆过的代码，以及名称为空或使用已知病毒名称的脚本 |
| **损坏的脚本** | Roblox 无法读取、因此完全不运行的代码，以及总会因错误而停止的行，例如名称拼写错误 |
| **Bug** | 保存或加载失败或服务器关闭时丢失的进度、让游戏卡死或不断堆积的循环、在错误的一端修改的数据，以及现在什么都不返回的旧文字过滤器 |
| **断开的连接** | 调用的模块里不存在的函数、混淆 `.` 和 `:`、永远互相等待的模块、没有人监听的 remote，以及被发送两次的玩家 |
| **出生点和工具** | 被挡住、没有固定、在世界之外或没人能用的出生点、无法拿在手里的工具，以及放在永远不会运行的位置的脚本 |
| **试玩** | 测试时让脚本停止的错误，以及出现在错误位置、掉落或立刻死亡的玩家。如果你开启相关设置，还包括不断增长的东西，以及游戏变慢的时间 |
| **2027 年的变化** | Roblox 表示将停止工作的聊天代码和虚拟形象代码 |

<details>
<summary><b>标签的含义</b></summary>

| 标签 | 含义 |
|---|---|
| **Fix this** | 看起来是 Roblox 书面聊天规则不允许的内容 |
| **Hackable** | 作弊者很可能会利用它 |
| **Hidden code** | 难以看到或从别处加载的代码，后门经常这样做 |
| **Bug** | 很可能会弄坏你的游戏或让玩家丢失进度 |
| **Check this** | 可能是问题，需要你自己查看 |
| **February 2027** | Roblox 在 2027 年 2 月 18 日更改 R15 虚拟形象时，可能会失效 |
| **May 2027** | Roblox 将其列为新聊天系统不支持的内容 |
| **Maybe** | 只是提示。在公开项目中，这些检查出错的次数太多 |

</details>

<a id="new"></a>

## 2.3.0 的新功能

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/breaks-dark.webp"><img src="../pictures/breaks-light.webp" width="100%" alt="看看一处改动会弄坏什么"></picture>
<h3>看看一处改动会弄坏什么</h3>
新的 <b>Project</b> 页面会显示某个东西在哪里被使用。先在副本上试一试改动，看看哪些地方会出错。你的游戏不会有任何变化。</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/hide-dark.webp"><img src="../pictures/hide-light.webp" width="100%" alt="只在这里隐藏"></picture>
<h3>只在这里隐藏</h3>
在一个文件夹或整个游戏中隐藏某一类问题。如果隐藏的内容与黑客或隐藏代码有关，列表仍然会告诉你。</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/measured-dark.webp"><img src="../pictures/measured-light.webp" width="100%" alt="测量你的试玩"></picture>
<h3>测量你的试玩</h3>
开启后，试玩结束时面板会告诉你什么在不断增长、什么残留了下来，以及游戏什么时候变慢。</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/tidy-dark.webp"><img src="../pictures/tidy-light.webp" width="100%" alt="指出可以整理的代码"></picture>
<h3>指出可以整理的代码</h3>
开启后，你还会看到没人使用的代码，或者可以写得更简单的代码。真正的问题仍然排在前面。</td>
</tr>
</table>

- **也支持 Mac 和 Linux：** 两者都有各自的下载文件。
- **一次在所有脚本中改名，** 需要先开启。你会先看到每一处，并且一步就能撤销。
- **为一个游戏编写自己的规则，** 例如“这个文件夹里的每个模块都有 Start 函数”。[这个页面（英文）](../rules.md)有八个例子。
- **误报更少，** 因为我们查看了数百个公开项目。检查也更快了。

完整列表见[更新内容（英文）](https://github.com/Berserker181/chat-rule-checker/blob/main/CHANGELOG.md)。

<a id="install"></a>

## 安装

1. **下载** [Windows](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe)、[Mac](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-mac.zip) 或 [Linux](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-linux.tar.gz) 版本并打开。它会自动把插件放进 Roblox Studio。[Mac](#mac) 和 [Linux](#linux) 还需要多几个步骤。
2. 在弹出的消息中**点击 OK**，在 Mac 上点击 **Keep running**。程序会继续在后台运行，没有窗口。
3. 在 Studio 中**打开你的游戏**。如果 Studio 已经打开，请先重启它。
4. 在 **Plugins** 选项卡中**点击 Check game**，然后点击 **Check my game**。如果 Studio 询问插件能否连接到 `localhost`，请允许：那就是你自己的电脑。

Windows 可能会警告不知道程序的作者是谁，因为程序没有签名。[发布页面](https://github.com/Berserker181/chat-rule-checker/releases/latest)说明了如何确认你的文件是真的。如果警告中提到病毒或威胁的名称，请不要打开文件，并[告诉我们](https://github.com/Berserker181/chat-rule-checker/issues)。

**第一次使用？** [指南（英文）](../guide.md)会一步一步带你完成第一次检查，还有适合大型游戏的技巧和代码示例。

<a id="mac"></a>

### 在 Mac 上

1. **解压** ChatRuleChecker-mac.zip，然后打开里面的应用。第一次打开时，Mac 会说它无法检查这个应用，因为我们没有付费购买 Apple 的签名。点击**完成**（Done）。
2. **打开“系统设置 > 隐私与安全性”**（System Settings > Privacy & Security），向下滚动，点击**仍要打开**（Open Anyway）。
3. **允许它使用你的“文稿”文件夹**（Documents），因为 Studio 把插件放在那里。然后点击 **Keep running**。

这个应用是为两种 Mac 构建的，但到目前为止只在配备 Intel 芯片的 Mac 上试过，还没有在配备 Apple 芯片的 Mac 上试过，也从未配合真正的 Studio 试过。如果它在你的 Mac 上不能用，请[告诉我们](https://github.com/Berserker181/chat-rule-checker/issues)。

<a id="linux"></a>

### 在 Linux 上

你需要在 [Vinegar](https://vinegarhq.org) 中使用 Roblox Studio。解压 ChatRuleChecker-linux.tar.gz，然后在终端中启动 `./ChatRuleChecker`。使用插件时请保持终端打开，按 Ctrl+C 可以停止。这个下载文件我们也还没有配合真正的 Studio 试过。

<a id="how"></a>

## 工作原理

在大型游戏里，出错的脚本和造成损害的脚本往往不是同一个。单独阅读时，每个脚本看起来都没问题。所以程序会先弄清所有脚本之间的联系，再追踪玩家发送的内容，直到发现不好的结果。

<p align="center"><img src="../checker-trace.svg" alt="ShopRemote, ShopService, Wallet"></p>

它能理解多种构建游戏的方式：模块和类、扩展其他类的类、信号、动作表、Knit、命令、带有 reducer 和 middleware 的 store、标签、组件、属性、值对象、队列和共享表。当多个问题来自同一个函数时，它会告诉你它们在哪里交汇，这样一次修复就可能全部解决。

### 我们做了什么

插件是你看到的部分。检查由我们自己用 Rust 编写的程序完成。

<p align="center"><img src="../checker-map.svg" alt="Roblox Studio, Rust"></p>

| 项目 | 数字与事实 |
|---|---|
| **速度** | 检查 1,833 个脚本、285,000 行代码只需 1.2 秒，修改后再次检查只需 0.04 秒。[测量方法以及与其他工具的比较（英文）](../benchmarks.md) |
| **我们自己的 Luau 引擎** | 能读取并运行 Roblox 脚本语言 Luau。少数部分（例如排序和模式匹配）[参照了 Luau 的开源代码](../../sharp-luau/NOTICE) |
| **安全的 Rust** | 没有任何 `unsafe` 代码，编译器会拒绝它 |
| **测试** | 在模拟的 Studio 中对插件进行 346 项测试，还有 18,900 个损坏的脚本，程序不能因它们而崩溃。测试在 Windows、Linux 和 Mac 上运行 |

这个引擎不用 Studio 也能工作。[`sharp-luau`](../../sharp-luau) 可以在命令行中查找 Luau 文件里的错误并运行这些文件：

<p align="center"><img src="../pictures/terminal.webp" width="760" alt="sharp-luau check, sharp-luau run"></p>

<a id="cant"></a>

## 它做不到的事

- **它不能保证你的游戏不会被下架或被黑。** Roblox 没有公开其检测方式。
- 它可能会漏掉一些问题。每个大型游戏的构建方式都不同，有时它无法追踪数据。在我们专门封存用于测试的 14 个自制游戏中，它找到了 48 个故意埋入的问题中的 39 个，42 条报告中有 3 条是误报。真实的游戏更复杂：在我们以前从未看过的公开项目中，大约每 10 个警告有 7 个是对的。
- 它不是杀毒软件。藏得很好的后门可能会逃过检查。
- 它看不到游戏运行时才加载的代码，也看不到同一游戏中的其他场景。
- 它可能会出错。修改代码之前请先阅读。
- 它只修改脚本的文字，以及你要求更改的名称。它不会移动或建造游戏里的东西。
- 关闭 Studio 之后，就不能再撤销以前的修复了。

依据 Roblox 的官方文档：[聊天指南](https://create.roblox.com/docs/chat/guidelines)、[文字过滤](https://create.roblox.com/docs/ui/text-filtering)、[安全](https://create.roblox.com/docs/scripting/security/security-tactics)和 [2027 年 5 月的变化](https://devforum.roblox.com/t/4948433)。

这是一个社区项目，不是由 Roblox 制作或批准的。

<a id="help"></a>

## 帮助

### 如果按钮没有出现

- 确认已经打开了一个游戏，而不只是 Studio 的起始页。
- 请看 **Plugins** 选项卡，而不是 **Manage Plugins**。那个窗口只列出 Roblox 商店里的插件。
- 打开 Chat Rule Checker 之后，重启 Studio。
- 还是没有？下载 [`ChatRuleChecker.rbxmx`](../../dist/ChatRuleChecker.rbxmx)，在 Studio 的 Plugins 选项卡中点击 **Plugins Folder**，把文件放进那个文件夹，然后重启 Studio。

### 如果提示程序没有运行

再次打开 Chat Rule Checker，列表随后会自动更新。如果无法启动，可能还有一个旧的 `sharp-luau` 窗口开着。请先关闭它。

### 如果出现其他问题

在面板中打开 **Help**，点击 **Copy details for help**，然后把文字粘贴到[新的报告](https://github.com/Berserker181/chat-rule-checker/issues)中。里面没有代码，也没有你游戏中的名称。

### 更新、停止或移除

- **更新：** 下载并打开新版本。它会取代旧版本并更新插件。
- **停止：** 再次打开程序，然后点击 **Cancel**，在 Mac 上点击 **Stop**。
- **移除：** 先停止程序并删除它，再从 Studio 的插件文件夹中删除 `ChatRuleChecker.rbxmx`。

## 面向开发者

如何构建、测试和参与，请看[英文页面](../../README.md#for-developers)和 [CONTRIBUTING.md](../../CONTRIBUTING.md)。

## 许可证

[MIT 许可证](../../LICENSE-MIT)或 [Apache 许可证 2.0](../../LICENSE-APACHE)，任选其一（`MIT OR Apache-2.0`）。
