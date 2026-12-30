<p align="center">
  <img src="../logo.svg" width="140" alt="Chat Rule Checker">
</p>

<h1 align="center">Chat Rule Checker</h1>

<p align="center">
  Знаходить помилки, зламані скрипти, вразливий і прихований код та порушення правил чату у твоїй грі Roblox<br>
  і пояснює їх простою англійською. Просто в Roblox Studio і безкоштовно.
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
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe"><b>⬇ Завантажити для Windows</b></a> · <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-mac.zip"><b>Mac</b></a> · <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-linux.tar.gz"><b>Linux</b></a><br>
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest">Що нового та всі файли</a>
</p>

<p align="center"><!-- languages -->
  <a href="../../README.md">English</a> · <a href="README.zh.md">中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.es.md">Español</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.de.md">Deutsch</a> · <a href="README.id.md">Bahasa Indonesia</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center"><img src="../pictures/hero.webp" width="100%" alt="Chat Rule Checker"></p>

<p align="center">
  <a href="#does">Що вміє</a> · <a href="#new">Що нового</a> · <a href="#install">Встановлення</a> · <a href="../guide.md">Посібник (англійською)</a> · <a href="#how">Як це працює</a> · <a href="#mac">Mac і Linux</a> · <a href="#help">Допомога</a>
</p>

> Плагін і посібник англійською мовою. Ця сторінка — переклад [англійської сторінки](../../README.md).

Для кожної проблеми видно, де вона, чому це важливо і що робити.

- **Перевіряє всю гру** та простежує значення від скрипту до скрипту.
- **Нічого не змінює без запитання.** Спершу ти бачиш кожне виправлення, і його можна скасувати.
- **Код залишається на твоєму комп'ютері.** Програма не використовує ШІ.

<a id="does"></a>

## Що вміє

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/route-dark.webp"><img src="../pictures/route-light.webp" width="100%" alt="Знаходить те, чим можуть скористатися хакери"></picture>
<h3>Знаходить те, чим можуть скористатися хакери</h3>
Монети, шкода або ціни, які визначає гравець, безкоштовні предмети та remote, через які будь-хто може щось видалити. Ти бачиш шлях від гравця до місця, де завдається шкода, через усі скрипти дорогою.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/warning-dark.webp"><img src="../pictures/warning-light.webp" width="100%" alt="Попереджає про безкоштовні моделі"></picture>
<h3>Попереджає про безкоштовні моделі</h3>
Коли ти додаєш модель із прихованим кодом, одразу з'являється попередження. Можна переглянути код, видалити модель або залишити її.</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/fix-dark.webp"><img src="../pictures/fix-light.webp" width="100%" alt="Показує виправлення, перш ніж щось змінити"></picture>
<h3>Показує виправлення, перш ніж щось змінити</h3>
Прості проблеми мають кнопку <b>Fix it</b>. Для решти <b>Ask your AI</b> пише запитання, яке можна вставити в будь-який ШІ.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/filters-dark.webp"><img src="../pictures/filters-light.webp" width="100%" alt="З довгим списком легко працювати"></picture>
<h3>З довгим списком легко працювати</h3>
Шукай, фільтруй і зберігай пошуки. Список сам оновлюється, поки ти працюєш, і до нього додаються помилки з твоїх тестових запусків.</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/causes-dark.webp"><img src="../pictures/causes-light.webp" width="100%" alt="Одна причина — один запис"></picture>
<h3>Одна причина — один запис</h3>
Якщо 20 скриптів викликають ту саму неправильну функцію, список каже про це один раз, із посиланням на кожне місце.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/gaps-dark.webp"><img src="../pictures/gaps-light.webp" width="100%" alt="Що не перевірено"></picture>
<h3>Що не перевірено</h3>
Програма повідомляє, куди вона не змогла зазирнути, щоб порожній список не обіцяв забагато.</td>
</tr>
</table>

<sub>На зображеннях справжня панель плагіна з невеликою тестовою грою. Вони намальовані з його коду, поза Studio.</sub>

### Усе, що він шукає

| Що знаходить | Наприклад |
|---|---|
| **Правила чату** | текст гравців без фільтра, відсутні або надто короткі обмеження в одну хвилину, стара система чату, інструменти адміністратора, які можуть надсилати повідомлення, і кожне поле, де гравці можуть писати |
| **Вразливий код** | монети, шкода або ціни, які визначає гравець, підроблені предмети, безкоштовні предмети, можливість вдарити чи вигнати будь-кого, видалити будь-що, і платні предмети, видані не в тому місці |
| **Прихований код** | скрипти, які завантажують інший код (навіть замаскований), скрипти, які копіюють себе, код, зсунутий за межі видимості, заплутаний код і скрипти без імені або з іменами відомих вірусів |
| **Зламані скрипти** | код, який Roblox не може прочитати, тож він зовсім не працює, і рядки, які завжди зупиняються з помилкою, наприклад через одруківку в імені |
| **Помилки** | прогрес, який втрачається через збій збереження чи завантаження або закриття сервера, цикли, які підвішують гру або накопичуються, показники, змінені не на тому боці, і старий фільтр тексту, який тепер нічого не повертає |
| **Зламані зв'язки** | функції, яких немає в модулі, з якого їх викликають, переплутані `.` і `:`, модулі, які вічно чекають один на одного, remote, які ніхто не слухає, і гравець, переданий двічі |
| **Точки появи та інструменти** | точки появи, які заблоковані, не закріплені, розташовані за межами світу або нікому не доступні, інструменти, які не можна тримати, і скрипти там, де вони ніколи не запускаються |
| **Тестові запуски** | помилки, які зупиняють скрипт під час перевірки, і гравці, які з'являються не там, падають або одразу гинуть. Якщо ввімкнути, то й те, що постійно росте, і коли гра гальмувала |
| **Зміни 2027 року** | код чату та аватарів, який, за словами Roblox, перестане працювати |

<details>
<summary><b>Що означають мітки</b></summary>

| Мітка | Значення |
|---|---|
| **Fix this** | Схоже на те, що забороняють письмові правила чату Roblox |
| **Hackable** | Чітер, найімовірніше, зможе цим скористатися |
| **Hidden code** | Код, який важко побачити або який завантажується з іншого місця. Так часто роблять бекдори |
| **Bug** | Найімовірніше, зламає гру або позбавить гравців прогресу |
| **Check this** | Можливо, це проблема. Потрібно подивитися самостійно |
| **February 2027** | Може зламатися, коли Roblox змінить аватари R15 18 лютого 2027 року |
| **May 2027** | Roblox зазначає, що це не підтримується в новій системі чату |
| **Maybe** | Лише підказка. У публічних проєктах ці перевірки надто часто помилялися |

</details>

<a id="new"></a>

## Нове у версії 2.3.0

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/breaks-dark.webp"><img src="../pictures/breaks-light.webp" width="100%" alt="Подивись, що зламає зміна"></picture>
<h3>Подивись, що зламає зміна</h3>
Нова сторінка <b>Project</b> показує, де щось використовується. Спершу спробуй зміну на копії та подивись, що перестане працювати. У твоїй грі нічого не змінюється.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/hide-dark.webp"><img src="../pictures/hide-light.webp" width="100%" alt="Сховати лише тут"></picture>
<h3>Сховати лише тут</h3>
Сховай один вид проблем в одній папці або в усій грі. Якщо сховано щось про злом чи прихований код, список усе одно про це скаже.</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/measured-dark.webp"><img src="../pictures/measured-light.webp" width="100%" alt="Вимірює тестові запуски"></picture>
<h3>Вимірює тестові запуски</h3>
Якщо ввімкнути, після запуску панель скаже, що постійно росте, що залишилося зайвим і коли гра гальмувала.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/tidy-dark.webp"><img src="../pictures/tidy-light.webp" width="100%" alt="Показує, що можна прибрати"></picture>
<h3>Показує, що можна прибрати</h3>
Якщо ввімкнути, ти побачиш і код, який ніхто не використовує або який можна написати простіше. Проблеми все одно йдуть першими.</td>
</tr>
</table>

- **Тепер і для Mac, і для Linux:** для кожної системи є свій файл.
- **Нове ім'я одразу в усіх скриптах,** якщо ввімкнути. Спершу ти бачиш кожне місце, а скасувати все можна одним кроком.
- **Власні правила для гри,** наприклад «у кожному модулі цієї папки є функція Start». [На цій сторінці (англійською)](../rules.md) вісім прикладів.
- **Менше хибних тривог** після перегляду сотень відкритих проєктів, і перевірка йде швидше.

Повний список — у розділі [«Що нового» (англійською)](https://github.com/Berserker181/chat-rule-checker/blob/main/CHANGELOG.md).

<a id="install"></a>

## Встановлення

1. **Завантаж** програму для [Windows](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe), [Mac](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-mac.zip) або [Linux](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-linux.tar.gz) і відкрий її. Вона сама додасть плагін до Roblox Studio. На [Mac](#mac) і в [Linux](#linux) потрібно ще кілька кроків.
2. **Натисни OK** у повідомленні, а на Mac — **Keep running**. Програма й далі працюватиме у фоні, без вікна.
3. **Відкрий свою гру** в Studio. Якщо Studio вже була відкрита, спершу перезапусти її.
4. **Натисни Check game** на вкладці **Plugins**, потім **Check my game**. Якщо Studio запитає, чи можна плагіну підключитися до `localhost`, дозволь: це твій власний комп'ютер.

Windows може попередити, що не знає автора програми, бо вона не підписана. [Сторінка випуску](https://github.com/Berserker181/chat-rule-checker/releases/latest) показує, як переконатися, що твій файл справжній. Якщо в попередженні названо вірус або загрозу, не відкривай файл і [повідом нам](https://github.com/Berserker181/chat-rule-checker/issues).

**Уперше тут?** [Посібник (англійською)](../guide.md) крок за кроком проведе тебе через першу перевірку. Там є й поради для великих ігор, і приклади з кодом.

<a id="mac"></a>

### На Mac

1. **Розпакуй** ChatRuleChecker-mac.zip і відкрий програму всередині. Першого разу Mac скаже, що не може перевірити програму, бо ми не платимо за підпис Apple. Натисни **Готово** (Done).
2. **Відкрий Системні параметри > Приватність і безпека** (System Settings > Privacy & Security), прокрути вниз і натисни **Усе одно відкрити** (Open Anyway).
3. **Дозволь доступ до папки «Документи»** (Documents), бо Studio зберігає там плагіни. Потім натисни **Keep running**.

Програму зібрано для обох видів Mac, але поки що її пробували лише на Mac із чипом Intel. На Mac із чипом Apple та зі справжньою Studio її ще не пробували. Якщо в тебе вона не працює, [напиши нам](https://github.com/Berserker181/chat-rule-checker/issues).

<a id="linux"></a>

### У Linux

Потрібна Roblox Studio у [Vinegar](https://vinegarhq.org). Розпакуй ChatRuleChecker-linux.tar.gz і запусти `./ChatRuleChecker` у терміналі. Не закривай термінал, поки користуєшся плагіном, а щоб зупинити програму, натисни Ctrl+C. Зі справжньою Studio ми цей файл теж іще не пробували.

<a id="how"></a>

## Як це працює

У великій грі помилка часто не в тому скрипті, де завдається шкода. Якщо читати скрипти окремо, кожен має правильний вигляд. Тому програма спершу дізнається, як пов'язані всі твої скрипти, а потім простежує те, що надсилають гравці, доки не станеться щось погане.

<p align="center"><img src="../checker-trace.svg" alt="ShopRemote, ShopService, Wallet"></p>

Вона розуміє багато способів будувати гру: модулі та класи, класи, що розширюють інші класи, сигнали, таблиці дій, Knit, команди, сховища з reducer і middleware, теги, компоненти, атрибути, об'єкти-значення, черги та спільні таблиці. Коли кілька проблем походять з однієї функції, вона показує, де вони сходяться, тож одне виправлення може вирішити їх усі.

### Що ми створили

Плагін — це та частина, яку ти бачиш. Перевірку виконує наша власна програма, написана на Rust.

<p align="center"><img src="../checker-map.svg" alt="Roblox Studio, Rust"></p>

| Що | У цифрах і фактах |
|---|---|
| **Швидкість** | 1 833 скрипти на 285 000 рядків за 1,2 секунди, а після зміни знову за 0,04 секунди. [Як ми вимірювали та порівняння з іншими інструментами (англійською)](../benchmarks.md) |
| **Власний рушій Luau** | Читає та виконує Luau, мову скриптів Roblox. Деякі частини, як-от сортування та пошук за шаблоном, [відповідають відкритому коду Luau](../../sharp-luau/NOTICE) |
| **Безпечний Rust** | Жодного коду `unsafe`. Компілятор його не пропускає |
| **Тести** | 346 тестів плагіна в імітації Studio та 18 900 пошкоджених скриптів, від яких програма не має падати. Тести виконуються на Windows, Linux і Mac |

Рушій працює і без Studio. [`sharp-luau`](../../sharp-luau) знаходить помилки у файлах Luau та запускає їх із командного рядка:

<p align="center"><img src="../pictures/terminal.webp" width="760" alt="sharp-luau check, sharp-luau run"></p>

<a id="cant"></a>

## Чого він не вміє

- **Він не може обіцяти, що твою гру не видалять і не зламають.** Roblox не публікує, як працює його система виявлення.
- Він може щось пропустити. Кожна велика гра побудована по-своєму, і часом простежити дані не вдається. У 14 вигаданих іграх, які ми тримаємо закритими для перевірки, він знаходить 39 із 48 навмисно доданих проблем, а 3 із 42 його повідомлень виявляються хибними. Справжні ігри складніші: у відкритих проєктах, яких ми раніше ніколи не бачили, правильними були приблизно 7 попереджень із 10.
- Це не антивірус. Добре захований бекдор може прослизнути.
- Він не бачить коду, який завантажується під час гри, та інших місць тієї самої гри.
- Він може помилятися. Прочитай код, перш ніж змінювати його.
- Він змінює лише текст скриптів та ім'я, якщо ти просиш нове. Він нічого не переміщує і не будує у твоїй грі.
- Після закриття Studio він уже не може скасувати старі виправлення.

На основі документації Roblox: [правила чату](https://create.roblox.com/docs/chat/guidelines), [фільтрування тексту](https://create.roblox.com/docs/ui/text-filtering), [безпека](https://create.roblox.com/docs/scripting/security/security-tactics) та [зміна в травні 2027 року](https://devforum.roblox.com/t/4948433).

Це проєкт спільноти. Він не створений і не схвалений Roblox.

<a id="help"></a>

## Допомога

### Якщо кнопка не з'явилася

- Переконайся, що відкрита гра, а не лише початкова сторінка Studio.
- Дивися на вкладці **Plugins**, а не в **Manage Plugins**. У тому вікні лише плагіни з магазину Roblox.
- Перезапусти Studio після того, як відкриєш Chat Rule Checker.
- Досі немає? Завантаж [`ChatRuleChecker.rbxmx`](../../dist/ChatRuleChecker.rbxmx), натисни **Plugins Folder** на вкладці Plugins у Studio, поклади файл у цю папку та перезапусти Studio.

### Якщо написано, що програма не запущена

Знову відкрий Chat Rule Checker. Список оновиться сам. Якщо програма не запускається, можливо, ще відкрите старе вікно `sharp-luau`. Спершу закрий його.

### Якщо щось інше пішло не так

Відкрий **Help** у панелі, натисни **Copy details for help** і встав текст у [нове повідомлення](https://github.com/Berserker181/chat-rule-checker/issues). У ньому немає ні коду, ні імен із твоєї гри.

### Оновити, зупинити або видалити

- **Оновити:** завантаж і відкрий новішу версію. Вона замінить стару та оновить плагін.
- **Зупинити:** знову відкрий програму та натисни **Cancel**, а на Mac — **Stop**.
- **Видалити:** зупини програму, видали її та видали `ChatRuleChecker.rbxmx` з папки плагінів Studio.

## Для розробників

Як зібрати, перевірити та допомогти — на [англійській сторінці](../../README.md#for-developers) та в [CONTRIBUTING.md](../../CONTRIBUTING.md).

## Ліцензія

[Ліцензія MIT](../../LICENSE-MIT) або [ліцензія Apache 2.0](../../LICENSE-APACHE), на твій вибір (`MIT OR Apache-2.0`).
