<p align="center">
  <img src="../logo.svg" width="140" alt="Chat Rule Checker">
</p>

<h1 align="center">Chat Rule Checker</h1>

<p align="center">
  Findet Fehler, kaputte Skripte, hackbaren Code, versteckten Code und Probleme mit den Chat-Regeln in deinem Roblox-Spiel<br>
  und erklärt sie in einfachem Englisch. Direkt in Roblox Studio, und kostenlos.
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
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe"><b>⬇ Für Windows herunterladen</b></a> · <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-mac.zip"><b>Mac</b></a> · <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-linux.tar.gz"><b>Linux</b></a><br>
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest">Neuigkeiten und alle Dateien</a>
</p>

<p align="center"><!-- languages -->
  <a href="../../README.md">English</a> · <a href="README.zh.md">中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.es.md">Español</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a> · <a href="README.id.md">Bahasa Indonesia</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center"><img src="../pictures/hero.webp" width="100%" alt="Chat Rule Checker"></p>

<p align="center">
  <a href="#does">Was es kann</a> · <a href="#new">Neu</a> · <a href="#install">Installieren</a> · <a href="../guide.md">Anleitung (Englisch)</a> · <a href="#how">So funktioniert es</a> · <a href="#mac">Mac und Linux</a> · <a href="#help">Hilfe</a>
</p>

> Das Plugin und die Anleitung sind auf Englisch. Diese Seite ist eine Übersetzung der [englischen Seite](../../README.md).

Bei jedem Problem siehst du, wo es ist, warum es wichtig ist und was du tun kannst.

- **Es prüft das ganze Spiel** und verfolgt einen Wert von Skript zu Skript.
- **Es ändert nie etwas, ohne zu fragen.** Du siehst jede Korrektur vorher und kannst sie rückgängig machen.
- **Dein Code bleibt auf deinem Computer.** Das Programm nutzt keine KI.

<a id="does"></a>

## Was es kann

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/route-dark.webp"><img src="../pictures/route-light.webp" width="100%" alt="Findet, was Hacker ausnutzen können"></picture>
<h3>Findet, was Hacker ausnutzen können</h3>
Münzen, Schaden oder Preise, die der Spieler bestimmt, kostenlose Gegenstände und Remotes, mit denen jeder Dinge löschen kann. Du siehst den Weg vom Spieler bis zum Schaden, durch jedes Skript dazwischen.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/warning-dark.webp"><img src="../pictures/warning-light.webp" width="100%" alt="Warnt vor kostenlosen Modellen"></picture>
<h3>Warnt vor kostenlosen Modellen</h3>
Fügst du ein Modell mit verstecktem Code ein, erscheint sofort eine Warnung. Du kannst dir den Code ansehen, das Modell entfernen oder es behalten.</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/fix-dark.webp"><img src="../pictures/fix-light.webp" width="100%" alt="Zeigt die Korrektur, bevor sich etwas ändert"></picture>
<h3>Zeigt die Korrektur, bevor sich etwas ändert</h3>
Einfache Probleme haben einen Knopf <b>Fix it</b>. Für die anderen schreibt <b>Ask your AI</b> eine Frage, die du in jede KI einfügen kannst.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/filters-dark.webp"><img src="../pictures/filters-light.webp" width="100%" alt="Hält lange Listen übersichtlich"></picture>
<h3>Hält lange Listen übersichtlich</h3>
Suche, filtere und speichere deine Suchen. Die Liste aktualisiert sich von selbst, während du arbeitest, und Fehler aus deinen Testspielen kommen dazu.</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/causes-dark.webp"><img src="../pictures/causes-light.webp" width="100%" alt="Eine Ursache, ein Eintrag"></picture>
<h3>Eine Ursache, ein Eintrag</h3>
Rufen 20 Skripte dieselbe falsche Funktion auf, sagt die Liste das nur einmal, mit einem Link zu jeder Stelle.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/gaps-dark.webp"><img src="../pictures/gaps-light.webp" width="100%" alt="Was nicht geprüft wurde"></picture>
<h3>Was nicht geprüft wurde</h3>
Das Programm sagt dir, wo es nicht nachsehen konnte, damit eine leere Liste nicht zu viel verspricht.</td>
</tr>
</table>

<sub>Die Bilder zeigen das echte Fenster des Plugins mit einem kleinen Testspiel. Sie sind aus seinem Code gezeichnet, außerhalb von Studio.</sub>

### Alles, wonach es sucht

| Es findet | Zum Beispiel |
|---|---|
| **Chat-Regeln** | Spielertext, der ohne Filter gezeigt wird, fehlende oder zu kurze Ein-Minuten-Grenzen, das alte Chat-System, Admin-Werkzeuge, die Nachrichten senden können, und jedes Feld, in das Spieler tippen können |
| **Hackbarer Code** | Münzen, Schaden oder Preise, die der Spieler bestimmt, gefälschte Gegenstände, kostenlose Gegenstände, jeden treffen oder rauswerfen, alles löschen und bezahlte Gegenstände, die an der falschen Stelle vergeben werden |
| **Versteckter Code** | Skripte, die anderen Code laden (auch getarnt), Skripte, die sich selbst kopieren, aus dem Blick geschobener Code, absichtlich unlesbar gemachter Code und Skripte ohne Namen oder mit bekannten Virusnamen |
| **Kaputte Skripte** | Code, den Roblox nicht lesen kann, sodass nichts davon läuft, und Zeilen, die immer mit einem Fehler abbrechen, etwa wegen eines falsch geschriebenen Namens |
| **Fehler** | verlorener Fortschritt, wenn Speichern oder Laden scheitert oder ein Server schließt, Schleifen, die das Spiel einfrieren oder sich stapeln, Werte, die auf der falschen Seite geändert werden, und ein alter Textfilter, der nichts mehr zurückgibt |
| **Kaputte Verbindungen** | Funktionen, die es im aufgerufenen Modul nicht gibt, `.` und `:` verwechselt, Module, die ewig aufeinander warten, Remotes, denen niemand zuhört, und der doppelt gesendete Spieler |
| **Spawns und Werkzeuge** | Spawns, die blockiert oder lose sind, außerhalb der Welt liegen oder die niemand nutzen kann, Werkzeuge, die man nicht halten kann, und Skripte an einer Stelle, an der sie nie laufen |
| **Testspiele** | Fehler, die ein Skript beim Testen stoppen, und Spieler, die am falschen Ort erscheinen, fallen oder sofort sterben. Wenn du es einschaltest, auch was immer weiter wächst und wann das Spiel langsam war |
| **Änderungen 2027** | Chat-Code und Avatar-Code, der laut Roblox aufhört zu funktionieren |

<details>
<summary><b>Was die Kennzeichen bedeuten</b></summary>

| Kennzeichen | Bedeutung |
|---|---|
| **Fix this** | Sieht nach etwas aus, das Robloxs schriftliche Chat-Regeln nicht erlauben |
| **Hackable** | Ein Cheater könnte das wahrscheinlich ausnutzen |
| **Hidden code** | Code, der schwer zu sehen ist oder von woanders geladen wird, wie es Hintertüren oft tun |
| **Bug** | Macht wahrscheinlich dein Spiel kaputt oder kostet Spieler ihren Fortschritt |
| **Check this** | Könnte ein Problem sein. Du musst nachsehen |
| **February 2027** | Kann kaputtgehen, wenn Roblox am 18. Februar 2027 die R15-Avatare ändert |
| **May 2027** | Laut Roblox im neuen Chat-System nicht unterstützt |
| **Maybe** | Nur ein Hinweis. In öffentlichen Projekten lagen diese Prüfungen zu oft falsch |

</details>

<a id="new"></a>

## Neu in 2.3.0

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/breaks-dark.webp"><img src="../pictures/breaks-light.webp" width="100%" alt="Sieh, was eine Änderung kaputt machen würde"></picture>
<h3>Sieh, was eine Änderung kaputt machen würde</h3>
Die neue Seite <b>Project</b> zeigt, wo etwas benutzt wird. Probiere eine Änderung zuerst an einer Kopie aus und sieh, was scheitern würde. In deinem Spiel ändert sich nichts.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/hide-dark.webp"><img src="../pictures/hide-light.webp" width="100%" alt="Nur hier ausblenden"></picture>
<h3>Nur hier ausblenden</h3>
Blende eine Art von Problem in einem Ordner oder im ganzen Spiel aus. Ist etwas über Hacker oder versteckten Code ausgeblendet, sagt die Liste es trotzdem.</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/measured-dark.webp"><img src="../pictures/measured-light.webp" width="100%" alt="Misst deine Testspiele"></picture>
<h3>Misst deine Testspiele</h3>
Wenn du es einschaltest, sagt das Fenster nach einem Testspiel, was immer weiter wächst, was übrig bleibt und wann das Spiel langsam war.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/tidy-dark.webp"><img src="../pictures/tidy-light.webp" width="100%" alt="Zeigt, was du aufräumen kannst"></picture>
<h3>Zeigt, was du aufräumen kannst</h3>
Wenn du es einschaltest, siehst du auch Code, den niemand benutzt oder der sich einfacher schreiben lässt. Probleme stehen weiterhin zuerst.</td>
</tr>
</table>

- **Auch für Mac und Linux:** Für beide gibt es einen Download.
- **Ein neuer Name in allen Skripten auf einmal,** wenn du es einschaltest. Du siehst vorher jede Stelle und kannst alles in einem Schritt rückgängig machen.
- **Eigene Regeln für ein Spiel,** etwa "jedes Modul in diesem Ordner hat eine Funktion Start". [Diese Seite (Englisch)](../rules.md) hat acht Beispiele.
- **Weniger Fehlalarme,** nach einem Blick auf Hunderte öffentliche Projekte, und schnellere Prüfungen.

Die ganze Liste steht in den [Neuigkeiten (Englisch)](https://github.com/Berserker181/chat-rule-checker/blob/main/CHANGELOG.md).

<a id="install"></a>

## Installieren

1. **Lade** es für [Windows](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe), [Mac](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-mac.zip) oder [Linux](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-linux.tar.gz) herunter und öffne es. Es bringt das Plugin für dich in Roblox Studio. Am [Mac](#mac) und unter [Linux](#linux) sind ein paar Schritte mehr nötig.
2. **Klicke in der Meldung auf OK,** am Mac auf **Keep running**. Das Programm läuft im Hintergrund weiter, ohne Fenster.
3. **Öffne dein Spiel** in Studio. War Studio schon offen, starte es vorher neu.
4. **Klicke auf Check game** im Tab **Plugins** und dann auf **Check my game**. Fragt Studio, ob sich das Plugin mit `localhost` verbinden darf, erlaube es: Das ist dein eigener Computer.

Windows warnt vielleicht, dass es nicht weiß, wer das Programm gemacht hat, denn es ist nicht signiert. [Die Seite der Version](https://github.com/Berserker181/chat-rule-checker/releases/latest) zeigt, wie du prüfst, ob deine Datei die echte ist. Nennt eine Warnung einen Virus oder eine Bedrohung, öffne die Datei nicht und [sag uns Bescheid](https://github.com/Berserker181/chat-rule-checker/issues).

**Neu hier?** [Die Anleitung (Englisch)](../guide.md) führt dich Schritt für Schritt durch deine erste Prüfung. Sie hat auch Tipps für große Spiele und Beispiele mit Code.

<a id="mac"></a>

### Am Mac

1. **Entpacke** ChatRuleChecker-mac.zip und öffne die App darin. Beim ersten Mal sagt dein Mac, dass er die App nicht prüfen kann, weil wir nicht für Apples Signatur bezahlen. Klicke auf **Fertig** (Done).
2. **Öffne Systemeinstellungen > Datenschutz & Sicherheit** (System Settings > Privacy & Security), scrolle nach unten und klicke auf **Dennoch öffnen** (Open Anyway).
3. **Erlaube den Zugriff auf deinen Ordner Dokumente,** denn dort hat Studio seine Plugins. Klicke dann auf **Keep running**.

Die App ist für beide Arten von Mac gebaut. Ausprobiert wurde sie bisher nur auf einem Mac mit Intel-Chip, nicht auf einem mit Apple-Chip, und noch nie mit dem echten Studio. Geht sie bei dir nicht, [sag uns bitte Bescheid](https://github.com/Berserker181/chat-rule-checker/issues).

<a id="linux"></a>

### Unter Linux

Du brauchst Roblox Studio in [Vinegar](https://vinegarhq.org). Entpacke ChatRuleChecker-linux.tar.gz und starte `./ChatRuleChecker` in einem Terminal. Lass das Terminal offen, solange du das Plugin nutzt, und drücke zum Beenden Strg+C. Auch diesen Download haben wir noch nicht mit dem echten Studio ausprobiert.

<a id="how"></a>

## So funktioniert es

In einem großen Spiel steckt der Fehler oft in einem anderen Skript als der Schaden. Für sich gelesen sieht jedes Skript richtig aus. Deshalb lernt das Programm zuerst, wie alle deine Skripte verbunden sind, und verfolgt dann, was Spieler senden, bis etwas Schlimmes passiert.

<p align="center"><img src="../checker-trace.svg" alt="ShopRemote, ShopService, Wallet"></p>

Es versteht viele Arten, ein Spiel zu bauen: Module und Klassen, Klassen, die andere erweitern, Signale, Aktionstabellen, Knit, Befehle, Stores mit Reducern und Middleware, Tags, Komponenten, Attribute, Wertobjekte, Warteschlangen und geteilte Tabellen. Kommen mehrere Probleme aus derselben Funktion, sagt es dir, wo sie zusammentreffen, sodass eine Korrektur alle lösen kann.

### Was wir gebaut haben

Das Plugin ist der Teil, den du siehst. Die Prüfung macht unser eigenes Programm, geschrieben in Rust.

<p align="center"><img src="../checker-map.svg" alt="Roblox Studio, Rust"></p>

| Was | In Zahlen und Fakten |
|---|---|
| **Tempo** | 1.833 Skripte mit 285.000 Zeilen in 1,2 Sekunden, und nach einer Änderung noch einmal in 0,04 Sekunden. [Wie wir gemessen haben, und der Vergleich mit anderen Tools (auf Englisch)](../benchmarks.md) |
| **Unsere eigene Luau-Engine** | Sie liest Luau, die Sprache der Roblox-Skripte, und führt es aus. Ein paar Teile, etwa Sortieren und Mustersuche, [folgen Luaus offenem Quellcode](../../sharp-luau/NOTICE) |
| **Sicheres Rust** | Kein `unsafe`-Code. Der Compiler lehnt ihn ab |
| **Tests** | 346 Tests des Plugins in einem simulierten Studio und 18.900 beschädigte Skripte, die das Programm nicht zum Absturz bringen dürfen. Die Tests laufen unter Windows, Linux und Mac |

Die Engine funktioniert auch ohne Studio. [`sharp-luau`](../../sharp-luau) findet Fehler in Luau-Dateien und führt sie in der Kommandozeile aus:

<p align="center"><img src="../pictures/terminal.webp" width="760" alt="sharp-luau check, sharp-luau run"></p>

<a id="cant"></a>

## Was es nicht kann

- **Es kann nicht versprechen, dass dein Spiel nicht gesperrt oder gehackt wird.** Roblox veröffentlicht nicht, wie seine Erkennung funktioniert.
- Es kann Dinge übersehen. Jedes große Spiel ist anders gebaut, und manchmal kann es den Daten nicht folgen. In 14 erfundenen Spielen, die wir für Tests unter Verschluss halten, findet es 39 von 48 absichtlich eingebauten Problemen, und 3 seiner 42 Meldungen sind Fehlalarme. Echte Spiele sind komplizierter: In öffentlichen Projekten, die wir vorher nie angesehen hatten, waren etwa 7 von 10 Warnungen richtig.
- Es ist kein Virenscanner. Eine gut versteckte Hintertür kann durchrutschen.
- Es sieht keinen Code, der erst im laufenden Spiel geladen wird, und keine anderen Orte desselben Spiels.
- Es kann sich irren. Lies den Code, bevor du ihn änderst.
- Es ändert nur den Text von Skripten, und einen Namen, wenn du einen neuen willst. Es verschiebt und baut nichts in deinem Spiel.
- Nachdem du Studio geschlossen hast, kann es ältere Korrekturen nicht mehr rückgängig machen.

Grundlage ist Robloxs eigene Dokumentation: [Chat-Regeln](https://create.roblox.com/docs/chat/guidelines), [Textfilter](https://create.roblox.com/docs/ui/text-filtering), [Sicherheit](https://create.roblox.com/docs/scripting/security/security-tactics) und [die Änderung im Mai 2027](https://devforum.roblox.com/t/4948433).

Das ist ein Projekt aus der Community. Es ist nicht von Roblox gemacht oder genehmigt.

<a id="help"></a>

## Hilfe

### Wenn der Knopf nicht erscheint

- Achte darauf, dass ein Spiel offen ist, nicht nur Studios Startseite.
- Sieh im Tab **Plugins** nach, nicht unter **Manage Plugins**. Dieses Fenster zeigt nur Plugins aus Robloxs Shop.
- Starte Studio neu, nachdem du Chat Rule Checker geöffnet hast.
- Immer noch nichts? Lade [`ChatRuleChecker.rbxmx`](../../dist/ChatRuleChecker.rbxmx) herunter, klicke in Studios Tab Plugins auf **Plugins Folder**, lege die Datei in diesen Ordner und starte Studio neu.

### Wenn es sagt, dass das Programm nicht läuft

Öffne Chat Rule Checker noch einmal. Die Liste aktualisiert sich dann von selbst. Startet es nicht, ist vielleicht noch ein altes `sharp-luau`-Fenster offen. Schließe das zuerst.

### Wenn etwas anderes nicht klappt

Öffne **Help** im Fenster des Plugins, klicke auf **Copy details for help** und füge den Text in [eine neue Meldung](https://github.com/Berserker181/chat-rule-checker/issues) ein. Er enthält keinen Code und keine Namen aus deinem Spiel.

### Aktualisieren, beenden oder entfernen

- **Aktualisieren:** Lade die neuere Version herunter und öffne sie. Sie löst die alte ab und aktualisiert das Plugin.
- **Beenden:** Öffne das Programm noch einmal und klicke auf **Cancel**, am Mac auf **Stop**.
- **Entfernen:** Beende und lösche es, und lösche `ChatRuleChecker.rbxmx` aus Studios Plugin-Ordner.

## Für Entwickler

Wie man es baut, testet und mithilft, steht auf der [englischen Seite](../../README.md#for-developers) und in [CONTRIBUTING.md](../../CONTRIBUTING.md).

## Lizenz

[MIT-Lizenz](../../LICENSE-MIT) oder [Apache-Lizenz 2.0](../../LICENSE-APACHE), wie du möchtest (`MIT OR Apache-2.0`).
