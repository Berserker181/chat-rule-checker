<p align="center">
  <img src="../logo.svg" width="140" alt="Chat Rule Checker">
</p>

<h1 align="center">Chat Rule Checker</h1>

<p align="center">
  Находит ошибки, сломанные скрипты, уязвимый и скрытый код и нарушения правил чата в твоей игре Roblox<br>
  и объясняет их на простом английском. Прямо в Roblox Studio и бесплатно.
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
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe"><b>⬇ Скачать для Windows</b></a><br>
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest">Что нового и все файлы</a>
</p>

<p align="center"><!-- languages -->
  <a href="../../README.md">English</a> · <a href="README.zh.md">中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.es.md">Español</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.uk.md">Українська</a> · <a href="README.de.md">Deutsch</a> · <a href="README.id.md">Bahasa Indonesia</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center"><img src="../pictures/hero.webp" width="100%" alt="Chat Rule Checker"></p>

<p align="center">
  <a href="#does">Что умеет</a> · <a href="#install">Установка</a> · <a href="../guide.md">Руководство (на английском)</a> · <a href="#how">Как это работает</a> · <a href="#next">Следующая версия</a> · <a href="#mac">У тебя Mac?</a> · <a href="#help">Помощь</a>
</p>

> Плагин и руководство на английском языке. Эта страница — перевод [английской страницы](../../README.md).

Для каждой проблемы видно, где она, почему это важно и что делать.

- **Проверяет всю игру** и прослеживает значение от скрипта к скрипту.
- **Ничего не меняет без спроса.** Сначала ты видишь каждое исправление, и его можно отменить.
- **Код остаётся на твоём компьютере.** Программа не использует ИИ.

<a id="does"></a>

## Что умеет

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/route-dark.webp"><img src="../pictures/route-light.webp" width="100%" alt="Находит то, чем могут воспользоваться хакеры"></picture>
<h3>Находит то, чем могут воспользоваться хакеры</h3>
Монеты, урон или цены, которые определяет игрок, бесплатные предметы и remote, через которые кто угодно может что-то удалить. Ты видишь путь от игрока до места, где наносится вред, через все скрипты по дороге.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/warning-dark.webp"><img src="../pictures/warning-light.webp" width="100%" alt="Предупреждает о бесплатных моделях"></picture>
<h3>Предупреждает о бесплатных моделях</h3>
Когда ты добавляешь модель со скрытым кодом, сразу появляется предупреждение. Можно посмотреть код, удалить модель или оставить её.</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/fix-dark.webp"><img src="../pictures/fix-light.webp" width="100%" alt="Показывает исправление до того, как что-то изменить"></picture>
<h3>Показывает исправление до того, как что-то изменить</h3>
У простых проблем есть кнопка <b>Fix it</b>. Для остальных <b>Ask your AI</b> пишет вопрос, который можно вставить в любой ИИ.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/filters-dark.webp"><img src="../pictures/filters-light.webp" width="100%" alt="С длинным списком легко работать"></picture>
<h3>С длинным списком легко работать</h3>
Ищи, фильтруй и сохраняй поиски. Список сам обновляется, пока ты работаешь, и в него попадают ошибки из твоих тестовых запусков.</td>
</tr>
</table>

<sub>На картинках настоящая панель плагина с небольшой тестовой игрой. Они нарисованы по его коду, вне Studio.</sub>

### Всё, что он ищет

| Что находит | Например |
|---|---|
| **Правила чата** | текст игроков без фильтра, отсутствующие или слишком короткие ограничения в одну минуту, старая система чата, инструменты администратора, которые могут отправлять сообщения, и каждое поле, где игроки могут печатать |
| **Уязвимый код** | монеты, урон или цены, которые определяет игрок, поддельные предметы, бесплатные предметы, возможность ударить или выгнать кого угодно, удалить что угодно, и платные предметы, выданные не в том месте |
| **Скрытый код** | скрипты, которые загружают другой код (даже замаскированный), скрипты, которые копируют себя, код, сдвинутый за пределы видимости, запутанный код и скрипты без имени или с именами известных вирусов |
| **Сломанные скрипты** | код, который Roblox не может прочитать, поэтому он совсем не работает, и строки, которые всегда останавливаются с ошибкой, например из-за опечатки в имени |
| **Ошибки** | прогресс, который теряется при сбое сохранения или загрузки или при закрытии сервера, циклы, которые подвешивают игру или накапливаются, показатели, изменённые не на той стороне, и старый фильтр текста, который теперь ничего не возвращает |
| **Сломанные связи** | функции, которых нет в вызываемом модуле, перепутанные `.` и `:`, модули, которые вечно ждут друг друга, remote, которые никто не слушает, и игрок, переданный дважды |
| **Точки появления и инструменты** | точки появления, которые перекрыты, не закреплены, находятся за пределами мира или никому не доступны, инструменты, которые нельзя держать, и скрипты там, где они никогда не запускаются |
| **Тестовые запуски** | ошибки, которые останавливают скрипт во время проверки, и игроки, которые появляются не там, падают или сразу погибают |
| **Изменения 2027 года** | код чата и аватаров, который, по словам Roblox, перестанет работать |

<details>
<summary><b>Что значат метки</b></summary>

| Метка | Значение |
|---|---|
| **Fix this** | Похоже на то, что запрещают письменные правила чата Roblox |
| **Hackable** | Читер, скорее всего, сможет этим воспользоваться |
| **Hidden code** | Код, который трудно увидеть или который загружается из другого места. Так часто делают бэкдоры |
| **Bug** | Скорее всего, сломает игру или лишит игроков прогресса |
| **Check this** | Возможно, это проблема. Нужно посмотреть самому |
| **February 2027** | Может сломаться, когда Roblox изменит аватары R15 18 февраля 2027 года |
| **May 2027** | Roblox указывает, что это не поддерживается в новой системе чата |

</details>

<a id="install"></a>

## Установка

1. **Скачай** [ChatRuleChecker.exe](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe) и открой его. Он сам добавит плагин в Roblox Studio.
2. **Нажми OK** в сообщении. Программа продолжит работать в фоне, без окна.
3. **Открой свою игру** в Studio. Если Studio уже была открыта, сначала перезапусти её.
4. **Нажми Check game** на вкладке **Plugins**, затем **Check my game**. Если Studio спросит, можно ли плагину подключиться к `localhost`, разреши: это твой собственный компьютер.

Windows может предупредить, что не знает автора программы, потому что она не подписана. [Страница выпуска](https://github.com/Berserker181/chat-rule-checker/releases/latest) показывает, как убедиться, что твой файл настоящий. Если в предупреждении назван вирус или угроза, не открывай файл и [сообщи нам](https://github.com/Berserker181/chat-rule-checker/issues).

**Впервые здесь?** [Руководство (на английском)](../guide.md) шаг за шагом проведёт тебя через первую проверку. Там есть и советы для больших игр, и примеры с кодом.

<a id="how"></a>

## Как это работает

В большой игре ошибка часто находится не в том скрипте, где наносится вред. Если читать скрипты по одному, каждый выглядит правильно. Поэтому программа сначала узнаёт, как связаны все твои скрипты, а потом прослеживает то, что отправляют игроки, пока не случится что-то плохое.

<p align="center"><img src="../checker-trace.svg" alt="ShopRemote, ShopService, Wallet"></p>

Она понимает много способов строить игру: модули и классы, классы, расширяющие другие классы, сигналы, таблицы действий, Knit, команды, хранилища с reducer и middleware, теги, компоненты, атрибуты, объекты-значения, очереди и общие таблицы. Когда несколько проблем идут от одной функции, она показывает, где они сходятся, так что одно исправление может решить их все.

### Что мы сделали

Плагин — это та часть, которую ты видишь. Проверкой занимается наша собственная программа, написанная на Rust.

<p align="center"><img src="../checker-map.svg" alt="Roblox Studio, Rust"></p>

| Что | В цифрах и фактах |
|---|---|
| **Скорость** | 2 000 скриптов на 277 000 строк примерно за секунду |
| **Собственный движок Luau** | Читает и выполняет Luau, язык скриптов Roblox. Некоторые части, например сортировка и поиск по шаблону, [следуют открытому коду Luau](../../sharp-luau/NOTICE) |
| **Безопасный Rust** | Никакого кода `unsafe`. Компилятор его не пропускает |
| **Тесты** | 196 тестов плагина в имитации Studio и 18 900 повреждённых скриптов, от которых программа не должна падать. Тесты выполняются на Windows, Linux и Mac |

Движок работает и без Studio. [`sharp-luau`](../../sharp-luau) находит ошибки в файлах Luau и запускает их из командной строки:

<p align="center"><img src="../pictures/terminal.webp" width="760" alt="sharp-luau check, sharp-luau run"></p>

<a id="next"></a>

## Следующая версия

Сейчас мы тестируем следующую версию. **В загрузке её пока нет.** За ней можно следить в ветке [`better-plugin`](https://github.com/Berserker181/chat-rule-checker/tree/better-plugin).

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/next-causes-dark.webp"><img src="../pictures/next-causes-light.webp" width="100%" alt="Одна причина — одна запись"></picture>
<h3>Одна причина — одна запись</h3>
Если 20 скриптов вызывают одну и ту же неверную функцию, список говорит об этом один раз, со ссылкой на каждое место.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/next-gaps-dark.webp"><img src="../pictures/next-gaps-light.webp" width="100%" alt="Что не проверено"></picture>
<h3>Что не проверено</h3>
Программа сообщает, куда она не смогла заглянуть, чтобы пустой список не обещал слишком много.</td>
</tr>
</table>

- **После правки** проверяются только те скрипты, на которые она может повлиять.
- **С прошлой проверки:** список говорит, что появилось, что вернулось и что ты решил.
- **Больше найденных ошибок и меньше ложных тревог,** потому что программа вычисляет значения и проходит по каждому пути в коде.

Полный список — в разделе [«Что нового» (на английском)](https://github.com/Berserker181/chat-rule-checker/blob/better-plugin/CHANGELOG.md).

<a id="cant"></a>

## Чего он не умеет

- **Он не может обещать, что твою игру не удалят и не взломают.** Roblox не публикует, как работает его система обнаружения.
- Он может что-то пропустить. Каждая большая игра устроена по-своему, и иногда проследить данные не удаётся. В двух наборах полных игр, которых он никогда не видел, он с первого раза нашёл 27 из 62 намеренно добавленных проблем и дал 21 ложную тревогу. После обучения на них он находит 60 из 62, но твоя игра тоже будет для него новой, так что кое-что он, вероятно, пропустит.
- Это не антивирус. Хорошо спрятанный бэкдор может проскочить.
- Он не видит код, который загружается во время игры, и другие места той же игры.
- Он может ошибаться. Прочитай код, прежде чем менять его.
- Он меняет только текст скриптов. Он ничего не перемещает, не переименовывает и не строит в твоей игре.
- После закрытия Studio он уже не может отменить старые исправления.

Основано на документации Roblox: [правила чата](https://create.roblox.com/docs/chat/guidelines), [фильтрация текста](https://create.roblox.com/docs/ui/text-filtering), [безопасность](https://create.roblox.com/docs/scripting/security/security-tactics) и [изменение в мае 2027 года](https://devforum.roblox.com/t/4948433).

Это проект сообщества. Он не создан и не одобрен Roblox.

<a id="help"></a>

## Помощь

### Если кнопка не появилась

- Убедись, что открыта игра, а не только начальная страница Studio.
- Смотри на вкладке **Plugins**, а не в **Manage Plugins**. В том окне только плагины из магазина Roblox.
- Перезапусти Studio после того, как откроешь `ChatRuleChecker.exe`.
- Всё ещё нет? Скачай [`ChatRuleChecker.rbxmx`](../../dist/ChatRuleChecker.rbxmx), нажми **Plugins Folder** на вкладке Plugins в Studio, положи файл в эту папку и перезапусти Studio.

### Если написано, что программа не запущена

Снова открой `ChatRuleChecker.exe`. Список обновится сам. Если программа не запускается, возможно, ещё открыто старое окно `sharp-luau`. Сначала закрой его.

### Если что-то ещё пошло не так

Открой **Help** в панели, нажми **Copy details for help** и вставь текст в [новое сообщение](https://github.com/Berserker181/chat-rule-checker/issues). В нём нет ни кода, ни имён из твоей игры.

### Обновить, остановить или удалить

- **Обновить:** скачай и открой новую версию. Она заменит старую и обновит плагин.
- **Остановить:** снова открой программу и нажми **Cancel**.
- **Удалить:** останови программу, удали её и удали `ChatRuleChecker.rbxmx` из папки плагинов Studio.

<a id="mac"></a>

### На Mac

Установи [Rust](https://rustup.rs), выполни `cargo build --release` в папке `sharp-luau` и запусти `target/release/sharp-luau`. Это тоже добавит плагин в Studio. Не закрывай окно, пока пользуешься плагином. Тесты проходят и на Mac, но со Studio его там ещё никто не пробовал.

## Для разработчиков

Как собрать, проверить и помочь — на [английской странице](../../README.md#for-developers) и в [CONTRIBUTING.md](../../CONTRIBUTING.md).

## Лицензия

[Лицензия MIT](../../LICENSE-MIT) или [лицензия Apache 2.0](../../LICENSE-APACHE), на твой выбор (`MIT OR Apache-2.0`).
