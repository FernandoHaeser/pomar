# Arquitetura

## Decisões gerais

- **Um processo só** (`pomar.exe`), em Rust. Dock, e no futuro barra superior, launcher e widgets são módulos do mesmo processo, cada um com sua janela. Um processo só facilita config compartilhada, ciclo de vida e uso de memória; se um módulo cair por pânico, o processo inteiro reinicia pelo supervisor (v1: tarefa agendada ou atalho de inicialização).
- **Nenhuma injeção** em `explorer.exe` ou outro processo. Só APIs públicas do Win32/Shell/DWM.
- **UI em HTML/CSS/JS** dentro de WebView2 (via `wry`), servida de arquivos embutidos no executável por um protocolo customizado (`pomar://`). Sem rede.
- **Sistema em Rust**: janelas, appbar, processos em execução, ícones, lançamento de apps e menu de contexto nativo.
- **Config em JSON**, com recarga automática quando o arquivo muda.

## Módulos (MVP)

```
src/
  main.rs         loop de eventos, criação das janelas, ponte Rust <-> WebView
  config.rs       leitura, validação, valores padrão e arquivo padrão do usuário
  apps.rs         resolve itens fixados (pasta de atalhos + lista), resolve .lnk
  icons.rs        extrai ícone de .exe/.lnk e converte para PNG (base64)
  icon_glyph.rs   algoritmo puro que transforma o PNG extraído em máscara e sombreado de glifo
  glyph_image.rs  decodifica o PNG do cache, chama o algoritmo e codifica o glifo em PNG
  icon_choice.rs  precedência do ícone de cada item (modo original ou vidro) e cache de glifos
  builtin_icons.rs ícones e glifos próprios embutidos (`assets/glyphs/*.svg`)
  running.rs      enumera janelas de nível superior e agrupa por executável
  shelf.rs        janela Win32 com acrílico e cantos arredondados atrás do WebView
  appbar.rs       registro de appbar (reserva da área de trabalho)
  autohide.rs     thread que mostra/oculta o dock conforme o cursor
  launch.rs       abre app (ShellExecute) ou ativa a janela existente
  menu.rs         menu de contexto nativo (Abrir, Recarregar, Pasta de config, Sair)
  messages.rs     tipos JSON trocados com a UI
ui/
  index.html, dock.css, dock.js     interface do dock
  dev/                              página com dados simulados para testes no navegador
```

### Fluxo de dados

1. `config.rs` carrega o JSON e `apps.rs` monta a lista de itens fixados (nome, caminho do executável, argumentos).
2. `icons.rs` extrai o ícone de cada item uma vez e guarda em cache por caminho. Com `dock.icon_style = "glass"`, `icon_choice.rs` escolhe a fonte na ordem: `icon_overrides` válido (sem azulejo), glifo próprio do app, glifo calculado por `icon_glyph.rs` a partir do PNG em cache, ícone extraído e, por fim, o glifo genérico. O glifo calculado é cacheado por `(caminho, versão do algoritmo)` e é descartado junto com o cache de ícones; trocar o estilo não extrai nem recalcula nada que já esteja em cache. O item chega à UI com `icon_mode: "glyph"` (ausente quando o ícone é bruto) e a UI desenha o azulejo em CSS.
3. Uma thread de observação (`running.rs`) consulta as janelas abertas a cada segundo e, se mudar o conjunto de apps em execução, ou o arquivo de config, envia um evento ao loop principal.
4. O loop principal entrega ao WebView um JSON `{items, settings}`; a UI renderiza.
5. Clique na UI manda `{type: "activate", id}` por IPC; `launch.rs` ativa a janela do app se ele já roda, senão abre.
6. A UI informa a largura necessária (`{type: "layout", width}`); o Rust ajusta posição e tamanho das janelas e, quando configurado, o appbar.

### Janelas e camadas visuais

O WebView2 não faz blur do que está atrás da janela. Por isso o dock usa duas janelas topmost:

1. **Shelf** (janela Win32 nativa): blur do DWM (`DwmEnableBlurBehindWindow` com região arredondada) atrás do WebView. A tinta e o contorno são CSS (`tint` no config). `SetWindowCompositionAttribute` (acrílico) foi testado e descartado: ignora a região arredondada e deixa cantos quadrados. É a "prateleira" de vidro.
2. **Face** (janela `tao` com WebView2 transparente): fica logo acima da shelf no eixo Z, sem moldura e sem ativação, e desenha ícones, indicadores e animação. Os ícones ampliados podem subir acima da prateleira, como no macOS, porque a face é mais alta que a shelf.

Limite conhecido do MVP: a área transparente acima da prateleira, do tamanho da face, captura cliques. Mitigação na v1: região dinâmica da janela ou hit-test por camada.

### Config

Caminho: `%APPDATA%\Pomar\config.json` (ou `--config <caminho>`). Criado com padrão na primeira execução.

```json
{
  "dock": {
    "icon_size": 48,
    "max_scale": 1.5,
    "magnify_radius": 130,
    "bottom_margin": 8,
    "reserve_work_area": true,
    "auto_hide": false,
    "tint": "#1c1c1e73"
  },
  "pinned_folder": "%APPDATA%\\Pomar\\Pinned",
  "apps": [
    { "name": "File Explorer", "path": "%WINDIR%\\explorer.exe" },
    { "name": "Notepad", "path": "%WINDIR%\\notepad.exe", "args": "" }
  ],
  "show_running_unpinned": true
}
```

- `pinned_folder`: todo `.lnk` ou `.exe` nessa pasta vira item fixado, em ordem alfabética, antes da lista `apps`.
- Variáveis de ambiente (`%WINDIR%`, `%APPDATA%`, `%ProgramFiles%`) são expandidas.
- Itens cujo destino não existe são ignorados e registrados no log.

### Temas

MVP: um tema escuro com tinta configurável (`tint`). Estrutura pronta para v1: variáveis CSS (`--pomar-*`) em `dock.css`, um arquivo `themes/<nome>.json` que preenche essas variáveis, e `theme` na config. Tema também define raio de cantos, cor do indicador e tinta do acrílico, assim a barra superior e o launcher reutilizam o mesmo vocabulário.

### Estados e erros

- Ícone que falha: o dock mostra um ícone genérico próprio (SVG embutido) e segue.
- Config inválida: mantém a última config válida e escreve o erro em `%LOCALAPPDATA%\Pomar\pomar.log`.
- WebView2 ausente: mensagem de erro com o link do instalador oficial; o Windows 11 já traz o runtime.

### Segurança

- Sem rede, sem scripts remotos: o WebView só carrega recursos embutidos (`pomar://`).
- IPC aceita apenas mensagens JSON com `type` conhecido; `activate` só recebe ids que existem na lista atual (não executa caminho vindo da UI).
- O que é aberto sai do config do próprio usuário; não há execução de texto arbitrário vindo da página.
- Config é dado do usuário e não é executada como código.


## Fase 2: vidro, barra e Central de Controle

```
src/
  glass/       material de vidro: captura (BitBlt), desfoque, SDF, refração, especular, sombra; janela em camadas e thread por superfície
  bar.rs       barra superior: appbar no topo, geometria, auto-ocultar
  popover.rs   painel de vidro (Central de Controle e menus): posição, fade, fechar ao clicar fora ou Esc
  ui.rs        servidor do protocolo pomar://, criação das janelas WebView2, origem do IPC, CSP
  system/      leitura e ação: radios (Wi-Fi, Bluetooth), wifi (WLAN), audio, brightness, theme (tema e notificações), power, focus (app em foco)
ui/            dock.*, bar.*, popover.*, shared.css, icons.js
```

- **Cada superfície de vidro** (dock, barra, painel) é um par: uma janela Win32 em camadas, que recebe o vidro pronto, e uma janela WebView2 transparente por cima, com o conteúdo. As duas ficam fora da captura (`WDA_EXCLUDEFROMCAPTURE`).
- **Thread de vidro:** a cada 330 ms (33 ms durante animação) copia a região atrás da janela, calcula um hash, e só redesenha se o fundo, o tamanho ou os ajustes mudaram. Desfoca em meia resolução, sombreia cada pixel (refração perto da borda, saturação, tinta, especular, sombra) e entrega com `UpdateLayeredWindow`. O brilho médio do fundo decide `dark`/`light` (com histerese) e avisa a interface.
- **Qualidade `auto`:** mede o tempo de sombreamento (sem a captura) e desce de `high` para `balanced` e `simple` se a média passar de `glass.frame_budget_ms`.
- **Sistema:** uma thread MTA (`system::worker`) lê o estado e executa ações enviadas pela interface. Ações vão por JSON (`{type:"action", action, value}`) e passam por `system::parse_action`, que só aceita ações conhecidas. Páginas de Configurações abrem por nomes conhecidos (`system::settings_uri`), nunca por URI vinda da interface.
- **Depuração:** `--capturable` (janelas visíveis para capturas de tela), `--backdrop <png>` (usa uma imagem como fundo do vidro), `--dump-glass <pasta>` (salva o vidro renderizado), `--stats` (tempos no log), `--probe [--do <json>]` (estado e ação sem interface).

## Rodada 2: barra de tarefas, bandeja, ajustes e instalador

- **Sem botão na barra de tarefas.** O `tao` deixa `WS_EX_APPWINDOW` ligado nas janelas de vidro; `make_face` o limpa (`WS_EX_TOOLWINDOW` fica). A presença do app é só o ícone da bandeja (`tray.rs`, janela oculta própria com `Shell_NotifyIconW`).
- **Barra de tarefas do Windows (`taskbar.rs`).** Primeiro tenta `SHAppBarMessage(ABM_SETSTATE)` com auto-ocultar. Se a área de trabalho não mudar em cerca de 1,2 s (acontece no build 26300 testado), cai para `ShowWindow(SW_HIDE)` em `Shell_TrayWnd` e `Shell_SecondaryTrayWnd`, reaplicado a cada 500 ms. O estado original vai para `%LOCALAPPDATA%\Pomar\taskbar-state.json`. A restauração acontece ao sair, no hook de pânico, por um processo vigia (`--taskbar-watchdog <pid>`) quando o pai morre, e no início seguinte (`restore_if_stuck`). Limite: com a janela da barra oculta, o Explorer ainda reserva a faixa dela; janelas maximizadas param nela.
- **Ajustes ao vivo.** `App` guarda a `Config`; a janela de Configurações envia `set{key,value}`, `config::apply_setting` valida e limita, o layout é refeito e a gravação é adiada 350 ms (`save_sections` mescla no JSON existente, preservando `apps` e chaves desconhecidas, com escrita atômica). Mudanças vindas do arquivo são comparadas com o último estado gravado para não reverter um arrasto.
- **Dock em 3 bordas.** `appbar::Edge` tem 4 bordas; `placement::compute_dock` e `autohide` tratam todas. O front usa `html[data-edge]` para o layout vertical. A alça (`.sep`) redimensiona os ícones por arrasto.
- **Barra superior.** Material `veil`: sem refração, borda ou sombra, tinta leve e queda vertical de alfa; a opacidade vem de `bar.opacity`.
- **Instalador (`installer/`).** Crate `pomar-installer`, binário `pomar-setup`. O `build.rs` embute `target/release/pomar.exe` (ou `POMAR_PAYLOAD`). A interface é HTML em WebView2 (protocolo `setup://`), janela sem moldura com acrílico DWM. Mesmo exe vira desinstalador (`/uninstall`), copiando-se para `%TEMP%` para poder apagar a própria pasta, e agenda a remoção da cópia. Registro apenas em `HKCU` (`Uninstall\Pomar`, `Run\Pomar`). Ferramentas do sistema (`taskkill`, `cmd`) são chamadas pelo caminho absoluto em `System32`.
