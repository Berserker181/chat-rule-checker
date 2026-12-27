<p align="center">
  <img src="../logo.svg" width="140" alt="Chat Rule Checker">
</p>

<h1 align="center">Chat Rule Checker</h1>

<p align="center">
  Знаходить помилки, зламані скрипти, вразливий і прихований код та порушення правил чату у твоїй грі Roblox<br>
  і пояснює їх простою англійською. Просто в Roblox Studio і безкоштовно.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/checks-47-e2441b?style=for-the-badge" alt="47 checks">
  <img src="https://img.shields.io/badge/made%20with-Rust-b7410e?style=for-the-badge&amp;logo=rust" alt="Made with Rust">
  <img src="https://img.shields.io/badge/plugin-Luau-2563eb?style=for-the-badge&amp;logo=lua" alt="Plugin in Luau">
  <img src="https://img.shields.io/badge/license-MIT%20or%20Apache%202.0-16a34a?style=for-the-badge" alt="License: MIT or Apache 2.0">
</p>

<p align="center">
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest"><img src="https://img.shields.io/github/v/release/Berserker181/chat-rule-checker?style=flat&amp;label=version" alt="Newest version"></a>
  <a href="https://github.com/Berserker181/chat-rule-checker/actions/workflows/test.yml"><img src="https://github.com/Berserker181/chat-rule-checker/actions/workflows/test.yml/badge.svg?branch=main" alt="Automatic tests"></a>
  <img src="https://img.shields.io/badge/Windows-one%20download-0078d4?style=flat" alt="Windows: one download">
  <img src="https://img.shields.io/badge/price-free-16a34a?style=flat" alt="Free">
  <a href="https://github.com/Berserker181/chat-rule-checker/stargazers"><img src="https://img.shields.io/github/stars/Berserker181/chat-rule-checker?style=flat&amp;logo=github" alt="Stars on GitHub"></a>
  <a href="https://github.com/Berserker181/chat-rule-checker/commits/main"><img src="https://img.shields.io/github/last-commit/Berserker181/chat-rule-checker?style=flat" alt="Last update"></a>
</p>

<p align="center">
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe"><b>⬇ Завантажити для Windows</b></a><br>
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest">Що нового та всі файли</a>
</p>

<p align="center"><!-- languages -->
  <a href="../../README.md">English</a> · <a href="README.zh.md">中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.es.md">Español</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.de.md">Deutsch</a> · <a href="README.id.md">Bahasa Indonesia</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center"><img src="../pictures/hero.webp" width="100%" alt="Chat Rule Checker"></p>

<p align="center">
  <a href="#does">Що вміє</a> · <a href="#install">Встановлення</a> · <a href="../guide.md">Посібник (англійською)</a> · <a href="#how">Як це працює</a> · <a href="#next">Наступна версія</a> · <a href="#mac">Маєш Mac?</a> · <a href="#help">Допомога</a>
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
| **Тестові запуски** | помилки, які зупиняють скрипт під час перевірки, і гравці, які з'являються не там, падають або одразу гинуть |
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

</details>

<a id="install"></a>

## Встановлення

1. **Завантаж** [ChatRuleChecker.exe](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe) і відкрий його. Він сам додасть плагін до Roblox Studio.
2. **Натисни OK** у повідомленні. Програма й далі працюватиме у фоні, без вікна.
3. **Відкрий свою гру** в Studio. Якщо Studio вже була відкрита, спершу перезапусти її.
4. **Натисни Check game** на вкладці **Plugins**, потім **Check my game**. Якщо Studio запитає, чи можна плагіну підключитися до `localhost`, дозволь: це твій власний комп'ютер.

Windows може попередити, що не знає автора програми, бо вона не підписана. [Сторінка випуску](https://github.com/Berserker181/chat-rule-checker/releases/latest) показує, як переконатися, що твій файл справжній. Якщо в попередженні названо вірус або загрозу, не відкривай файл і [повідом нам](https://github.com/Berserker181/chat-rule-checker/issues).

**Уперше тут?** [Посібник (англійською)](../guide.md) крок за кроком проведе тебе через першу перевірку. Там є й поради для великих ігор, і приклади з кодом.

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
| **Швидкість** | 2 000 скриптів на 277 000 рядків приблизно за секунду |
| **Власний рушій Luau** | Читає та виконує Luau, мову скриптів Roblox. Деякі частини, як-от сортування та пошук за шаблоном, [відповідають відкритому коду Luau](../../sharp-luau/NOTICE) |
| **Безпечний Rust** | Жодного коду `unsafe`. Компілятор його не пропускає |
| **Тести** | 196 тестів плагіна в імітації Studio та 18 900 пошкоджених скриптів, від яких програма не має падати. Тести виконуються на Windows, Linux і Mac |

Рушій працює і без Studio. [`sharp-luau`](../../sharp-luau) знаходить помилки у файлах Luau та запускає їх із командного рядка:

<p align="center"><img src="../pictures/terminal.webp" width="760" alt="sharp-luau check, sharp-luau run"></p>

<a id="next"></a>

## Наступна версія

Зараз ми тестуємо наступну версію. **У завантаженні її ще немає.** За нею можна стежити в гілці [`better-plugin`](https://github.com/Berserker181/chat-rule-checker/tree/better-plugin).

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/next-causes-dark.webp"><img src="../pictures/next-causes-light.webp" width="100%" alt="Одна причина — один запис"></picture>
<h3>Одна причина — один запис</h3>
Якщо 20 скриптів викликають ту саму неправильну функцію, список каже про це один раз, із посиланням на кожне місце.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/next-gaps-dark.webp"><img src="../pictures/next-gaps-light.webp" width="100%" alt="Що не перевірено"></picture>
<h3>Що не перевірено</h3>
Програма повідомляє, куди вона не змогла зазирнути, щоб порожній список не обіцяв забагато.</td>
</tr>
</table>

- **Після зміни** перевіряються лише ті скрипти, на які вона може вплинути.
- **З минулої перевірки:** список каже, що з'явилося, що повернулося і що вже вирішено.
- **Більше знайдених помилок і менше хибних тривог,** бо програма обчислює значення та проходить кожним шляхом у коді.

Повний список — у розділі [«Що нового» (англійською)](https://github.com/Berserker181/chat-rule-checker/blob/better-plugin/CHANGELOG.md).

<a id="cant"></a>

## Чого він не вміє

- **Він не може обіцяти, що твою гру не видалять і не зламають.** Roblox не публікує, як працює його система виявлення.
- Він може щось пропустити. Кожна велика гра побудована по-своєму, і часом простежити дані не вдається. У двох наборах повних ігор, яких він ніколи не бачив, він з першого разу знайшов 27 із 62 навмисно доданих проблем і дав 21 хибну тривогу. Після навчання на них він знаходить 60 із 62, але твоя гра теж буде для нього новою, тож дещо він, імовірно, пропустить.
- Це не антивірус. Добре захований бекдор може прослизнути.
- Він не бачить коду, який завантажується під час гри, та інших місць тієї самої гри.
- Він може помилятися. Прочитай код, перш ніж змінювати його.
- Він змінює лише текст скриптів. Він нічого не переміщує, не перейменовує і не будує у твоїй грі.
- Після закриття Studio він уже не може скасувати старі виправлення.

На основі документації Roblox: [правила чату](https://create.roblox.com/docs/chat/guidelines), [фільтрування тексту](https://create.roblox.com/docs/ui/text-filtering), [безпека](https://create.roblox.com/docs/scripting/security/security-tactics) та [зміна в травні 2027 року](https://devforum.roblox.com/t/4948433).

Це проєкт спільноти. Він не створений і не схвалений Roblox.

<a id="help"></a>

## Допомога

### Якщо кнопка не з'явилася

- Переконайся, що відкрита гра, а не лише початкова сторінка Studio.
- Дивися на вкладці **Plugins**, а не в **Manage Plugins**. У тому вікні лише плагіни з магазину Roblox.
- Перезапусти Studio після того, як відкриєш `ChatRuleChecker.exe`.
- Досі немає? Завантаж [`ChatRuleChecker.rbxmx`](../../dist/ChatRuleChecker.rbxmx), натисни **Plugins Folder** на вкладці Plugins у Studio, поклади файл у цю папку та перезапусти Studio.

### Якщо написано, що програма не запущена

Знову відкрий `ChatRuleChecker.exe`. Список оновиться сам. Якщо програма не запускається, можливо, ще відкрите старе вікно `sharp-luau`. Спершу закрий його.

### Якщо щось інше пішло не так

Відкрий **Help** у панелі, натисни **Copy details for help** і встав текст у [нове повідомлення](https://github.com/Berserker181/chat-rule-checker/issues). У ньому немає ні коду, ні імен із твоєї гри.

### Оновити, зупинити або видалити

- **Оновити:** завантаж і відкрий новішу версію. Вона замінить стару та оновить плагін.
- **Зупинити:** знову відкрий програму та натисни **Cancel**.
- **Видалити:** зупини програму, видали її та видали `ChatRuleChecker.rbxmx` з папки плагінів Studio.

<a id="mac"></a>

### На Mac

Установи [Rust](https://rustup.rs), виконай `cargo build --release` у папці `sharp-luau` і запусти `target/release/sharp-luau`. Це теж додасть плагін до Studio. Не закривай вікно, поки користуєшся плагіном. Тести проходять і на Mac, але зі Studio його там ще ніхто не пробував.

## Для розробників

Як зібрати, перевірити та допомогти — на [англійській сторінці](../../README.md#for-developers) та в [CONTRIBUTING.md](../../CONTRIBUTING.md).

## Ліцензія

[Ліцензія MIT](../../LICENSE-MIT) або [ліцензія Apache 2.0](../../LICENSE-APACHE), на твій вибір (`MIT OR Apache-2.0`).
