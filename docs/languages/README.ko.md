<p align="center">
  <img src="../logo.svg" width="140" alt="Chat Rule Checker">
</p>

<h1 align="center">Chat Rule Checker</h1>

<p align="center">
  Roblox 게임의 버그, 고장 난 스크립트, 해킹에 취약한 코드, 숨겨진 코드, 채팅 규칙 문제를 찾아<br>
  쉬운 영어로 설명합니다. Roblox Studio 안에서 바로 쓸 수 있고, 무료입니다.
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
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe"><b>⬇ Windows용 다운로드</b></a> · <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-mac.zip"><b>Mac</b></a> · <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-linux.tar.gz"><b>Linux</b></a><br>
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest">새로운 내용과 모든 파일</a>
</p>

<p align="center"><!-- languages -->
  <a href="../../README.md">English</a> · <a href="README.zh.md">中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.es.md">Español</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a> · <a href="README.de.md">Deutsch</a> · <a href="README.id.md">Bahasa Indonesia</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center"><img src="../pictures/hero.webp" width="100%" alt="Chat Rule Checker"></p>

<p align="center">
  <a href="#does">기능</a> · <a href="#new">새로운 기능</a> · <a href="#install">설치</a> · <a href="../guide.md">가이드(영어)</a> · <a href="#how">작동 방식</a> · <a href="#mac">Mac과 Linux</a> · <a href="#help">도움말</a>
</p>

> 플러그인과 가이드는 영어로 되어 있습니다. 이 페이지는 [영어 페이지](../../README.md)의 번역입니다.

문제마다 어디에 있는지, 왜 중요한지, 어떻게 해야 하는지 알려 줍니다.

- **게임 전체를 검사합니다.** 값이 스크립트에서 스크립트로 가는 길을 따라갑니다.
- **묻지 않고 바꾸는 일이 없습니다.** 수정 내용을 먼저 보고, 되돌릴 수도 있습니다.
- **코드는 내 컴퓨터에만 있습니다.** 이 프로그램은 AI를 사용하지 않습니다.

<a id="does"></a>

## 기능

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/route-dark.webp"><img src="../pictures/route-light.webp" width="100%" alt="해커가 악용할 수 있는 곳을 찾습니다"></picture>
<h3>해커가 악용할 수 있는 곳을 찾습니다</h3>
플레이어가 정하는 코인, 대미지, 가격, 공짜 아이템, 누구나 무언가를 삭제할 수 있는 리모트 등입니다. 플레이어에서 피해가 생기는 곳까지의 경로를 중간의 모든 스크립트와 함께 보여 줍니다.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/warning-dark.webp"><img src="../pictures/warning-light.webp" width="100%" alt="무료 모델을 경고합니다"></picture>
<h3>무료 모델을 경고합니다</h3>
숨겨진 코드가 있는 모델을 추가하면 바로 경고가 나타납니다. 코드를 보거나, 모델을 제거하거나, 그대로 둘 수 있습니다.</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/fix-dark.webp"><img src="../pictures/fix-light.webp" width="100%" alt="바꾸기 전에 수정 내용을 보여 줍니다"></picture>
<h3>바꾸기 전에 수정 내용을 보여 줍니다</h3>
간단한 문제에는 <b>Fix it</b> 버튼이 있습니다. 나머지는 <b>Ask your AI</b>가 어떤 AI에든 붙여 넣을 수 있는 질문을 써 줍니다.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/filters-dark.webp"><img src="../pictures/filters-light.webp" width="100%" alt="긴 목록도 쓰기 쉽습니다"></picture>
<h3>긴 목록도 쓰기 쉽습니다</h3>
검색하고, 걸러 내고, 검색을 저장하세요. 작업하는 동안 목록이 저절로 업데이트되고, 플레이 테스트에서 나온 오류도 추가됩니다.</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/causes-dark.webp"><img src="../pictures/causes-light.webp" width="100%" alt="원인 하나에 항목 하나"></picture>
<h3>원인 하나에 항목 하나</h3>
스크립트 20개가 같은 잘못된 함수를 호출해도 목록에는 한 번만 나오고, 각 위치로 가는 링크가 붙습니다.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/gaps-dark.webp"><img src="../pictures/gaps-light.webp" width="100%" alt="검사하지 못한 곳"></picture>
<h3>검사하지 못한 곳</h3>
프로그램이 살펴보지 못한 곳을 알려 줍니다. 목록이 비어 있어도 완전히 안전하다고 오해하지 않도록 하기 위해서입니다.</td>
</tr>
</table>

<sub>그림은 작은 테스트 게임을 연 플러그인의 실제 패널입니다. Studio 밖에서 플러그인 코드로 그렸습니다.</sub>

### 찾아내는 모든 것

| 종류 | 예 |
|---|---|
| **채팅 규칙** | 필터 없이 표시되는 플레이어의 글, 없거나 너무 짧은 1분 제한, 이전 채팅 시스템, 메시지를 보낼 수 있는 관리자 도구, 플레이어가 입력할 수 있는 모든 칸 |
| **해킹에 취약한 코드** | 플레이어가 정하는 코인, 대미지, 가격, 가짜 아이템, 공짜 아이템, 누구든 때리거나 추방하기, 무엇이든 삭제하기, 잘못된 곳에서 지급되는 유료 아이템 |
| **숨겨진 코드** | 다른 코드를 불러오는 스크립트(위장한 것도 포함), 자신을 복사하는 스크립트, 보이지 않는 곳으로 밀어 놓은 코드, 난독화된 코드, 이름이 비었거나 알려진 바이러스 이름인 스크립트 |
| **고장 난 스크립트** | Roblox가 읽을 수 없어 전혀 실행되지 않는 코드, 이름을 잘못 쓴 경우처럼 항상 오류로 멈추는 줄 |
| **버그** | 저장이나 불러오기가 실패하거나 서버가 닫힐 때 사라지는 진행 상황, 게임을 멈추게 하거나 계속 쌓이는 반복문, 잘못된 쪽에서 바뀌는 스탯, 이제 아무것도 돌려주지 않는 옛 텍스트 필터 |
| **끊어진 연결** | 호출한 모듈에 없는 함수, `.`과 `:`의 혼동, 서로를 영원히 기다리는 모듈, 아무도 듣지 않는 리모트, 두 번 전달되는 플레이어 |
| **스폰과 도구** | 막혔거나, 고정되지 않았거나, 월드 밖에 있거나, 아무도 쓸 수 없는 스폰, 손에 들 수 없는 도구, 절대 실행되지 않는 곳에 있는 스크립트 |
| **플레이 테스트** | 테스트 중에 스크립트를 멈추는 오류, 잘못된 곳에 나타나거나 떨어지거나 바로 죽는 플레이어. 설정을 켜면 계속 늘어나는 것과 게임이 느려진 때도 알려 줍니다 |
| **2027년 변경 사항** | Roblox가 작동을 멈출 것이라고 밝힌 채팅 코드와 아바타 코드 |

<details>
<summary><b>라벨의 뜻</b></summary>

| 라벨 | 뜻 |
|---|---|
| **Fix this** | Roblox의 채팅 규칙에 적힌 금지 사항으로 보임 |
| **Hackable** | 치터가 악용할 가능성이 큼 |
| **Hidden code** | 보기 어렵거나 다른 곳에서 불러오는 코드. 백도어가 자주 쓰는 방식 |
| **Bug** | 게임을 고장 내거나 플레이어의 진행 상황을 잃게 할 가능성이 큼 |
| **Check this** | 문제일 수도 있으니 직접 확인해야 함 |
| **February 2027** | 2027년 2월 18일에 Roblox가 R15 아바타를 바꾸면 고장 날 수 있음 |
| **May 2027** | Roblox가 새 채팅 시스템에서 지원하지 않는다고 밝힘 |
| **Maybe** | 힌트일 뿐입니다. 공개 프로젝트에서 이 검사들은 너무 자주 틀렸습니다 |

</details>

<a id="new"></a>

## 2.3.0의 새로운 기능

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/breaks-dark.webp"><img src="../pictures/breaks-light.webp" width="100%" alt="바꾸면 무엇이 망가지는지 보기"></picture>
<h3>바꾸면 무엇이 망가지는지 보기</h3>
새 <b>Project</b> 페이지는 무언가가 어디에서 쓰이는지 보여 줍니다. 먼저 복사본에서 바꿔 보고 무엇이 실패할지 확인하세요. 게임은 전혀 바뀌지 않습니다.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/hide-dark.webp"><img src="../pictures/hide-light.webp" width="100%" alt="여기에서만 숨기기"></picture>
<h3>여기에서만 숨기기</h3>
한 폴더나 게임 전체에서 한 종류의 문제를 숨길 수 있습니다. 해킹이나 숨겨진 코드에 관한 것이 숨겨져 있으면 목록이 계속 알려 줍니다.</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/measured-dark.webp"><img src="../pictures/measured-light.webp" width="100%" alt="플레이 테스트 측정"></picture>
<h3>플레이 테스트 측정</h3>
켜 두면 플레이 테스트가 끝난 뒤 무엇이 계속 늘어나는지, 무엇이 남아 있는지, 게임이 언제 느렸는지 패널이 알려 줍니다.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/tidy-dark.webp"><img src="../pictures/tidy-light.webp" width="100%" alt="정리할 수 있는 코드 보기"></picture>
<h3>정리할 수 있는 코드 보기</h3>
켜 두면 아무도 쓰지 않는 코드나 더 간단하게 쓸 수 있는 코드도 보여 줍니다. 문제가 항상 먼저 나옵니다.</td>
</tr>
</table>

- **Mac과 Linux도 지원합니다:** 각각의 다운로드가 있습니다.
- **모든 스크립트에서 이름을 한 번에 바꾸기,** 설정을 켜면 쓸 수 있습니다. 바뀔 곳을 먼저 모두 보여 주고, 한 번에 되돌릴 수 있습니다.
- **게임마다 나만의 규칙,** 예를 들어 "이 폴더의 모든 모듈에는 Start 함수가 있다". [이 페이지(영어)](../rules.md)에 예시 여덟 개가 있습니다.
- **잘못된 경고가 줄었습니다.** 공개 프로젝트 수백 개를 살펴본 결과입니다. 검사도 더 빨라졌습니다.

전체 목록은 [새로운 내용(영어)](https://github.com/Berserker181/chat-rule-checker/blob/main/CHANGELOG.md)에 있습니다.

<a id="install"></a>

## 설치

1. [Windows](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe), [Mac](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-mac.zip) 또는 [Linux](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-linux.tar.gz)용을 **다운로드**해서 여세요. 플러그인을 Roblox Studio에 자동으로 넣어 줍니다. [Mac](#mac)과 [Linux](#linux)에서는 몇 단계가 더 필요합니다.
2. 메시지에서 **OK를 클릭**하세요. Mac에서는 **Keep running**입니다. 프로그램은 창 없이 백그라운드에서 계속 실행됩니다.
3. Studio에서 **게임을 여세요**. Studio가 이미 열려 있었다면 먼저 다시 시작하세요.
4. **Plugins** 탭에서 **Check game**을 클릭한 다음 **Check my game**을 클릭하세요. 플러그인이 `localhost`에 연결해도 되는지 Studio가 물으면 허용하세요. 바로 내 컴퓨터를 뜻합니다.

프로그램에 서명이 없어서 Windows가 만든 사람을 알 수 없다고 경고할 수 있습니다. 파일이 진짜인지 확인하는 방법은 [릴리스 페이지](https://github.com/Berserker181/chat-rule-checker/releases/latest)에 있습니다. 경고에 바이러스나 위협의 이름이 나오면 파일을 열지 말고 [알려 주세요](https://github.com/Berserker181/chat-rule-checker/issues).

**처음이신가요?** [가이드(영어)](../guide.md)가 첫 검사를 차근차근 안내합니다. 큰 게임을 위한 팁과 코드 예제도 있습니다.

<a id="mac"></a>

### Mac에서 쓰기

1. ChatRuleChecker-mac.zip의 **압축을 풀고** 안에 있는 앱을 여세요. 처음에는 Mac이 이 앱을 확인할 수 없다고 말합니다. 우리가 Apple 서명 비용을 내지 않기 때문입니다. **완료**(Done)를 클릭하세요.
2. **시스템 설정 > 개인정보 보호 및 보안**(System Settings > Privacy & Security)을 열고, 아래로 스크롤해서 **그래도 열기**(Open Anyway)를 클릭하세요.
3. **문서 폴더(Documents) 사용을 허용**하세요. Studio가 플러그인을 거기에 두기 때문입니다. 그런 다음 **Keep running**을 클릭하세요.

이 앱은 두 종류의 Mac용으로 만들었지만, 지금까지 Intel 칩이 있는 Mac에서만 써 봤습니다. Apple 칩이 있는 Mac이나 실제 Studio에서는 아직 써 보지 못했습니다. 작동하지 않으면 [알려 주세요](https://github.com/Berserker181/chat-rule-checker/issues).

<a id="linux"></a>

### Linux에서 쓰기

[Vinegar](https://vinegarhq.org)에서 실행되는 Roblox Studio가 필요합니다. ChatRuleChecker-linux.tar.gz의 압축을 풀고 터미널에서 `./ChatRuleChecker`를 시작하세요. 플러그인을 쓰는 동안 터미널을 열어 두고, 멈추려면 Ctrl+C를 누르세요. 이 다운로드도 실제 Studio에서는 아직 써 보지 못했습니다.

<a id="how"></a>

## 작동 방식

큰 게임에서는 실수가 있는 스크립트와 피해가 생기는 스크립트가 다른 경우가 많습니다. 하나씩 읽으면 모든 스크립트가 괜찮아 보입니다. 그래서 이 프로그램은 먼저 모든 스크립트가 어떻게 연결되어 있는지 파악한 다음, 플레이어가 보내는 값을 문제가 생기는 곳까지 따라갑니다.

<p align="center"><img src="../checker-trace.svg" alt="ShopRemote, ShopService, Wallet"></p>

게임을 만드는 여러 방식을 이해합니다. 모듈과 클래스, 다른 클래스를 확장하는 클래스, 시그널, 액션 테이블, Knit, 명령어, reducer와 middleware가 있는 스토어, 태그, 컴포넌트, 속성, 값 오브젝트, 큐, 공유 테이블 등입니다. 여러 문제가 같은 함수에서 나오면 어디서 만나는지 알려 주므로, 한 번의 수정으로 모두 해결할 수도 있습니다.

### 우리가 만든 것

눈에 보이는 부분이 플러그인입니다. 검사는 Rust로 작성한 우리만의 프로그램이 합니다.

<p align="center"><img src="../checker-map.svg" alt="Roblox Studio, Rust"></p>

| 항목 | 숫자와 사실 |
|---|---|
| **속도** | 스크립트 1,833개, 285,000줄을 1.2초에 검사하고, 수정한 뒤에는 0.04초에 다시 검사합니다. [측정 방법과 다른 도구와의 비교(영어)](../benchmarks.md) |
| **직접 만든 Luau 엔진** | Roblox 스크립트 언어인 Luau를 읽고 실행합니다. 정렬과 패턴 검색 같은 일부는 [Luau의 오픈 소스를 따릅니다](../../sharp-luau/NOTICE) |
| **안전한 Rust** | `unsafe` 코드가 없습니다. 컴파일러가 거부합니다 |
| **테스트** | 모의 Studio에서 하는 플러그인 테스트 346개, 그리고 프로그램을 멈추게 해서는 안 되는 손상된 스크립트 18,900개. 테스트는 Windows, Linux, Mac에서 실행됩니다 |

엔진은 Studio 없이도 작동합니다. [`sharp-luau`](../../sharp-luau)는 명령줄에서 Luau 파일의 실수를 찾고 파일을 실행합니다.

<p align="center"><img src="../pictures/terminal.webp" width="760" alt="sharp-luau check, sharp-luau run"></p>

<a id="cant"></a>

## 할 수 없는 것

- **게임이 삭제되거나 해킹당하지 않는다고 약속할 수는 없습니다.** Roblox는 감지 방식을 공개하지 않습니다.
- 놓치는 것이 있을 수 있습니다. 큰 게임은 저마다 다르게 만들어져 있고, 데이터의 흐름을 따라가지 못할 때도 있습니다. 테스트용으로 봉인해 둔 자체 제작 게임 14개에서 일부러 심어 둔 문제 48개 중 39개를 찾았고, 알림 42개 중 3개는 잘못된 경고였습니다. 실제 게임은 더 복잡합니다. 전에 본 적이 없는 공개 프로젝트에서는 경고 10개 중 약 7개가 맞았습니다.
- 바이러스 검사기가 아닙니다. 잘 숨겨진 백도어는 빠져나갈 수 있습니다.
- 게임이 실행되는 동안 불러오는 코드나 같은 게임의 다른 플레이스는 볼 수 없습니다.
- 틀릴 수 있습니다. 코드를 바꾸기 전에 읽어 보세요.
- 스크립트의 글과, 새 이름을 요청했을 때 그 이름만 바꿉니다. 게임 안의 물건을 옮기거나 만들지 않습니다.
- Studio를 닫은 뒤에는 이전 수정을 더 이상 되돌릴 수 없습니다.

Roblox 공식 문서를 바탕으로 합니다: [채팅 지침](https://create.roblox.com/docs/chat/guidelines), [텍스트 필터링](https://create.roblox.com/docs/ui/text-filtering), [보안](https://create.roblox.com/docs/scripting/security/security-tactics), [2027년 5월 변경 사항](https://devforum.roblox.com/t/4948433).

커뮤니티 프로젝트입니다. Roblox가 만들거나 승인한 것이 아닙니다.

<a id="help"></a>

## 도움말

### 버튼이 나타나지 않을 때

- Studio 시작 페이지만이 아니라 게임이 열려 있는지 확인하세요.
- **Manage Plugins**가 아니라 **Plugins** 탭을 보세요. Manage Plugins 창에는 Roblox 스토어의 플러그인만 나옵니다.
- Chat Rule Checker를 연 다음 Studio를 다시 시작하세요.
- 그래도 없나요? [`ChatRuleChecker.rbxmx`](../../dist/ChatRuleChecker.rbxmx)를 다운로드하고, Studio의 Plugins 탭에서 **Plugins Folder**를 클릭해 그 폴더에 파일을 넣은 뒤 Studio를 다시 시작하세요.

### 프로그램이 실행 중이 아니라고 나올 때

Chat Rule Checker를 다시 여세요. 그러면 목록이 저절로 업데이트됩니다. 시작되지 않으면 이전 `sharp-luau` 창이 아직 열려 있을 수 있습니다. 먼저 그 창을 닫으세요.

### 다른 문제가 생겼을 때

패널에서 **Help**를 열고 **Copy details for help**를 클릭한 다음, 그 내용을 [새 신고](https://github.com/Berserker181/chat-rule-checker/issues)에 붙여 넣으세요. 게임의 코드나 이름은 들어 있지 않습니다.

### 업데이트, 중지, 제거

- **업데이트:** 새 버전을 다운로드해서 여세요. 이전 버전을 대신하고 플러그인도 업데이트합니다.
- **중지:** 프로그램을 다시 열고 **Cancel**을 클릭하세요. Mac에서는 **Stop**입니다.
- **제거:** 중지한 뒤 프로그램을 삭제하고, Studio의 플러그인 폴더에서 `ChatRuleChecker.rbxmx`를 삭제하세요.

## 개발자를 위해

빌드, 테스트, 참여 방법은 [영어 페이지](../../README.md#for-developers)와 [CONTRIBUTING.md](../../CONTRIBUTING.md)에 있습니다.

## 라이선스

[MIT 라이선스](../../LICENSE-MIT) 또는 [Apache 라이선스 2.0](../../LICENSE-APACHE) 중 원하는 것을 고르세요 (`MIT OR Apache-2.0`).
