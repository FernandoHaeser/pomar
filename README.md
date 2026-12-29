<p align="center">
  <img alt="Pomar" src="branding/logo/logo-horizontal.svg" width="320">
</p>

<h3 align="center">O dock de vidro para o Windows 11. Livre, aberto e discreto.</h3>

<p align="center">
  <a href="https://github.com/FernandoHaeser/pomar/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/FernandoHaeser/pomar/actions/workflows/ci.yml/badge.svg"></a>
  <a href="LICENSE"><img alt="Licença Apache-2.0" src="https://img.shields.io/github/license/FernandoHaeser/pomar"></a>
  <a href="https://github.com/FernandoHaeser/pomar/releases"><img alt="Última release" src="https://img.shields.io/github/v/release/FernandoHaeser/pomar?include_prereleases&label=release"></a>
  <img alt="Windows 11" src="https://img.shields.io/badge/Windows-11-0078d4">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-1.92%2B-b7410e">
</p>

<p align="center">
  <a href="#o-que-é">O que é</a> ·
  <a href="#recursos">Recursos</a> ·
  <a href="#início-rápido">Início rápido</a> ·
  <a href="#instalação">Instalação</a> ·
  <a href="#configuração">Configuração</a> ·
  <a href="#roadmap">Roadmap</a> ·
  <a href="#como-contribuir">Contribuir</a> ·
  <a href="README.en.md">English</a>
</p>

<p align="center">
  <img alt="Pomar sobre um wallpaper claro: barra de menu de vidro no topo e dock embaixo" src="docs/img/scene-dune.png" width="90%">
  <br>
  <sub>Captura real do app no Windows 11. O Pomar não troca o seu papel de parede: os fundos das imagens são de teste.</sub>
</p>

## O que é

Pomar é um **dock de apps para o Windows 11** em vidro líquido: uma prateleira de vidro embaixo, com ícones que crescem sob o mouse, uma **barra de menu** no topo e uma **Central de Controle** para os ajustes rápidos do sistema. É gratuito, de código aberto (Apache-2.0) e escrito em Rust.

Roda como um programa comum, sem serviço, driver, administrador nem DLL injetada no Explorer: usa só APIs públicas do Windows. Em execução aparecem até três processos `pomar.exe`: o principal, um auxiliar do atalho de teclado global e um vigia que restaura a barra de tarefas se o principal travar ou for encerrado.

> **Release candidate 0.0.1-rc.1 (pré-lançamento).** Dock, barra, Central de Controle, Configurações e instalador funcionam e são usáveis, mas esta versão ainda está em teste e pode ter falhas. Há limitações conhecidas (veja [abaixo](#limitações-conhecidas)) e o que mudou está no [CHANGELOG](CHANGELOG.md). Baixe o instalador na página de [Releases](../../releases), onde esta versão aparece marcada como pré-lançamento.

## Recursos

<table>
  <tr>
    <td width="33%" valign="top">
      <b>Dock</b><br>
      Pílula de vidro com refração, realce e sombra. Ampliação com mola, embaixo, à esquerda ou à direita, auto-ocultar e fixar por arrasto.
    </td>
    <td width="33%" valign="top">
      <b>Ícones de vidro</b><br>
      <code>dock.icon_style: "glass"</code> troca os ícones coloridos por um glifo claro sobre um azulejo de vidro, ao vivo, sem reiniciar. O padrão continua <code>original</code>.
    </td>
    <td width="33%" valign="top">
      <b>Ícone próprio por app</b><br>
      <code>icon_overrides</code> aponta um app para um <code>.png</code> ou <code>.ico</code> seu. Arquivo ruim ou removido volta ao ícone extraído do app.
    </td>
  </tr>
  <tr>
    <td valign="top">
      <b>Barra de menu</b><br>
      Véu translúcido com o menu do Pomar, o app em foco, o menu Janela, relógio e status (Wi-Fi, Bluetooth, bateria, volume).
    </td>
    <td valign="top">
      <b>Central de Controle</b><br>
      Wi-Fi, Bluetooth, modo avião, Não Perturbar, tema claro ou escuro, brilho e volume, em um painel de vidro.
    </td>
    <td valign="top">
      <b>Launcher</b><br>
      Busca central com <code>Alt+Space</code> para apps, comandos, ajustes e arquivos. Tudo local; veja <a href="docs/launcher.md">docs/launcher.md</a>.
    </td>
  </tr>
  <tr>
    <td valign="top">
      <b>Pacote de tema</b><br>
      Formato, esquema JSON e validador de um pacote com só configurações e lista de apps, nunca ícones nem arquivos. Aplique com <code>pomar.exe --import-theme &lt;pasta&gt; [--dry-run]</code>: o <code>--dry-run</code> só mostra o plano e nada é gravado; a importação guarda um snapshot do <code>config.json</code> anterior para restaurar. Veja <a href="docs/theme-bundle.md">docs/theme-bundle.md</a>. Importar pela interface ainda não existe.
    </td>
    <td valign="top">
      <b>Configurações em vidro</b><br>
      Tamanho, ampliação, posição, barra, desfoque e refração mudam ao vivo e são gravados no <code>config.json</code>.
    </td>
    <td valign="top">
      <b>Sem administrador</b><br>
      Instalador próprio, por usuário, com modo silencioso e desinstalador. Sem telemetria e sem rede própria.
    </td>
  </tr>
</table>

<p align="center">
  <img alt="Janela de Configurações em vidro, com o dock embaixo" src="docs/img/round2-settings.png" width="90%">
  <br>
  <sub>Configurações em vidro: tudo muda ao vivo e é gravado no <code>config.json</code>.</sub>
</p>

<p align="center">
  <img alt="Central de Controle sobre wallpaper escuro" src="docs/img/control-center-aurora.png" width="32%">
  <img alt="Central de Controle sobre wallpaper claro" src="docs/img/control-center-dune.png" width="32%">
  <img alt="Central de Controle sobre wallpaper colorido" src="docs/img/control-center-meadow.png" width="32%">
</p>

<p align="center">
  <img alt="Dock sobre wallpaper escuro, com o cursor sobre o Bloco de Notas" src="docs/img/scene-aurora.png" width="48%">
  <img alt="Dock sobre wallpaper colorido" src="docs/img/scene-meadow.png" width="48%">
</p>

<details>
<summary>Lista completa de recursos</summary>

**Dock**

- [x] Pílula de vidro flutuante, com cantos grandes, refração nas bordas, realce especular e sombra suave; adapta-se a fundo claro ou escuro
- [x] Embaixo, à esquerda ou à direita, com distância da borda, tamanho do ícone e ampliação ajustáveis
- [x] Ampliação com mola; os vizinhos se afastam e não se sobrepõem
- [x] Linha separadora que serve de alça: arraste para redimensionar os ícones; botão direito abre auto-ocultar, ampliação e posição
- [x] Ícones extraídos dos apps, com desenhos próprios para calculadora, terminal, bloco de notas, configurações e pintura, e máscara arredondada nos ícones quadrados
- [x] Estilo de ícone `glass` opcional (`dock.icon_style`): glifo claro sobre azulejo de vidro, com troca ao vivo em Configurações; o padrão continua sendo `original`
- [x] Apps fixados por atalhos `.lnk`/`.exe` e/ou lista no `config.json`; abertos e não fixados aparecem depois do separador, com indicador discreto de app aberto
- [x] Fixar e desafixar: botão direito (**Manter no dock** / **Remover do dock**), arrastar o item para fora do dock, ou arrastar um atalho ou executável do Explorer para cima do dock; veja [docs/dock-fixar.md](docs/dock-fixar.md)
- [x] Apps abertos e não fixados podem ser reordenados arrastando, e o dock se reorganiza sozinho quando apps abrem e fecham
- [x] Clique abre o app ou traz a janela para frente; reserva da área de trabalho ou auto-ocultar

**Barra superior**

- [x] Véu translúcido e suave, com altura e transparência ajustáveis
- [x] Menu do Pomar, nome do app em foco, menu Window, relógio e status (Wi-Fi, Bluetooth, bateria, volume, Central de Controle); auto-ocultar opcional

**Central de Controle**

- [x] Wi-Fi (liga/desliga, redes, conectar a redes salvas), Bluetooth (liga/desliga, pareados), modo avião, Não Perturbar, tema claro/escuro, brilho e volume

**Sistema**

- [x] Sem botão na barra de tarefas: só um ícone na bandeja (Configurações, mostrar/ocultar dock, iniciar com o Windows, pasta de configuração, sair)
- [x] Oculta a barra de tarefas do Windows enquanto roda e tenta restaurá-la ao sair, em falha (pelo vigia) e no próximo início; veja os [limites da recuperação](#limitações-conhecidas)
- [x] Launcher (padrão `Alt+Space`) com apps, comandos, ajustes e arquivos; veja [Privacidade e teclas interceptadas](#privacidade-e-teclas-interceptadas)
- [x] Janela de Configurações em vidro, com aplicação ao vivo
- [x] Instalador próprio, por usuário, sem administrador, com modo silencioso e desinstalador
- [x] Config recarregada automaticamente ao salvar

**Planejado (roadmap):**

- [ ] Apps da Microsoft Store, vários monitores, região de clique dinâmica
- [ ] Captura de fundo mais barata (Windows.Graphics.Capture), visão de janelas e tema de janelas (módulos opcionais)


</details>

## Por que existe

Quem usa Windows e gosta de um dock hoje acaba escolhendo entre apps pagos ou fechados, ou programas que mexem fundo no sistema. O Pomar existe para ser a opção **aberta, gratuita e discreta**: o código está à vista, o comportamento é configurável por um arquivo de texto e nenhuma parte exige privilégio de administrador, driver ou DLL injetada.

Também é um projeto de aprendizado: a [pesquisa](docs/research.md), a [arquitetura](docs/architecture.md) e as [notas legais](docs/legal-notes.md) estão no repositório para quem quiser entender (ou copiar a ideia) com clareza.

## Início rápido

**Só quero usar:** baixe `pomar-setup-<versão>.exe` em [Releases](../../releases) e execute (veja [Instalação](#instalação)).

**Quero rodar o código ou testar um PR** (Windows 11; precisa de GNU make e Git para Windows, veja [Atalhos com make](#compilar-do-código)):

```powershell
make dev
make try PR=123
```

- `make dev` compila uma build release e roda com a config de teste `C:/pomar-teste/config.json` e `--keep-taskbar`, sem tocar em `%APPDATA%\Pomar\config.json`.
- `make try PR=<n>` baixa o `.exe` do último CI verde do PR com o `gh`, confere o SHA256 e só então executa, também com a config de teste.
- `make restore` devolve a barra de tarefas do Windows; `make check` roda as verificações (no Mac, `tools/mac/check.sh`).

Para ver a interface sem rodar o app, abra `ui/dev/index.html` no navegador (dados simulados).

## Instalação

**Requisitos:** Windows 11 (testado na build 26300), 64 bits, com o WebView2 Runtime (já vem no sistema). Não precisa de administrador. O Pomar não foi validado no Windows 10.

### Instalador (recomendado)

Baixe `pomar-setup-<versão>.exe` na página de [Releases](../../releases) e execute. O instalador é do próprio Pomar (Rust + WebView2), com vidro e animações, em português ou inglês:

1. Boas-vindas, licença Apache-2.0, pasta de instalação e opções (iniciar com o Windows, atalho na área de trabalho, ocultar a barra de tarefas do Windows).
2. Progresso animado e, no final, "Abrir o Pomar".

A instalação é **por usuário**, em `%LOCALAPPDATA%\Programs\Pomar`, **sem administrador**. Ela cria atalhos no menu Iniciar e registra o desinstalador em "Aplicativos instalados" (`HKCU`). Nada é escrito fora da pasta do usuário. Cada Release traz também `SHA256SUMS.txt` e um `.zip` portátil com o `pomar.exe`.

Modo silencioso, para scripts:

```powershell
.\pomar-setup-0.0.1-rc.1.exe /S
.\pomar-setup-0.0.1-rc.1.exe /S /D=D:\Apps\Pomar /DESKTOP /NOSTARTUP /KEEPTASKBAR /LAUNCH
```

| Opção | Efeito |
| --- | --- |
| `/S` | Sem janela |
| `/D=<pasta>` | Pasta de instalação (caminho absoluto) |
| `/DESKTOP` | Cria atalho na área de trabalho |
| `/NOSTARTUP` | Não inicia com o Windows |
| `/KEEPTASKBAR` | Não oculta a barra de tarefas do Windows |
| `/LAUNCH` | Abre o Pomar ao terminar |
| `/lang=pt` ou `/lang=en` | Idioma da janela |

**Desinstalar:** "Aplicativos instalados" do Windows, ou `uninstall.exe` na pasta do app (`/S` para silencioso; o código de saída reflete o resultado da remoção de arquivos, atalhos e dados, mas a exclusão final do próprio `uninstall.exe` e da entrada em "Aplicativos instalados" acontece logo depois que ele termina e, se falhar, a entrada permanece para você tentar de novo; `/REMOVESETTINGS` para apagar também o `config.json` e suas cópias em `%APPDATA%\Pomar`, mantendo a pasta `Pinned`). O desinstalador pede ao Pomar que saia e espera a restauração da barra de tarefas; se o Pomar não fechar, ele para sem remover nada e pede que você o feche. A pasta de instalação só perde os arquivos que o instalador criou, e o instalador só grava em uma pasta vazia ou em uma instalação anterior do Pomar. Mesmo com `/D=`, o instalador também grava fora dessa pasta: atalho no Menu Iniciar (e na Área de Trabalho, se pedido), chaves do usuário no registro (desinstalação e, se pedido, início com o Windows) e `%APPDATA%\Pomar\config.json` (opção de ocultar a barra do Windows). Se o `config.json` existir e estiver inválido ou com tipos errados, ele é preservado e essa opção não é gravada.

### Compilar do código

**Requisitos:** Windows 11 com WebView2 Runtime (já vem no sistema), Rust estável 1.92+ com toolchain MSVC e Visual Studio Build Tools (C++).

```powershell
git clone <url-do-repositorio> pomar
cd pomar
cargo build --release
.\target\release\pomar.exe
```

Para gerar o instalador e o zip: `scripts\build-installer.ps1` (saída em `dist\`).

**Atalhos com `make`** (GNU make; no Windows, `winget install ezwinports.make` e Git para Windows; funciona no PowerShell, no cmd e no Git Bash; sem `make`, use os comandos `cargo` acima):

| Comando | O que faz |
|---|---|
| `make` ou `make help` | Lista os comandos |
| `make dev` | Windows: roda uma build release com a config de teste `%LOCALAPPDATA%\pomar-teste\config.json` e `--keep-taskbar`. No Mac avisa que só roda no Windows e executa `make check` |
| `make check` | Mac: `tools/mac/check.sh`. Windows: `cargo fmt --check`, `clippy -D warnings`, `cargo test` e testes Node |
| `make build` | Windows: `cargo build --release --locked -p pomar` |
| `make test-config` | Cria `%LOCALAPPDATA%\pomar-teste\config.json` só se não existir (pasta só sua; recusa uma pasta que seja de outro usuário) |
| `make try PR=<n>` | Windows: baixa o `pomar-<sha>.exe` do último CI verde do PR (precisa do `gh`), confere o SHA256 contra o log do job `check` do mesmo run (falha se houver zero ou mais de uma linha de hash) guarda o hash ao lado do exe, confere de novo no caminho final e só então executa com a config de teste. Aceita só PRs com branch em `FernandoHaeser/pomar` |
| `make try-main` | Windows: igual ao `try`, mas para o último CI verde (push) da branch `main`; o artifact é `pomar-<sha do run>.exe`, com o mesmo conferimento de SHA256 |
| `make restore` | Windows: `pomar.exe --restore-taskbar`; usa a build local se existir (sem checar hash, só se for do seu usuário), senão um exe baixado cujo hash bate com o que o `try` guardou |
| `make clean-test` | Apaga só `%LOCALAPPDATA%\pomar-teste` (pergunta antes) |

Os comandos de teste nunca tocam em `%APPDATA%\Pomar\config.json`. O `make` acha o `sh.exe` do Git para Windows só nas pastas fixas (`%ProgramFiles%\Git`, `%ProgramW6432%\Git` e `%LOCALAPPDATA%\Programs\Git`), nunca pelo PATH nem pela pasta atual. Se o Git estiver em outro lugar, defina `POMAR_GIT_SH` com o caminho completo do `sh.exe`; se nada for achado, o `make` para e cita `POMAR_GIT_SH`. A pasta de teste fica privada (ACL só do seu usuário, SYSTEM e Administradores) e os comandos recusam a pasta se outro usuário tiver acesso. O `make restore` prefere a build local `target\release\pomar.exe` **sem checar hash** (confia no que você mesmo compilou, desde que o arquivo seja do seu usuário); só sem build local ele usa um exe baixado, e então reconfere o hash antes de executar. `make` com um alvo desconhecido mostra a lista de comandos.

### Barra de tarefas, bandeja e ajustes

O Pomar **não aparece na barra de tarefas**: só tem um ícone na bandeja, com Configurações, Mostrar/ocultar dock, Iniciar com o Windows, Abrir pasta de configuração e Sair. Por padrão ele **oculta a barra de tarefas do Windows** enquanto roda e a **restaura** ao sair, no menu Sair, em falha (um vigia em segundo plano) e no próximo início caso encontre um estado preso. Para restaurar à mão: `pomar.exe --restore-taskbar`. Para manter a barra do Windows: opção em Configurações, `"hide_windows_taskbar": false` ou `--keep-taskbar`. Com a barra oculta o ícone da bandeja fica fora de alcance; use o menu da pera na barra superior (Configurações do Pomar, Mostrar ou ocultar o dock, Sair).

As **Configurações** (janela de vidro) ajustam ao vivo o tamanho do ícone, a ampliação, a posição do dock (embaixo, esquerda, direita), a distância da borda, o auto-ocultar, a altura e a transparência da barra superior, o desfoque e a refração. Tudo é gravado no `config.json`. No dock, a **linha separadora** funciona como alça: arraste para mudar o tamanho dos ícones e use o botão direito para auto-ocultar, ampliação e posição.

Outras formas de rodar:

```powershell
.\target\release\pomar.exe --config C:\caminho\config.json
cargo test
```

Na primeira execução é criado `%APPDATA%\Pomar\config.json` com apps padrão. Atalhos colocados em `%APPDATA%\Pomar\Pinned` entram no dock em ordem alfabética. Logs em `%LOCALAPPDATA%\Pomar\pomar.log`. Para sair: menu da pera na barra superior, "Quit Pomar", ou clique direito no dock.

**O que o Pomar não substitui:** nada. Ele roda por cima do Windows: a barra de tarefas, o Explorer, o menu Iniciar, o papel de parede e os ícones da área de trabalho continuam como estão. O vidro usa o seu próprio papel de parede e as suas janelas como fundo; os wallpapers das capturas acima existem só para as imagens do README.

**O que ele acrescenta:** o dock embaixo e a barra de menu no topo. A barra reserva espaço na área de trabalho por padrão (`bar.reserve_work_area`, padrão `true`); o dock só reserva se `dock.reserve_work_area` for `true` (padrão `false`), senão janelas maximizadas podem ficar atrás do dock. Para ficar com o visual de um Mac, ative "Ocultar automaticamente a barra de tarefas" nas configurações do Windows. Para ficar só com o dock, use `"bar": { "enabled": false }` no `config.json` ou `--no-bar`. Se a barra de tarefas estiver na lateral, a barra superior começa depois dela.

**Para desfazer:** feche o Pomar e reative a barra de tarefas se a tiver ocultado. As ações da Central de Controle (Wi-Fi, Bluetooth, tema claro/escuro, volume, brilho, notificações) alteram o estado do Windows de propósito e **permanecem depois que o Pomar fecha**: o Pomar não as desfaz. Os arquivos que o Pomar cria estão listados em [Privacidade e teclas interceptadas](#privacidade-e-teclas-interceptadas).

## Privacidade e teclas interceptadas

O Pomar não envia dados para a rede, não tem telemetria e não verifica atualizações. A busca na web do launcher só abre o navegador, quando você escolhe esse resultado. O Windows e o WebView2 podem ter tráfego próprio, que o Pomar não controla.

**Teclado.** Para abrir o launcher, um processo auxiliar (`pomar.exe --key-helper`) instala um gancho de teclado global. Ele recebe todas as teclas, mas só reage à tecla Windows sozinha, a `Win+S`, `Win+Q` e `Ctrl+Esc` (que passam a abrir o launcher do Pomar em vez do Menu Iniciar ou da Pesquisa do Windows) e ao atalho configurado (padrão `Alt+Space`). O texto digitado não é gravado nem enviado: o auxiliar só informa ao Pomar "abrir/fechar" e guarda contagens e latências agregadas. Para devolver essas teclas ao Windows, use `"launcher": { "take_over_win_key": false }`; para desligar o launcher, `"launcher": { "enabled": false }`.

**Arquivos criados** (além das pastas abaixo, o instalador cria atalhos e chaves de registro do usuário, e o Pomar muda o estado do Windows descrito acima):

| Local | O que guarda |
| --- | --- |
| `%APPDATA%\Pomar\config.json` (e `.bak`) | Suas preferências, apps fixados e ordem |
| `%APPDATA%\Pomar\Pinned` | Atalhos que você colocar lá (opcional) |
| `%LOCALAPPDATA%\Pomar\launcher-usage.json` | Histórico do launcher: identificadores (inclusive caminhos de arquivos e programas) dos itens que você abriu, com contagem e data. **Ligado por padrão.** |
| `%LOCALAPPDATA%\Pomar\winsearch.ps1` | Script usado para consultar o índice do Windows Search (arquivos) |
| `%LOCALAPPDATA%\Pomar\taskbar-state.json`, `work-guard.json`, `desktop-icons.json` | Cópias de recuperação: estado da barra de tarefas, área útil e posição dos ícones da área de trabalho (nomes e posições) |
| `%LOCALAPPDATA%\Pomar\airplane.json` | Estado anterior de Wi-Fi e Bluetooth durante o modo avião |
| `%LOCALAPPDATA%\Pomar\pomar.log` | Log de diagnóstico (comandos de janela, erros) |
| `%LOCALAPPDATA%\Pomar\WebView2` | Cache do WebView2 das janelas do Pomar |

**Histórico do launcher.** Para apagar: comando "Clear Launcher History" no launcher, ou apague `launcher-usage.json`. Para não registrar: `"launcher": { "remember_history": false }` (nesse modo, nada novo é gravado, a lista de recentes some e o histórico antigo deixa de influenciar a ordem dos resultados; o arquivo antigo continua no disco até você apagá-lo). A opção `"search_files": false` desliga a busca de arquivos.

## Configuração

O arquivo fica em `%APPDATA%\Pomar\config.json` e é recarregado ao salvar:

```json
{
  "dock": {
    "icon_size": 56,
    "max_scale": 1.5,
    "magnify_radius": 140,
    "margin": 10,
    "position": "bottom",
    "reserve_work_area": false,
    "auto_hide": false,
    "icon_style": "original"
  },
  "glass": {
    "quality": "auto",
    "intensity": 1.0,
    "blur": 14,
    "mode": "auto"
  },
  "bar": {
    "enabled": true,
    "height": 28,
    "opacity": 0.55,
    "reserve_work_area": true,
    "auto_hide": false,
    "show_battery_percent": true,
    "clock_24h": false,
    "show_date": true
  },
  "launcher": {
    "enabled": true,
    "hotkey": "alt+space",
    "take_over_win_key": true,
    "search_files": true,
    "remember_history": true
  },
  "desktop": {
    "reserve_area": true,
    "preserve_icons": true
  },
  "pinned_folder": "%APPDATA%\\Pomar\\Pinned",
  "apps": [
    { "name": "Notepad", "path": "%WINDIR%\\notepad.exe", "args": "" }
  ],
  "show_running_unpinned": true,
  "hide_windows_taskbar": true
}
```

| Chave | O que faz |
| --- | --- |
| `dock.icon_size` | Tamanho do ícone em pixels (24 a 128) |
| `dock.max_scale` | Fator máximo de ampliação (1.0 a 2.5; 1.0 desliga) |
| `dock.magnify_radius` | Distância do cursor, em pixels, em que a ampliação age (40 a 400) |
| `dock.margin` | Distância entre o dock e a borda da tela (até 200) |
| `dock.position` | `bottom`, `left` ou `right` |
| `dock.icon_style` | `original` (padrão) mostra os ícones coloridos dos apps; `glass` mostra um glifo claro sobre um azulejo de vidro. Apps do sistema usam glifos próprios do Pomar; os demais ganham um glifo calculado a partir do ícone, e o ícone original aparece quando o cálculo não dá um desenho legível. Um `icon_overrides` válido aparece como está, sem azulejo. A troca vale ao vivo, sem reiniciar |
| `dock.reserve_work_area` | Reserva a área de trabalho (appbar) para as janelas não ficarem atrás do dock (padrão `false`) |
| `dock.auto_hide` | Esconde o dock quando o cursor sai |
| `dock.auto_hide_delay_ms` | Atraso antes de esconder, em milissegundos (0 a 2000; padrão 150) |
| `dock.magnify` | Liga ou desliga a ampliação (padrão `true`) |
| `dock.show_indicators` | Mostra o indicador de app aberto (padrão `true`) |
| `dock.launch_animation` | Animação ao abrir um app (padrão `true`) |
| `glass.quality` | `auto` (degrada sozinho se o quadro passar do orçamento), `high` (refração e dispersão), `balanced`, `simple` (só desfoque e tinta) ou `flat` (cor translúcida, sem captura) |
| `glass.intensity` | 0 a 1.5: força da refração, do especular e da sombra |
| `glass.blur` | 0 a 40: raio do desfoque |
| `glass.mode` | `auto` (claro ou escuro conforme o fundo), `light` ou `dark` |
| `glass.frost` | 0.3 a 1.8: força do fosco do vidro (padrão 1) |
| `glass.frame_budget_ms` | Orçamento de sombreamento por quadro para o modo `auto` (padrão 12) |
| `bar.enabled` | Liga ou desliga a barra superior (`--no-bar` na linha de comando também desliga) |
| `bar.height` | Altura da barra em pixels (22 a 48) |
| `bar.opacity` | Opacidade do véu da barra (0 a 1) |
| `bar.reserve_work_area` / `bar.auto_hide` | Reserva a área no topo, ou esconde a barra até o cursor tocar a borda de cima |
| `bar.auto_hide_delay_ms` | Atraso antes de esconder a barra, em milissegundos (0 a 2000; padrão 150) |
| `bar.clock_24h` / `bar.show_date` | Relógio de 24 horas; mostra a data ao lado do relógio |
| `bar.show_battery_percent` | Mostra o percentual ao lado do ícone da bateria |
| `launcher.enabled` / `launcher.hotkey` | Liga o launcher e define o atalho (padrão `alt+space`) |
| `launcher.take_over_win_key` | O launcher assume a tecla Windows, `Win+S`, `Win+Q` e `Ctrl+Esc` (padrão `true`) |
| `launcher.search_files` / `launcher.remember_history` | Busca de arquivos e histórico local de itens abertos (ambos `true` por padrão) |
| `desktop.reserve_area` / `desktop.preserve_icons` | Reserva a área da barra e do dock na área de trabalho; guarda e restaura a posição dos ícones da área de trabalho (ambos `true` por padrão) |
| `pinned_folder` | Pasta de atalhos que viram itens fixados |
| `apps` | Lista de apps fixados (`name`, `path`, `args` e `aumid` para apps empacotados); o Pomar grava aqui ao fixar |
| `pinned_order` | Ordem dos fixados, gravada ao arrastar |
| `open_order` | Ordem dos apps abertos e não fixados, gravada ao arrastar e ao abrir ou fechar apps |
| `icon_overrides` | Ícone próprio por app: mapa da chave do app (caminho do executável em minúsculas, ou `aumid:<id>`) para um arquivo `.png` ou `.ico` com caminho absoluto, até 1 MiB. O caminho inteiro precisa ser local e simples: unidade de rede ou mapeada, UNC e qualquer link simbólico, junção ou ponto de reanálise (inclusive placeholders do OneDrive) são recusados antes de abrir o arquivo. PNG é decodificado por inteiro e `.ico` é convertido para PNG. `.svg` ainda não é aceito (trabalho futuro): vira ícone extraído e uma linha no log. Arquivo ausente, recusado ou inválido volta ao ícone extraído, a causa vai uma vez para o `pomar.log` e o Pomar espera alguns segundos (60 s para recusa de rede) antes de tentar de novo; remover a entrada devolve o ícone original sem reiniciar. Limites conhecidos: `.ico` com bitmap comprimido não é suportado (vira ícone extraído), e editar o arquivo preservando tamanho e data de modificação (ao milissegundo) não atualiza o ícone até o config ou o arquivo mudar |
| `unpinned` | Itens da `pinned_folder` removidos pelo usuário (o Pomar esconde, não apaga arquivos) |
| `language` | `auto` (idioma do Windows), `pt-BR` ou `en`, para o menu do dock |
| `hide_windows_taskbar` | Oculta a barra de tarefas do Windows enquanto o Pomar roda |
| `show_running_unpinned` | Mostra apps abertos que não estão fixados |
| `show_pomar_item` | Mostra o item do próprio Pomar no dock (padrão `true`) |

Variáveis de ambiente como `%WINDIR%` e `%APPDATA%` são expandidas.

## Como funciona

```mermaid
flowchart LR
  cfg[config.json e pasta de atalhos] --> exe[pomar.exe]
  exe --> glass[vidro: janelas em camadas]
  exe --> web[interface: WebView2]
  exe --> sys[sistema: rádios, áudio, tema, energia]
  glass --> win[APIs públicas do Windows]
  web --> win
  sys --> win
```

Detalhes em [docs/architecture.md](docs/architecture.md).

## Roadmap

O plano completo, com a lista da v1, está em [docs/roadmap.md](docs/roadmap.md). Fora de escopo, de propósito: substituir a tela de bloqueio ou o `explorer.exe`, e qualquer coisa que exija injeção de DLL, driver ou serviço com privilégio por padrão.

## Limitações conhecidas

Esta é uma release candidate. Seja franco com você mesmo antes de usar como dock principal:

- Apps da Microsoft Store e empacotados são fixados pelo `AppUserModelID` quando o item é fixado pelo menu ou arrastando o app aberto; atalhos soltos que apontam para `WindowsApps` guardam o caminho com versão. Veja [docs/dock-fixar.md](docs/dock-fixar.md).
- A área transparente acima do dock captura cliques do mouse.
- Só funciona no monitor primário (barra e dock).
- O fundo do vidro vem de uma captura da tela (3 quadros por segundo em repouso, 30 em animação): janelas arrastadas por trás aparecem com pequeno atraso e vídeo protegido por DRM sai preto.
- Não Perturbar liga/desliga o interruptor de notificações do usuário; o Windows não tem API pública para o Assistente de foco. Modo avião liga/desliga Wi-Fi e Bluetooth e lembra o estado anterior.
- Dispositivos Bluetooth só são listados: conectar/desconectar abre as Configurações. Redes Wi-Fi novas (com senha) também abrem as Configurações.
- Brilho funciona em telas internas (WMI). Monitores externos (DDC/CI) ainda não são suportados: o controle fica desabilitado.
- Neste Windows 11 (build 26300) o auto-ocultar oficial da barra de tarefas não surte efeito; o Pomar oculta a janela dela e o Explorer continua reservando a faixa, então janelas maximizadas param nela.
- Testado em 100%, 125% e 150% de escala, mas não em vários monitores nem após o reinício do `explorer.exe`. Veja o [relatório de testes](docs/test-report.md).
- Ao apertar a tecla Windows em rajadas, o foco do SearchHost aparece de forma transitória em cerca de 3,2% das rajadas medidas; e em cerca de 0,4% das capturas de teste o dock não apareceu.
- O comportamento com a tela de bloqueio não foi validado.
- Só foi validado no Windows 11.
- O instalador e o executável não são assinados: o SmartScreen pode avisar.
- A restauração da barra de tarefas e dos ícones é um esforço, não uma garantia: ela acontece ao sair, pelo vigia se o Pomar travar ou for encerrado e no próximo início, mas se todos os processos do Pomar forem encerrados à força ou o computador desligar de repente, a barra pode continuar oculta até a próxima execução do Pomar (ou `pomar.exe --restore-taskbar`). A posição dos ícones da área de trabalho é restaurada na grade do Explorer: com "Alinhar à grade" ligado, posições fora da grade podem ser ajustadas pelo Windows.
- O Pomar ajusta a área útil com `SPI_SETWORKAREA` (monitor primário menos a barra do Windows) ao reparar uma reserva deixada para trás: outra barra de aplicativos nas bordas pode ser sobreposta temporariamente. Para não reservar espaço, desligue `"dock": { "reserve_work_area": false }` no `config.json`.
- Se a restauração dos ícones falhar cinco vezes, o Pomar mantém `%LOCALAPPDATA%\Pomar\desktop-icons.json` sem tentar de novo no início e sem capturar um novo layout. Mantenha o arquivo no lugar e, com o Pomar encerrado, rode primeiro `pomar.exe --restore-taskbar` (ele tenta restaurar a cópia sem o limite de início). Se precisar guardar uma cópia, `pomar.exe --restore-icons <arquivo>` aceita o próprio `desktop-icons.json`.
- A desinstalação recusa seguir enquanto outra cópia do Pomar (por exemplo, a versão portátil) estiver aberta, e a instalação em outra pasta é recusada enquanto houver uma instalação registrada: desinstale primeiro ou escolha a mesma pasta.

## Como contribuir

Bug, ideia, teste em outra configuração de tela, melhoria de texto ou código: tudo ajuda. Comece pelo [CONTRIBUTING.md](CONTRIBUTING.md), que traz o ambiente, as regras do código e a declaração de originalidade. Ao participar, você concorda com o [Código de Conduta](CODE_OF_CONDUCT.md).

Para ver a interface sem rodar o app, abra `ui/dev/index.html` no navegador (dados simulados). Os scripts em `scripts/` (`capture.ps1`, `click.ps1`, `hover-test.ps1`, `run-shot.sh`, `measure.ps1`) capturam a tela, simulam o mouse e medem CPU. Para capturas, rode `pomar.exe --capturable --backdrop <wallpaper.png>`: desliga a exclusão da captura e usa a imagem como fundo do vidro. `pomar.exe --probe --do '{"action":"bluetooth","value":true}'` imprime o estado do sistema e executa uma ação sem abrir a interface. Os logotipos são gerados por `scripts/assets/` (veja [branding/brand.md](branding/brand.md)).

## Documentação

[Pesquisa e stack](docs/research.md) · [Vidro líquido e controles do sistema](docs/research-liquid-glass.md) · [Relatório de testes](docs/test-report.md) · [Fixar apps no dock](docs/dock-fixar.md) · [Proteção da branch](docs/branch-protection.md) · [Arquitetura](docs/architecture.md) · [Roadmap](docs/roadmap.md) · [Notas legais](docs/legal-notes.md) · [Identidade visual](branding/brand.md)

## Licença

[Apache-2.0](LICENSE). O nome e o logo "Pomar" não são cobertos pela licença de uso como marca: forks devem usar outro nome e outro logo (veja [branding/brand.md](branding/brand.md)).

## Avisos de marca

Pomar é um projeto independente. **Não é afiliado, patrocinado nem endossado** pela Apple Inc., pela Microsoft Corporation, nem pelo Yadokari ou por seus autores.

- "Windows", "Windows 11", "WebView2" e "Microsoft Store" são marcas da Microsoft Corporation.
- "Apple", "macOS", "Dock", "Spotlight" e "Mission Control" são marcas da Apple Inc. Aparecem aqui só para descrever categorias de recursos; o Pomar não usa o nome, o logo, os ícones nem as fontes da Apple.
- "Yadokari" é nome do respectivo produto e de seus autores, citado apenas como referência. O Pomar é uma implementação independente e não usa código, ativos nem marca dele.
- "Rust" é marca da Rust Foundation; o selo "feito em Rust" é um desenho próprio, não o logo oficial.
- Os ícones de apps que aparecem no dock real são extraídos, na sua máquina, dos próprios programas, e pertencem aos seus fabricantes. As ilustrações deste README usam ícones genéricos próprios.

## Histórico de estrelas

<a href="https://star-history.com/#FernandoHaeser/pomar&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=FernandoHaeser/pomar&type=Date&theme=dark">
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=FernandoHaeser/pomar&type=Date">
    <img alt="Gráfico do histórico de estrelas de FernandoHaeser/pomar" src="https://api.star-history.com/svg?repos=FernandoHaeser/pomar&type=Date">
  </picture>
</a>
