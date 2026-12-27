<p align="center">
  <img src="../logo.svg" width="140" alt="Chat Rule Checker">
</p>

<h1 align="center">Chat Rule Checker</h1>

<p align="center">
  Encontra bugs, scripts quebrados, código vulnerável, código escondido e problemas com as regras do chat no seu jogo do Roblox,<br>
  e explica tudo em inglês simples. Dentro do Roblox Studio, e de graça.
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
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe"><b>⬇ Baixar para Windows</b></a><br>
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest">Novidades e todos os arquivos</a>
</p>

<p align="center"><!-- languages -->
  <a href="../../README.md">English</a> · <a href="README.zh.md">中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.es.md">Español</a> · <a href="README.fr.md">Français</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a> · <a href="README.de.md">Deutsch</a> · <a href="README.id.md">Bahasa Indonesia</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center"><img src="../pictures/hero.webp" width="100%" alt="Chat Rule Checker"></p>

<p align="center">
  <a href="#does">O que ele faz</a> · <a href="#install">Instalar</a> · <a href="../guide.md">Guia (em inglês)</a> · <a href="#how">Como funciona</a> · <a href="#next">Próxima versão</a> · <a href="#mac">Usa Mac?</a> · <a href="#help">Ajuda</a>
</p>

> O plugin e o guia estão em inglês. Esta página é uma tradução da [página em inglês](../../README.md).

Em cada problema você vê onde ele está, por que importa e o que fazer.

- **Verifica o jogo inteiro** e segue um valor de um script para outro.
- **Nunca muda nada sem perguntar.** Você vê cada correção antes, e pode desfazê-la.
- **Seu código fica no seu computador.** O programa não usa IA.

<a id="does"></a>

## O que ele faz

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/route-dark.webp"><img src="../pictures/route-light.webp" width="100%" alt="Encontra o que um hacker pode explorar"></picture>
<h3>Encontra o que um hacker pode explorar</h3>
Moedas, dano ou preços que o jogador decide, itens grátis e remotes que deixam qualquer um apagar coisas. Você vê o caminho do jogador até o estrago, por todos os scripts no meio.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/warning-dark.webp"><img src="../pictures/warning-light.webp" width="100%" alt="Avisa sobre modelos gratuitos"></picture>
<h3>Avisa sobre modelos gratuitos</h3>
Quando você adiciona um modelo com código escondido, um aviso aparece na hora. Você pode ver o código, remover o modelo ou mantê-lo.</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/fix-dark.webp"><img src="../pictures/fix-light.webp" width="100%" alt="Mostra a correção antes de mudar qualquer coisa"></picture>
<h3>Mostra a correção antes de mudar qualquer coisa</h3>
Problemas simples têm um botão <b>Fix it</b>. Para os outros, <b>Ask your AI</b> escreve uma pergunta que você pode colar em qualquer IA.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/filters-dark.webp"><img src="../pictures/filters-light.webp" width="100%" alt="Deixa uma lista longa fácil de usar"></picture>
<h3>Deixa uma lista longa fácil de usar</h3>
Pesquise, filtre e salve suas buscas. A lista se atualiza sozinha enquanto você trabalha, e os erros dos seus testes de jogo entram nela.</td>
</tr>
</table>

<sub>As imagens mostram o painel real do plugin com um pequeno jogo de teste. Elas são desenhadas a partir do código dele, fora do Studio.</sub>

### Tudo o que ele procura

| Encontra | Por exemplo |
|---|---|
| **Regras do chat** | texto de jogadores mostrado sem filtro, limites de um minuto que faltam ou são curtos demais, o sistema de chat antigo, ferramentas de administrador que podem enviar mensagens e toda caixa onde os jogadores podem digitar |
| **Código vulnerável** | moedas, dano ou preços decididos pelo jogador, itens falsos, itens grátis, acertar ou expulsar qualquer um, apagar qualquer coisa e itens pagos entregues no lugar errado |
| **Código escondido** | scripts que carregam outro código (mesmo disfarçado), scripts que copiam a si mesmos, código empurrado para fora da tela, código ofuscado e scripts com nomes vazios ou de vírus conhecidos |
| **Scripts quebrados** | código que o Roblox não consegue ler, então nada nele roda, e linhas que sempre param com um erro, como um nome escrito errado |
| **Bugs** | progresso perdido quando salvar ou carregar falha ou um servidor fecha, loops que travam o jogo ou se acumulam, estatísticas mudadas do lado errado e um filtro de texto antigo que agora não devolve nada |
| **Conexões quebradas** | funções que não existem no módulo de onde são chamadas, `.` e `:` trocados, módulos que esperam um pelo outro para sempre, remotes que ninguém escuta e o jogador enviado duas vezes |
| **Spawns e ferramentas** | spawns bloqueados, soltos, fora do mundo ou que ninguém pode usar, ferramentas que não podem ser seguradas e scripts em um lugar onde nunca rodam |
| **Testes de jogo** | erros que param um script enquanto você testa, e jogadores que aparecem no lugar errado, caem ou morrem logo |
| **Mudanças de 2027** | código de chat e de avatares que, segundo o Roblox, vai parar de funcionar |

<details>
<summary><b>O que significam as etiquetas</b></summary>

| Etiqueta | Significado |
|---|---|
| **Fix this** | Parece algo que as regras escritas do chat do Roblox não permitem |
| **Hackable** | Um trapaceiro provavelmente poderia abusar disso |
| **Hidden code** | Código difícil de ver ou carregado de outro lugar, como backdoors costumam fazer |
| **Bug** | Provavelmente vai quebrar seu jogo ou fazer jogadores perderem o progresso |
| **Check this** | Pode ser um problema. Você precisa olhar |
| **February 2027** | Pode quebrar quando o Roblox mudar os avatares R15 em 18 de fevereiro de 2027 |
| **May 2027** | O Roblox lista como sem suporte no novo sistema de chat |

</details>

<a id="install"></a>

## Instalar

1. **Baixe** o [ChatRuleChecker.exe](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe) e abra. Ele coloca o plugin no Roblox Studio para você.
2. **Clique em OK** na mensagem. O programa continua rodando em segundo plano, sem janela.
3. **Abra seu jogo** no Studio. Se o Studio já estava aberto, reinicie-o antes.
4. **Clique em Check game** na aba **Plugins** e depois em **Check my game**. Se o Studio perguntar se o plugin pode se conectar a `localhost`, permita: é o seu próprio computador.

O Windows pode avisar que não sabe quem fez o programa, porque ele não é assinado. [A página da versão](https://github.com/Berserker181/chat-rule-checker/releases/latest) mostra como conferir se o seu arquivo é o verdadeiro. Se um aviso citar um vírus ou uma ameaça, não abra o arquivo e [avise a gente](https://github.com/Berserker181/chat-rule-checker/issues).

**Primeira vez?** [O guia (em inglês)](../guide.md) mostra sua primeira verificação passo a passo. Ele também tem dicas para jogos grandes e exemplos com código.

<a id="how"></a>

## Como funciona

Em um jogo grande, o erro muitas vezes está em um script diferente do que causa o estrago. Cada script parece certo quando você o lê sozinho. Por isso o programa primeiro aprende como todos os seus scripts se conectam, e depois segue o que os jogadores enviam até algo ruim acontecer.

<p align="center"><img src="../checker-trace.svg" alt="ShopRemote, ShopService, Wallet"></p>

Ele entende muitas formas de construir um jogo: módulos e classes, classes que estendem outras classes, sinais, tabelas de ações, Knit, comandos, stores com reducers e middleware, tags, componentes, atributos, objetos de valor, filas e tabelas compartilhadas. Quando vários problemas vêm da mesma função, ele diz onde eles se encontram, para que uma só correção possa resolver todos.

### O que nós construímos

O plugin é a parte que você vê. A verificação é feita pelo nosso próprio programa, escrito em Rust.

<p align="center"><img src="../checker-map.svg" alt="Roblox Studio, Rust"></p>

| O quê | Em números e fatos |
|---|---|
| **Velocidade** | 2.000 scripts com 277.000 linhas em cerca de um segundo |
| **Nosso próprio motor de Luau** | Lê e executa Luau, a linguagem dos scripts do Roblox. Algumas partes, como ordenação e busca de padrões, [seguem o código aberto do Luau](../../sharp-luau/NOTICE) |
| **Rust seguro** | Nenhum código `unsafe`. O compilador recusa |
| **Testes** | 196 testes do plugin em um Studio simulado, e 18.900 scripts danificados que não podem derrubar o programa. Os testes rodam em Windows, Linux e Mac |

O motor também funciona sem o Studio. O [`sharp-luau`](../../sharp-luau) encontra erros em arquivos Luau e os executa pela linha de comando:

<p align="center"><img src="../pictures/terminal.webp" width="760" alt="sharp-luau check, sharp-luau run"></p>

<a id="next"></a>

## Próxima versão

Estamos testando a próxima versão agora. **Ela ainda não está no download.** Você pode acompanhá-la na branch [`better-plugin`](https://github.com/Berserker181/chat-rule-checker/tree/better-plugin).

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/next-causes-dark.webp"><img src="../pictures/next-causes-light.webp" width="100%" alt="Uma causa, um item"></picture>
<h3>Uma causa, um item</h3>
Se 20 scripts chamam a mesma função errada, a lista diz isso uma vez só, com um link para cada lugar.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/next-gaps-dark.webp"><img src="../pictures/next-gaps-light.webp" width="100%" alt="O que não foi verificado"></picture>
<h3>O que não foi verificado</h3>
O programa diz onde não conseguiu olhar, para que uma lista vazia não prometa demais.</td>
</tr>
</table>

- **Depois de uma mudança,** ele verifica só os scripts que ela pode afetar.
- **Desde sua última verificação:** a lista diz o que é novo, o que voltou e o que você resolveu.
- **Mais erros encontrados e menos alarmes falsos,** porque ele calcula valores e segue cada caminho do código.

A lista completa está nas [novidades (em inglês)](https://github.com/Berserker181/chat-rule-checker/blob/better-plugin/CHANGELOG.md).

<a id="cant"></a>

## O que ele não consegue fazer

- **Ele não pode prometer que seu jogo não será removido ou hackeado.** O Roblox não publica como funciona a detecção dele.
- Ele pode deixar coisas passarem. Cada jogo grande é feito de um jeito, e às vezes ele não consegue seguir os dados. Em dois conjuntos de jogos completos que nunca tinha visto, ele encontrou de primeira 27 de 62 problemas plantados, com 21 alarmes falsos. Depois de aprender com eles, encontra 60 de 62, mas seu jogo também será novo para ele, então espere que alguns escapem.
- Ele não é um antivírus. Um backdoor bem escondido pode passar.
- Ele não vê código que carrega enquanto o jogo roda, nem outros lugares do mesmo jogo.
- Ele pode errar. Leia o código antes de mudá-lo.
- Ele só muda o texto dos scripts. Não move, renomeia nem constrói coisas no seu jogo.
- Depois que você fecha o Studio, ele não consegue mais desfazer correções antigas.

Baseado na documentação do Roblox: [regras do chat](https://create.roblox.com/docs/chat/guidelines), [filtro de texto](https://create.roblox.com/docs/ui/text-filtering), [segurança](https://create.roblox.com/docs/scripting/security/security-tactics) e [a mudança de maio de 2027](https://devforum.roblox.com/t/4948433).

Este é um projeto da comunidade. Não foi feito nem aprovado pelo Roblox.

<a id="help"></a>

## Ajuda

### Se o botão não aparecer

- Confira se um jogo está aberto, e não só a página inicial do Studio.
- Procure na aba **Plugins**, não em **Manage Plugins**. Essa janela só mostra plugins da loja do Roblox.
- Reinicie o Studio depois de abrir o `ChatRuleChecker.exe`.
- Ainda não apareceu? Baixe o [`ChatRuleChecker.rbxmx`](../../dist/ChatRuleChecker.rbxmx), clique em **Plugins Folder** na aba Plugins do Studio, coloque o arquivo nessa pasta e reinicie o Studio.

### Se disser que o programa não está rodando

Abra o `ChatRuleChecker.exe` de novo. A lista se atualiza sozinha. Se ele não iniciar, talvez uma janela antiga do `sharp-luau` ainda esteja aberta. Feche-a primeiro.

### Se outra coisa der errado

Abra **Help** no painel, clique em **Copy details for help** e cole o texto em [um novo relato](https://github.com/Berserker181/chat-rule-checker/issues). Ele não tem código nem nomes do seu jogo.

### Atualizar, parar ou remover

- **Atualizar:** baixe e abra a versão mais nova. Ela substitui a antiga e atualiza o plugin.
- **Parar:** abra o programa de novo e clique em **Cancel**.
- **Remover:** pare o programa, apague-o e apague `ChatRuleChecker.rbxmx` da pasta de plugins do Studio.

<a id="mac"></a>

### No Mac

Instale o [Rust](https://rustup.rs), rode `cargo build --release` na pasta `sharp-luau` e inicie `target/release/sharp-luau`. Ele também coloca o plugin no Studio. Deixe a janela dele aberta enquanto usa o plugin. Os testes também rodam no Mac, mas ninguém o experimentou lá com o Studio ainda.

## Para desenvolvedores

Como compilar, testar e ajudar está na [página em inglês](../../README.md#for-developers) e em [CONTRIBUTING.md](../../CONTRIBUTING.md).

## Licença

[Licença MIT](../../LICENSE-MIT) ou [Licença Apache 2.0](../../LICENSE-APACHE), a que você preferir (`MIT OR Apache-2.0`).
