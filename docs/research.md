# Pesquisa: como customizar o Windows 11

Levantamento em alto nível das abordagens existentes. Escrito a partir de conhecimento geral dos projetos e das APIs do Windows, sem reverificar versões ou licenças uma a uma. Antes de citar um projeto externo em material público, confirme licença e estado atual no repositório dele.

Legenda de viabilidade:

- **Viável**: API documentada ou comportamento estável, sem injeção.
- **Viável com ressalvas**: depende de API não documentada, mas estável na prática, isolada em um módulo.
- **Frágil**: depende de injeção, patch de binário do sistema ou offsets que mudam a cada build.

## Resumo por recurso

| Recurso | Abordagem sem hack | Precisa injetar no Explorer? | Viabilidade | Risco |
| --- | --- | --- | --- | --- |
| Dock | Janela própria sempre acima + appbar (`SHAppBarMessage`) | Não | Viável | Baixo |
| Barra de menu superior | Janela própria registrada como appbar no topo | Não | Viável | Baixo |
| Launcher estilo Spotlight | Janela própria + hotkey global (`RegisterHotKey`) + índice de apps/arquivos | Não | Viável | Baixo |
| Mission Control | Janela própria com miniaturas via DWM Thumbnail API; troca de área de trabalho virtual por API não documentada | Não | Miniaturas viáveis; desktops virtuais com ressalvas | Médio (COM interno muda entre builds) |
| Widgets | Janelas próprias (HTML/WebView2) fixadas na área de trabalho | Não | Viável | Baixo |
| Tema de janelas (cantos, Mica/Acrylic) | `DwmSetWindowAttribute` nas janelas de terceiros, a partir de um processo externo | Não | Viável com ressalvas | Baixo a médio (alguns apps ignoram ou brigam com o atributo) |
| Botões semáforo nas janelas de outros apps | Exige redesenhar a barra de título: injeção, hook de tema ou janela sobreposta | Sim ou hack | Frágil | Alto |
| Tela de bloqueio | Não há API para substituir a UI; só imagem/Spotlight pelas configurações | Não aplicável | Inviável como UI própria | Alto (substituir credential provider é perigoso) |
| Cursor | Esquema de cursores (`SPI_SETCURSORS`, registro em `HKCU\Control Panel\Cursors`) com arquivos `.cur`/`.ani` | Não | Viável | Baixo |
| Sons | Esquema de sons em `HKCU\AppEvents\Schemes` | Não | Viável | Baixo |
| Esconder a barra de tarefas | `ABM_SETSTATE` com auto-ocultar | Não | Viável | Baixo |

## Abordagens existentes

### Docks e shells alternativos

- **Docks clássicos** (RocketDock, ObjectDock, Winstep Nexus): janela própria sempre acima, ícones, animação. Maioria fechada ou abandonada. Provam que o modelo "processo próprio, sem injeção" funciona há mais de 15 anos.
- **Seelen UI** (open source, Rust + Tauri): substitui a barra de tarefas por dock, barra superior, launcher e widgets. Processo próprio, sem injeção por padrão. Checar a licença atual antes de qualquer reaproveitamento de ideias; este projeto não copia código dele.
- **Apps comerciais que imitam o macOS** (incluindo o Yadokari, citado como inspiração): fechados. Nada do código, dos assets, do nome ou da marca deles é usado aqui. Veja `legal-notes.md`.
- **Substituir o `explorer.exe` como shell**: possível pelo registro (`Shell` em `Winlogon`), mas quebra a bandeja, o Menu Iniciar e muitos fluxos do sistema. Descartado.

### Barra de menu superior

- **YASB** (Python, MIT) e **Zebar** (Rust/Tauri) são barras de status configuráveis, em processo próprio, que reservam área com appbar. Mesmo mecanismo do dock deste projeto.
- Barra do macOS tem menus por aplicativo (Arquivo, Editar...). No Windows isso exigiria UI Automation sobre os menus de cada app: lento, incompleto, instável. Primeira versão da barra mostra só relógio, bateria, rede, volume e o nome do app em foco.

### Launcher estilo Spotlight

- **PowerToys Run / Command Palette** (MIT), **Flow Launcher** (MIT), **Keypirinha**, **Listary**: janela própria, hotkey global, plugins. Totalmente viável e sem risco.
- Busca de arquivos rápida costuma usar o índice do **Everything** (SDK separado) ou o Windows Search (`ISearchQueryHelper`).

### Mission Control

- **Task View nativo** (Win+Tab): existe e não dá para estender.
- **DWM Thumbnail API** (`DwmRegisterThumbnail`): documentada, permite desenhar miniaturas ao vivo de janelas de terceiros dentro de uma janela própria. Base viável para um "Exposé".
- **Áreas de trabalho virtuais**: a API pública só expõe `IVirtualDesktopManager` (saber em qual desktop uma janela está, mover janela). Criar, trocar e listar usa COM interno cujos GUIDs mudam por build; projetos como VirtualDesktopAccessor mantêm tabelas por versão. Usar só se houver fallback.
- **Gerenciadores de janelas por tiling** (GlazeWM, komorebi): outro paradigma, mas mostram que mover e dimensionar janelas de terceiros por processo externo é estável.

### Widgets

- **Rainmeter** (GPL-2.0): skins próprios, ecossistema enorme. Processo próprio.
- **Widgets nativos do Windows 11**: painel fechado, sem API aberta para o dono do dock.
- Abordagem deste projeto: widgets em HTML/CSS no mesmo WebView2, sem processo extra.

### Tema de janelas

- **DWM**: `DWMWA_WINDOW_CORNER_PREFERENCE` (cantos), `DWMWA_SYSTEMBACKDROP_TYPE` (Mica, Acrylic, Mica Alt), `DWMWA_BORDER_COLOR`, `DWMWA_USE_IMMERSIVE_DARK_MODE`. Funcionam em janelas do próprio processo. Em janelas de outros processos, projetos como **Mica For Everyone** (MIT) demonstram que dá para aplicar vários desses atributos de fora, sem injeção, com limites: apps que desenham o próprio fundo opaco não mostram o efeito.
- **Acrylic/blur em janelas próprias**: `SetWindowCompositionAttribute` (não documentada, usada há anos por Windows Terminal, Flow Launcher e muitos outros) mantém o blur mesmo com a janela inativa e permite cor de tinta; `DWMSBT_TRANSIENTWINDOW` é a opção documentada.
- **Tema visual do sistema** (SecureUxTheme, ThemeTool, WindowBlinds): troca ou remove a assinatura de `.msstyles`. Mexe em arquivos e políticas do sistema, quebra em atualizações grandes. Descartado.
- **Botões semáforo**: precisam substituir a barra de título de apps de terceiros. Caminhos conhecidos: mods do **Windhawk** (mods em C++ injetados por DLL, open source, o Windhawk é o injetor), **ExplorerPatcher** (GPL-2.0, injeta no Explorer) e superposição de janela sobre a barra de título. Todos frágeis ou invasivos. Fica fora do MVP e da v1; só entra, se entrar, como módulo opcional, desligado por padrão.

### Tela de bloqueio

O Windows não oferece API para uma UI de bloqueio de terceiros. Substituir significa escrever um credential provider (roda no `LogonUI`, em contexto de sistema): um erro impede o login. Fora do escopo. Aceitável: documentar como trocar a imagem pelas configurações.

### Cursor e sons

Ambos são esquemas guardados no registro do usuário e aplicados por API documentada. Um instalador pode oferecer "esquema Pomar" com cursores e sons próprios, reversível (guardar o esquema anterior e restaurar). Ativos precisam ser originais ou livres, nunca extraídos do macOS.

## Estabilidade e segurança: regras que o projeto adota

1. Nada de injetar DLL no `explorer.exe` nem em processos de terceiros por padrão.
2. Tudo que usa API não documentada fica em um único módulo, com falha silenciosa e caminho de fallback.
3. Todo ajuste no sistema (cursor, sons, taskbar) é reversível e guarda o estado anterior.
4. Nada roda elevado. Sem serviço, sem driver.
5. Processo próprio com logs locais; se o Pomar travar, o Windows continua utilizável (taskbar do sistema só é escondida pelo usuário, nunca pelo Pomar sem aviso).

## Escolha de stack

Candidatos:

| Critério | Rust + windows-rs + WebView2 (wry/tao) | C# + WinUI 3 | C++ (Win32/WinRT) |
| --- | --- | --- | --- |
| Acesso a Win32 (appbar, DWM, EnumWindows, Shell) | Total, via `windows` (MIT/Apache-2.0) | Total via P/Invoke; appbar e janelas sem borda no WinUI 3 exigem contorno | Total |
| Transparência e janela sem borda | Bom (janela tao + WebView2 transparente) | Ruim: WinUI 3 não suporta bem fundo transparente real em janela sem moldura | Bom |
| Animação de ampliação do dock | CSS/JS no WebView2, rápido de iterar | XAML/Composition, bom, mas exige Windows App SDK | Direct2D, trabalhoso |
| Peso em disco/memória | Binário único pequeno, WebView2 já vem no Windows 11 | Runtime do App SDK, empacotamento MSIX ou self-contained grande | Menor, mas cada UI é feita à mão |
| Segurança de memória | Sim | Sim (gerenciado) | Não |
| Testar a UI fora do Windows | Sim: o front é HTML e abre no Playwright | Não | Não |
| Barreira para contribuir | Média | Baixa para quem vem de .NET | Alta |

**Escolha: Rust + `windows` (windows-rs) para tudo que é sistema, com `tao` (janelas) + `wry` (WebView2) para a interface.**

Justificativa:

- **Robusto**: segurança de memória em um processo que fica ligado o dia inteiro e conversa com APIs do shell.
- **Leve**: um `.exe` só, sem runtime a instalar. O WebView2 Runtime já acompanha o Windows 11.
- **Sem injeção**: todo o design é processo próprio mais APIs públicas do Win32.
- **UI rápida de evoluir e testável**: dock, barra, launcher e widgets são páginas HTML/CSS; animação de ampliação é CSS transform. Dá para capturar a UI no Playwright com dados simulados.
- **Por que não Tauri completo**: Tauri traz o framework, o empacotador e o sistema de permissões. Aqui há uma janela nativa especial (appbar, camadas de acrílico, posicionamento por monitor) que fica mais direto com `tao` + `wry` + `windows`. Se o projeto crescer, migrar para Tauri 2 é possível reaproveitando o front.
- **Por que não WinUI 3**: janela sem borda, transparente e com acrílico controlado é justamente o ponto fraco; empacotamento mais pesado.

Contrapartida aceita: o blur do dock vem de uma janela Win32 própria atrás do WebView (explicado em `architecture.md`), porque o WebView2 não faz blur do que está atrás da janela.

## Licença

Recomendação: **Apache-2.0**.

| Opção | Prós | Contras |
| --- | --- | --- |
| MIT | Mais simples e conhecida | Sem concessão explícita de patentes |
| **Apache-2.0** | Permissiva, concessão explícita de patentes, cláusula que não dá direito de uso da marca, compatível com GPL-3.0 | Texto longo |
| GPL-3.0 | Impede que alguém feche o código e venda como produto pago | Afasta empresas e quem quer embutir; dependências MIT/Apache continuam compatíveis, mas contribuições ficam atreladas ao copyleft |

Por que Apache-2.0: o objetivo é uma alternativa livre e gratuita, e a maior proteção contra "fechar e vender" que realmente importa aqui vem da marca e da comunidade, não da licença. Apache-2.0 deixa qualquer pessoa usar, e a cláusula 6 deixa claro que a licença não cede o nome "Pomar". Se o dono preferir garantir que derivados fiquem sempre abertos, GPL-3.0 é a troca coerente; as dependências escolhidas (MIT/Apache-2.0) permitem os dois caminhos.

Dependências do MVP, todas MIT e/ou Apache-2.0: `windows`, `tao`, `wry`, `serde`, `serde_json`, `png`, `base64`.
