<p align="center">
  <img src="../logo.svg" width="140" alt="Chat Rule Checker">
</p>

<h1 align="center">Chat Rule Checker</h1>

<p align="center">
  Trouve les bugs, les scripts cassés, le code piratable, le code caché et les problèmes de règles du chat dans ton jeu Roblox,<br>
  et les explique en anglais simple. Directement dans Roblox Studio, et gratuitement.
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
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe"><b>⬇ Télécharger pour Windows</b></a><br>
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest">Nouveautés et tous les fichiers</a>
</p>

<p align="center"><!-- languages -->
  <a href="../../README.md">English</a> · <a href="README.zh.md">中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a> · <a href="README.de.md">Deutsch</a> · <a href="README.id.md">Bahasa Indonesia</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center"><img src="../pictures/hero.webp" width="100%" alt="Chat Rule Checker"></p>

<p align="center">
  <a href="#does">Ce qu'il fait</a> · <a href="#install">Installer</a> · <a href="../guide.md">Guide (en anglais)</a> · <a href="#how">Comment ça marche</a> · <a href="#next">Prochaine version</a> · <a href="#mac">Sur Mac ?</a> · <a href="#help">Aide</a>
</p>

> Le plugin et le guide sont en anglais. Cette page est une traduction de [la page en anglais](../../README.md).

Pour chaque problème, tu vois où il est, pourquoi il compte et quoi faire.

- **Il vérifie tout le jeu** et suit une valeur d'un script à l'autre.
- **Il ne change jamais rien sans demander.** Tu vois d'abord chaque correction, et tu peux l'annuler.
- **Ton code reste sur ton ordinateur.** Le programme n'utilise pas d'IA.

<a id="does"></a>

## Ce qu'il fait

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/route-dark.webp"><img src="../pictures/route-light.webp" width="100%" alt="Trouve ce qu'un pirate peut exploiter"></picture>
<h3>Trouve ce qu'un pirate peut exploiter</h3>
Des pièces, des dégâts ou des prix décidés par le joueur, des objets gratuits, et des remotes qui laissent n'importe qui supprimer des choses. Tu vois le chemin du joueur jusqu'aux dégâts, à travers chaque script.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/warning-dark.webp"><img src="../pictures/warning-light.webp" width="100%" alt="Prévient pour les modèles gratuits"></picture>
<h3>Prévient pour les modèles gratuits</h3>
Quand tu ajoutes un modèle avec du code caché, un avertissement apparaît tout de suite. Tu peux regarder le code, retirer le modèle ou le garder.</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/fix-dark.webp"><img src="../pictures/fix-light.webp" width="100%" alt="Montre la correction avant de changer quoi que ce soit"></picture>
<h3>Montre la correction avant de changer quoi que ce soit</h3>
Les problèmes simples ont un bouton <b>Fix it</b>. Pour les autres, <b>Ask your AI</b> écrit une question que tu peux coller dans n'importe quelle IA.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/filters-dark.webp"><img src="../pictures/filters-light.webp" width="100%" alt="Garde une longue liste facile à utiliser"></picture>
<h3>Garde une longue liste facile à utiliser</h3>
Cherche, filtre et enregistre tes recherches. La liste se met à jour toute seule pendant que tu travailles, et les erreurs de tes tests de jeu s'y ajoutent.</td>
</tr>
</table>

<sub>Les images montrent le vrai panneau du plugin avec un petit jeu de test. Elles sont dessinées à partir de son code, en dehors de Studio.</sub>

### Tout ce qu'il cherche

| Il trouve | Par exemple |
|---|---|
| **Règles du chat** | du texte de joueurs affiché sans filtre, des limites d'une minute absentes ou trop courtes, l'ancien système de chat, des outils d'admin qui peuvent envoyer des messages, et chaque zone où les joueurs peuvent écrire |
| **Code piratable** | des pièces, des dégâts ou des prix décidés par le joueur, de faux objets, des objets gratuits, frapper ou expulser n'importe qui, supprimer n'importe quoi, et des objets payants donnés au mauvais endroit |
| **Code caché** | des scripts qui chargent un autre code (même déguisé), des scripts qui se copient eux-mêmes, du code poussé hors de vue, du code brouillé, et des scripts au nom vide ou au nom de virus connus |
| **Scripts cassés** | du code que Roblox ne peut pas lire, donc rien n'y tourne, et des lignes qui s'arrêtent toujours sur une erreur, comme un nom mal écrit |
| **Bugs** | une progression perdue quand la sauvegarde ou le chargement échoue ou qu'un serveur ferme, des boucles qui figent le jeu ou s'accumulent, des stats changées du mauvais côté, et un ancien filtre de texte qui ne renvoie plus rien |
| **Connexions cassées** | des fonctions qui n'existent pas dans le module d'où elles sont appelées, `.` et `:` confondus, des modules qui s'attendent pour toujours, des remotes que personne n'écoute, et le joueur envoyé deux fois |
| **Spawns et outils** | des spawns bloqués, non fixés, hors du monde ou que personne ne peut utiliser, des outils qu'on ne peut pas tenir, et des scripts à un endroit où ils ne tournent jamais |
| **Tests de jeu** | des erreurs qui arrêtent un script pendant que tu testes, et des joueurs qui apparaissent au mauvais endroit, tombent ou meurent tout de suite |
| **Changements de 2027** | du code de chat et d'avatars qui, selon Roblox, cessera de fonctionner |

<details>
<summary><b>Ce que veulent dire les étiquettes</b></summary>

| Étiquette | Signification |
|---|---|
| **Fix this** | Ressemble à quelque chose que les règles écrites du chat de Roblox n'autorisent pas |
| **Hackable** | Un tricheur pourrait sans doute en abuser |
| **Hidden code** | Du code difficile à voir ou chargé depuis ailleurs, comme le font souvent les portes dérobées |
| **Bug** | Risque de casser ton jeu ou de faire perdre leur progression aux joueurs |
| **Check this** | Peut-être un problème. Il faut que tu regardes |
| **February 2027** | Peut casser quand Roblox changera les avatars R15 le 18 février 2027 |
| **May 2027** | Roblox l'indique comme non pris en charge dans le nouveau système de chat |

</details>

<a id="install"></a>

## Installer

1. **Télécharge** [ChatRuleChecker.exe](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe) et ouvre-le. Il met le plugin dans Roblox Studio pour toi.
2. **Clique sur OK** dans le message. Le programme continue de tourner en arrière-plan, sans fenêtre.
3. **Ouvre ton jeu** dans Studio. Si Studio était déjà ouvert, redémarre-le d'abord.
4. **Clique sur Check game** dans l'onglet **Plugins**, puis sur **Check my game**. Si Studio demande si le plugin peut se connecter à `localhost`, accepte : c'est ton propre ordinateur.

Windows peut prévenir qu'il ne sait pas qui a fait le programme, car il n'est pas signé. [La page de la version](https://github.com/Berserker181/chat-rule-checker/releases/latest) montre comment vérifier que ton fichier est le vrai. Si un avertissement nomme un virus ou une menace, n'ouvre pas le fichier et [dis-le-nous](https://github.com/Berserker181/chat-rule-checker/issues).

**C'est ta première fois ?** [Le guide (en anglais)](../guide.md) te montre ta première vérification pas à pas. Il contient aussi des conseils pour les gros jeux et des exemples de code.

<a id="how"></a>

## Comment ça marche

Dans un gros jeu, l'erreur est souvent dans un autre script que celui qui cause les dégâts. Chaque script a l'air correct quand on le lit seul. Le programme apprend donc d'abord comment tous tes scripts sont reliés, puis suit ce que les joueurs envoient jusqu'à ce que quelque chose de grave arrive.

<p align="center"><img src="../checker-trace.svg" alt="ShopRemote, ShopService, Wallet"></p>

Il comprend de nombreuses façons de construire un jeu : modules et classes, classes qui en étendent d'autres, signaux, tables d'actions, Knit, commandes, stores avec reducers et middleware, tags, composants, attributs, objets de valeur, files d'attente et tables partagées. Quand plusieurs problèmes viennent de la même fonction, il te dit où ils se rejoignent, pour qu'une seule correction puisse tous les résoudre.

### Ce que nous avons construit

Le plugin est la partie que tu vois. La vérification est faite par notre propre programme, écrit en Rust.

<p align="center"><img src="../checker-map.svg" alt="Roblox Studio, Rust"></p>

| Quoi | En chiffres et en faits |
|---|---|
| **Vitesse** | 2 000 scripts avec 277 000 lignes en environ une seconde |
| **Notre propre moteur Luau** | Il lit et exécute Luau, le langage des scripts Roblox. Quelques parties, comme le tri et la recherche de motifs, [suivent le code ouvert de Luau](../../sharp-luau/NOTICE) |
| **Rust sûr** | Aucun code `unsafe`. Le compilateur le refuse |
| **Tests** | 196 tests du plugin dans un Studio simulé, et 18 900 scripts abîmés qui ne doivent pas faire planter le programme. Les tests tournent sur Windows, Linux et Mac |

Le moteur marche aussi sans Studio. [`sharp-luau`](../../sharp-luau) trouve les erreurs dans des fichiers Luau et les exécute en ligne de commande :

<p align="center"><img src="../pictures/terminal.webp" width="760" alt="sharp-luau check, sharp-luau run"></p>

<a id="next"></a>

## Prochaine version

Nous testons la prochaine version en ce moment. **Elle n'est pas encore dans le téléchargement.** Tu peux la suivre dans la branche [`better-plugin`](https://github.com/Berserker181/chat-rule-checker/tree/better-plugin).

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/next-causes-dark.webp"><img src="../pictures/next-causes-light.webp" width="100%" alt="Une cause, une entrée"></picture>
<h3>Une cause, une entrée</h3>
Si 20 scripts appellent la même mauvaise fonction, la liste le dit une seule fois, avec un lien vers chaque endroit.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/next-gaps-dark.webp"><img src="../pictures/next-gaps-light.webp" width="100%" alt="Ce qui n'a pas été vérifié"></picture>
<h3>Ce qui n'a pas été vérifié</h3>
Le programme te dit où il n'a pas pu regarder, pour qu'une liste vide ne promette pas trop.</td>
</tr>
</table>

- **Après une modification,** il vérifie seulement les scripts qu'elle peut toucher.
- **Depuis ta dernière vérification :** la liste dit ce qui est nouveau, ce qui est revenu et ce que tu as résolu.
- **Plus d'erreurs trouvées et moins de fausses alertes,** car il calcule des valeurs et suit chaque chemin du code.

La liste complète est dans [les nouveautés (en anglais)](https://github.com/Berserker181/chat-rule-checker/blob/better-plugin/CHANGELOG.md).

<a id="cant"></a>

## Ce qu'il ne peut pas faire

- **Il ne peut pas promettre que ton jeu ne sera pas retiré ou piraté.** Roblox ne publie pas le fonctionnement de sa détection.
- Il peut rater des choses. Chaque gros jeu est construit autrement, et il ne peut pas toujours suivre les données. Sur deux séries de jeux complets qu'il n'avait jamais vus, il a trouvé du premier coup 27 problèmes placés exprès sur 62, avec 21 fausses alertes. Après avoir appris d'eux, il en trouve 60 sur 62, mais ton jeu sera nouveau pour lui aussi : attends-toi à ce qu'il en rate.
- Ce n'est pas un antivirus. Une porte dérobée bien cachée peut lui échapper.
- Il ne voit pas le code qui se charge pendant que le jeu tourne, ni les autres lieux du même jeu.
- Il peut se tromper. Lis le code avant de le changer.
- Il ne change que le texte des scripts. Il ne déplace, ne renomme et ne construit rien dans ton jeu.
- Une fois Studio fermé, il ne peut plus annuler les anciennes corrections.

D'après la documentation de Roblox : [règles du chat](https://create.roblox.com/docs/chat/guidelines), [filtrage du texte](https://create.roblox.com/docs/ui/text-filtering), [sécurité](https://create.roblox.com/docs/scripting/security/security-tactics) et [le changement de mai 2027](https://devforum.roblox.com/t/4948433).

C'est un projet de la communauté. Il n'est ni fait ni approuvé par Roblox.

<a id="help"></a>

## Aide

### Si le bouton n'apparaît pas

- Vérifie qu'un jeu est ouvert, pas seulement la page d'accueil de Studio.
- Regarde dans l'onglet **Plugins**, pas dans **Manage Plugins**. Cette fenêtre ne montre que les plugins de la boutique Roblox.
- Redémarre Studio après avoir ouvert `ChatRuleChecker.exe`.
- Toujours rien ? Télécharge [`ChatRuleChecker.rbxmx`](../../dist/ChatRuleChecker.rbxmx), clique sur **Plugins Folder** dans l'onglet Plugins de Studio, mets le fichier dans ce dossier et redémarre Studio.

### S'il dit que le programme ne tourne pas

Ouvre `ChatRuleChecker.exe` à nouveau. La liste se met ensuite à jour toute seule. S'il ne démarre pas, une ancienne fenêtre `sharp-luau` est peut-être encore ouverte. Ferme-la d'abord.

### Si autre chose ne va pas

Ouvre **Help** dans le panneau, clique sur **Copy details for help** et colle le texte dans [un nouveau signalement](https://github.com/Berserker181/chat-rule-checker/issues). Il ne contient ni code ni noms de ton jeu.

### Mettre à jour, arrêter ou supprimer

- **Mettre à jour :** télécharge et ouvre la version plus récente. Elle remplace l'ancienne et met le plugin à jour.
- **Arrêter :** ouvre le programme à nouveau et clique sur **Cancel**.
- **Supprimer :** arrête-le, supprime-le, et supprime `ChatRuleChecker.rbxmx` du dossier des plugins de Studio.

<a id="mac"></a>

### Sur Mac

Installe [Rust](https://rustup.rs), lance `cargo build --release` dans le dossier `sharp-luau`, puis démarre `target/release/sharp-luau`. Il met aussi le plugin dans Studio. Garde sa fenêtre ouverte pendant que tu utilises le plugin. Les tests tournent aussi sur Mac, mais personne ne l'y a encore essayé avec Studio.

## Pour les développeurs

Comment le compiler, le tester et aider : voir [la page en anglais](../../README.md#for-developers) et [CONTRIBUTING.md](../../CONTRIBUTING.md).

## Licence

[Licence MIT](../../LICENSE-MIT) ou [Licence Apache 2.0](../../LICENSE-APACHE), au choix (`MIT OR Apache-2.0`).
