<p align="center">
  <img src="../logo.svg" width="140" alt="Chat Rule Checker">
</p>

<h1 align="center">Chat Rule Checker</h1>

<p align="center">
  Encuentra errores, scripts rotos, código vulnerable, código oculto y problemas con las reglas del chat en tu juego de Roblox,<br>
  y los explica en inglés sencillo. Dentro de Roblox Studio, y gratis.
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
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe"><b>⬇ Descargar para Windows</b></a> · <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-mac.zip"><b>Mac</b></a> · <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-linux.tar.gz"><b>Linux</b></a><br>
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest">Novedades y todos los archivos</a>
</p>

<p align="center"><!-- languages -->
  <a href="../../README.md">English</a> · <a href="README.zh.md">中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a> · <a href="README.de.md">Deutsch</a> · <a href="README.id.md">Bahasa Indonesia</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center"><img src="../pictures/hero.webp" width="100%" alt="Chat Rule Checker"></p>

<p align="center">
  <a href="#does">Qué hace</a> · <a href="#new">Novedades</a> · <a href="#install">Instalar</a> · <a href="../guide.md">Guía (en inglés)</a> · <a href="#how">Cómo funciona</a> · <a href="#mac">Mac y Linux</a> · <a href="#help">Ayuda</a>
</p>

> El plugin y la guía están en inglés. Esta página es una traducción de [la página en inglés](../../README.md).

En cada problema ves dónde está, por qué importa y qué hacer.

- **Revisa todo el juego** y sigue un valor de un script a otro.
- **Nunca cambia nada sin preguntarte.** Primero ves cada corrección, y puedes deshacerla.
- **Tu código se queda en tu computadora.** El programa no usa IA.

<a id="does"></a>

## Qué hace

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/route-dark.webp"><img src="../pictures/route-light.webp" width="100%" alt="Encuentra lo que un hacker puede aprovechar"></picture>
<h3>Encuentra lo que un hacker puede aprovechar</h3>
Monedas, daño o precios que decide el jugador, objetos gratis y remotes que permiten a cualquiera borrar cosas. Ves el camino desde el jugador hasta el daño, por todos los scripts intermedios.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/warning-dark.webp"><img src="../pictures/warning-light.webp" width="100%" alt="Avisa sobre los modelos gratuitos"></picture>
<h3>Avisa sobre los modelos gratuitos</h3>
Cuando añades un modelo con código oculto, aparece un aviso enseguida. Puedes ver el código, quitar el modelo o conservarlo.</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/fix-dark.webp"><img src="../pictures/fix-light.webp" width="100%" alt="Muestra la corrección antes de cambiar nada"></picture>
<h3>Muestra la corrección antes de cambiar nada</h3>
Los problemas sencillos tienen un botón <b>Fix it</b>. Para los demás, <b>Ask your AI</b> escribe una pregunta que puedes pegar en cualquier IA.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/filters-dark.webp"><img src="../pictures/filters-light.webp" width="100%" alt="Hace manejable una lista larga"></picture>
<h3>Hace manejable una lista larga</h3>
Busca, filtra y guarda tus búsquedas. La lista se actualiza sola mientras trabajas, y se añaden los errores de tus pruebas de juego.</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/causes-dark.webp"><img src="../pictures/causes-light.webp" width="100%" alt="Una causa, una entrada"></picture>
<h3>Una causa, una entrada</h3>
Si 20 scripts llaman a la misma función equivocada, la lista lo dice una sola vez, con un enlace a cada lugar.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/gaps-dark.webp"><img src="../pictures/gaps-light.webp" width="100%" alt="Lo que no se revisó"></picture>
<h3>Lo que no se revisó</h3>
El programa te dice dónde no pudo mirar, para que una lista vacía no prometa demasiado.</td>
</tr>
</table>

<sub>Las imágenes muestran el panel real del plugin con un pequeño juego de prueba. Están dibujadas a partir de su código, fuera de Studio.</sub>

### Todo lo que busca

| Encuentra | Por ejemplo |
|---|---|
| **Reglas del chat** | texto de jugadores mostrado sin filtro, límites de un minuto que faltan o son demasiado cortos, el sistema de chat antiguo, herramientas de administrador que pueden enviar mensajes y cada cuadro donde los jugadores pueden escribir |
| **Código vulnerable** | monedas, daño o precios decididos por el jugador, objetos falsos, objetos gratis, golpear o expulsar a cualquiera, borrar cualquier cosa y objetos de pago entregados en el lugar equivocado |
| **Código oculto** | scripts que cargan otro código (aunque esté disfrazado), scripts que se copian a sí mismos, código empujado fuera de la vista, código ofuscado y scripts con nombres vacíos o de virus conocidos |
| **Scripts rotos** | código que Roblox no puede leer, por lo que nada se ejecuta, y líneas que siempre se detienen con un error, como un nombre mal escrito |
| **Errores** | progreso perdido cuando falla el guardado o la carga o se cierra un servidor, bucles que congelan el juego o se acumulan, estadísticas cambiadas en el lado equivocado y un filtro de texto antiguo que ya no devuelve nada |
| **Conexiones rotas** | funciones que no existen en el módulo desde el que se llaman, `.` y `:` confundidos, módulos que se esperan entre sí para siempre, remotes que nadie escucha y el jugador enviado dos veces |
| **Spawns y herramientas** | spawns bloqueados, sueltos, fuera del mundo o que nadie puede usar, herramientas que no se pueden sostener y scripts en un lugar donde nunca se ejecutan |
| **Pruebas de juego** | errores que detienen un script mientras pruebas, y jugadores que aparecen en el lugar equivocado, se caen o mueren enseguida. Si lo activas, también lo que no deja de crecer y cuándo el juego fue lento |
| **Cambios de 2027** | código de chat y de avatares que, según Roblox, dejará de funcionar |

<details>
<summary><b>Qué significan las etiquetas</b></summary>

| Etiqueta | Significado |
|---|---|
| **Fix this** | Parece algo que las reglas escritas del chat de Roblox no permiten |
| **Hackable** | Un tramposo probablemente podría abusar de esto |
| **Hidden code** | Código difícil de ver o que se carga desde otro lugar, como suelen hacer las puertas traseras |
| **Bug** | Es probable que rompa tu juego o que los jugadores pierdan su progreso |
| **Check this** | Puede ser un problema. Tienes que mirarlo |
| **February 2027** | Puede fallar cuando Roblox cambie los avatares R15 el 18 de febrero de 2027 |
| **May 2027** | Roblox indica que no será compatible con el nuevo sistema de chat |
| **Maybe** | Solo una pista. En proyectos públicos, estas comprobaciones se equivocaron demasiadas veces |

</details>

<a id="new"></a>

## Novedades de la versión 2.3.0

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/breaks-dark.webp"><img src="../pictures/breaks-light.webp" width="100%" alt="Mira qué rompería un cambio"></picture>
<h3>Mira qué rompería un cambio</h3>
La nueva página <b>Project</b> muestra dónde se usa algo. Prueba primero un cambio en una copia y mira qué fallaría. En tu juego no cambia nada.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/hide-dark.webp"><img src="../pictures/hide-light.webp" width="100%" alt="Ocúltalo solo aquí"></picture>
<h3>Ocúltalo solo aquí</h3>
Oculta un tipo de problema en una carpeta o en todo el juego. Si se oculta algo sobre hackeo o código oculto, la lista lo sigue diciendo.</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/measured-dark.webp"><img src="../pictures/measured-light.webp" width="100%" alt="Mide tus pruebas de juego"></picture>
<h3>Mide tus pruebas de juego</h3>
Si lo activas, el panel te dice después de una prueba qué no deja de crecer, qué se queda sin borrar y cuándo el juego fue lento.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/tidy-dark.webp"><img src="../pictures/tidy-light.webp" width="100%" alt="Muestra lo que puedes ordenar"></picture>
<h3>Muestra lo que puedes ordenar</h3>
Si lo activas, también ves código que nadie usa o que se puede escribir de forma más sencilla. Los problemas siguen apareciendo primero.</td>
</tr>
</table>

- **También para Mac y Linux:** hay una descarga para cada uno.
- **Un nombre nuevo en todos los scripts a la vez,** si lo activas. Primero ves cada lugar, y se deshace en un solo paso.
- **Tus propias reglas para un juego,** como "cada módulo de esta carpeta tiene una función Start". [Esta página (en inglés)](../rules.md) tiene ocho ejemplos.
- **Menos falsas alarmas,** después de revisar cientos de proyectos públicos, y revisiones más rápidas.

La lista completa está en [las novedades (en inglés)](https://github.com/Berserker181/chat-rule-checker/blob/main/CHANGELOG.md).

<a id="install"></a>

## Instalar

1. **Descárgalo** para [Windows](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe), [Mac](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-mac.zip) o [Linux](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-linux.tar.gz) y ábrelo. Pone el plugin en Roblox Studio por ti. En [Mac](#mac) y en [Linux](#linux) hacen falta unos pasos más.
2. **Haz clic en OK** en el mensaje, o en **Keep running** si usas Mac. El programa sigue funcionando en segundo plano, sin ventana.
3. **Abre tu juego** en Studio. Si Studio ya estaba abierto, reinícialo primero.
4. **Haz clic en Check game** en la pestaña **Plugins** y luego en **Check my game**. Si Studio pregunta si el plugin puede conectarse a `localhost`, permítelo: es tu propia computadora.

Windows puede avisar de que no sabe quién hizo el programa, porque no está firmado. [La página de la versión](https://github.com/Berserker181/chat-rule-checker/releases/latest) explica cómo comprobar que tu archivo es el auténtico. Si un aviso nombra un virus o una amenaza, no abras el archivo y [avísanos](https://github.com/Berserker181/chat-rule-checker/issues).

**¿Es tu primera vez?** [La guía (en inglés)](../guide.md) te lleva paso a paso por tu primera revisión. También tiene consejos para juegos grandes y ejemplos con código.

<a id="mac"></a>

### En Mac

1. **Descomprime** ChatRuleChecker-mac.zip y abre la app que hay dentro. La primera vez, tu Mac dice que no puede comprobar la app, porque no pagamos la firma de Apple. Haz clic en **Listo** (Done).
2. **Abre Ajustes del Sistema > Privacidad y seguridad** (System Settings > Privacy & Security), baja y haz clic en **Abrir igualmente** (Open Anyway).
3. **Permite que use tu carpeta Documentos,** porque Studio guarda ahí sus plugins. Después haz clic en **Keep running**.

La app está hecha para los dos tipos de Mac, pero hasta ahora solo se ha probado en uno con chip Intel, no en uno con chip de Apple, y nunca con el Studio real. Si no funciona en el tuyo, [avísanos](https://github.com/Berserker181/chat-rule-checker/issues).

<a id="linux"></a>

### En Linux

Necesitas Roblox Studio en [Vinegar](https://vinegarhq.org). Descomprime ChatRuleChecker-linux.tar.gz e inicia `./ChatRuleChecker` en una terminal. Deja la terminal abierta mientras usas el plugin y pulsa Ctrl+C para detenerlo. Tampoco hemos probado todavía esta descarga con el Studio real.

<a id="how"></a>

## Cómo funciona

En un juego grande, el error suele estar en un script distinto del que causa el daño. Cada script parece correcto si lo lees solo. Por eso el programa primero aprende cómo están conectados todos tus scripts, y luego sigue lo que envían los jugadores hasta que ocurre algo malo.

<p align="center"><img src="../checker-trace.svg" alt="ShopRemote, ShopService, Wallet"></p>

Entiende muchas formas de construir un juego: módulos y clases, clases que amplían otras clases, señales, tablas de acciones, Knit, comandos, stores con reducers y middleware, etiquetas, componentes, atributos, objetos de valor, colas y tablas compartidas. Cuando varios problemas vienen de la misma función, te dice dónde coinciden, para que una sola corrección pueda resolverlos todos.

### Lo que hemos construido

El plugin es la parte que ves. La revisión la hace nuestro propio programa, escrito en Rust.

<p align="center"><img src="../checker-map.svg" alt="Roblox Studio, Rust"></p>

| Qué | En números y hechos |
|---|---|
| **Velocidad** | 1833 scripts con 285 000 líneas en 1,2 segundos, y otra vez en 0,04 segundos después de un cambio. [Cómo lo medimos y comparación con otras herramientas (en inglés)](../benchmarks.md) |
| **Nuestro propio motor de Luau** | Lee y ejecuta Luau, el lenguaje de los scripts de Roblox. Algunas partes, como la ordenación y la búsqueda de patrones, [siguen el código abierto de Luau](../../sharp-luau/NOTICE) |
| **Rust seguro** | Sin código `unsafe`. El compilador lo rechaza |
| **Pruebas** | 346 pruebas del plugin en un Studio simulado, y 18 900 scripts dañados que no deben hacer fallar el programa. Las pruebas se ejecutan en Windows, Linux y Mac |

El motor también funciona sin Studio. [`sharp-luau`](../../sharp-luau) encuentra errores en archivos Luau y los ejecuta desde la línea de comandos:

<p align="center"><img src="../pictures/terminal.webp" width="760" alt="sharp-luau check, sharp-luau run"></p>

<a id="cant"></a>

## Lo que no puede hacer

- **No puede prometer que tu juego no será retirado ni hackeado.** Roblox no publica cómo funciona su detección.
- Puede pasar cosas por alto. Cada juego grande está hecho de otra forma, y a veces no puede seguir los datos. En 14 juegos inventados que guardamos sellados para las pruebas, encuentra 39 de 48 problemas colocados a propósito, y 3 de sus 42 avisos son falsas alarmas. Los juegos reales son más complicados: en proyectos públicos que nunca habíamos mirado antes, unas 7 de cada 10 advertencias eran correctas.
- No es un antivirus. Una puerta trasera bien escondida puede escaparse.
- No puede ver código que se carga mientras el juego funciona, ni otros lugares del mismo juego.
- Puede equivocarse. Lee el código antes de cambiarlo.
- Solo cambia el texto de los scripts, y un nombre si pides uno nuevo. No mueve ni construye cosas en tu juego.
- Después de cerrar Studio ya no puede deshacer correcciones anteriores.

Basado en la documentación de Roblox: [reglas del chat](https://create.roblox.com/docs/chat/guidelines), [filtrado de texto](https://create.roblox.com/docs/ui/text-filtering), [seguridad](https://create.roblox.com/docs/scripting/security/security-tactics) y [el cambio de mayo de 2027](https://devforum.roblox.com/t/4948433).

Este es un proyecto de la comunidad. Roblox no lo ha hecho ni aprobado.

<a id="help"></a>

## Ayuda

### Si no aparece el botón

- Comprueba que haya un juego abierto, no solo la página de inicio de Studio.
- Mira en la pestaña **Plugins**, no en **Manage Plugins**. Esa ventana solo muestra plugins de la tienda de Roblox.
- Reinicia Studio después de abrir Chat Rule Checker.
- ¿Sigue sin aparecer? Descarga [`ChatRuleChecker.rbxmx`](../../dist/ChatRuleChecker.rbxmx), haz clic en **Plugins Folder** en la pestaña Plugins de Studio, pon el archivo en esa carpeta y reinicia Studio.

### Si dice que el programa no está en marcha

Abre Chat Rule Checker otra vez. La lista se actualiza sola. Si no puede iniciarse, quizá siga abierta una ventana antigua de `sharp-luau`. Ciérrala primero.

### Si algo más va mal

Abre **Help** en el panel, haz clic en **Copy details for help** y pega el texto en [un nuevo informe](https://github.com/Berserker181/chat-rule-checker/issues). No contiene código ni nombres de tu juego.

### Actualizar, detener o quitar

- **Actualizar:** descarga y abre la versión más nueva. Sustituye a la anterior y actualiza el plugin.
- **Detener:** abre el programa otra vez y haz clic en **Cancel**, o en **Stop** si usas Mac.
- **Quitar:** detenlo, bórralo y borra `ChatRuleChecker.rbxmx` de la carpeta de plugins de Studio.

## Para desarrolladores

Cómo construirlo, probarlo y ayudar está en [la página en inglés](../../README.md#for-developers) y en [CONTRIBUTING.md](../../CONTRIBUTING.md).

## Licencia

[Licencia MIT](../../LICENSE-MIT) o [Licencia Apache 2.0](../../LICENSE-APACHE), la que prefieras (`MIT OR Apache-2.0`).
