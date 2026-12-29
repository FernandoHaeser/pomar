# Changelog

O formato segue o [Keep a Changelog](https://keepachangelog.com/) e as versões seguem o [SemVer](https://semver.org/). Português primeiro, [English below](#english).

## [Não lançado]

### Tema

- Novo `pomar.exe --import-theme <pasta> [--dry-run]` aplica um pacote de tema: dock, vidro e barra viram os valores do pacote (sempre passando por `sanitized()`) e os apps do pacote que existem no Windows viram os apps fixados do dock, na ordem do pacote. `--dry-run` imprime o plano (apps mapeados, pulados com o motivo, valores) e não altera nenhum arquivo. A importação grava numa só operação, guarda um snapshot imutável do `config.json` anterior (`config.import-<data UTC>-<nome>.json`) e atualiza o `config.json.bak`; se o `config.json` mudar entre a leitura e a gravação a importação recusa em vez de reverter a edição, membros desconhecidos nas seções são preservados; importar o mesmo pacote de novo dá o mesmo `config.json`. Pacote com `path`, arquivo extra, link simbólico (também na própria pasta, junção incluída) ou `theme.json` grande demais é recusado antes de qualquer gravação.

### Dock

- Novo estilo de ícone `dock.icon_style` (`original` por padrão, `glass` opcional), com a troca ao vivo em Configurações. No estilo vidro, o ícone vira um glifo claro sobre um azulejo de vidro: sete apps do sistema (Explorer, Terminal, Bloco de Notas, Configurações, Calculadora, Paint e Gerenciador de Tarefas), a Lixeira e o próprio Pomar usam glifos desenhados para o projeto; os demais ganham um glifo calculado a partir do ícone extraído, e voltam ao ícone original quando o resultado não fica legível. Um `icon_overrides` válido continua aparecendo como está, sem azulejo.
- Os glifos próprios seguem uma regra de procedência documentada em `docs/glyphs.md`: nada de arte da Apple, da Microsoft ou de marcas.

## [0.0.1-rc.1] - release candidate

Primeira release pública, publicada como pré-lançamento. Funciona e tem instalador próprio, mas ainda está em teste.

### Vidro líquido

- Material de vidro próprio: desfoque, refração na borda, brilho especular, sombra e adaptação ao fundo claro ou escuro.
- Aparência Automático, Claro ou Escuro, que acompanha o tema do Windows.
- Contraste mínimo de 4,5:1 em todo texto; menus, rótulos, popovers e Configurações usam o mesmo vidro.

### Barra de menu e Central de Controle

- Barra translúcida no topo com app em foco, menu Janela, relógio e itens de status (rede, volume, bateria, calendário).
- Central de Controle: Wi-Fi, Bluetooth, modo avião, Não Perturbar, tema escuro, brilho e volume.
- Auto-ocultar com deslizar e fade, com atraso configurável.

### Dock

- Ampliação com mola, indicador de app aberto, rótulos em vidro e posição embaixo, à esquerda ou à direita.
- Linha divisora que serve de alça para redimensionar os ícones; o dock cresce e encolhe com animação ao abrir e fechar apps.
- Fixar e desafixar pelo menu de contexto, arrastando o item para fora do dock ou soltando um `.exe` ou `.lnk` do Explorer sobre ele; apps da Store e empacotados são identificados pelo AppUserModelID.
- Reordenar por arrasto os fixados e também os apps abertos não fixados; a ordem é gravada no `config.json`.
- Auto-ocultar e reserva da área de trabalho.

### Sistema e instalador

- Sem botão na barra de tarefas (só bandeja); a barra do Windows é ocultada e a restauração é tentada ao sair, em falha (vigia) e no próximo início.
- Launcher com atalho global (intercepta a tecla Windows, Win+S, Win+Q e Ctrl+Esc por padrão; histórico local ligado por padrão) e preservação do layout dos ícones da área de trabalho. Veja a seção de privacidade do README.
- Em execução há até três processos `pomar.exe` (principal, auxiliar do teclado e vigia).
- Instalador e desinstalador próprios, por usuário, sem administrador, em português ou inglês, com modo silencioso (código de saída real). Só gravam a pasta de instalação em pasta vazia ou instalação anterior (atalhos, registro do usuário e `%APPDATA%\Pomar\config.json` ficam fora dela), pedem ao Pomar que saia em vez de encerrá-lo à força e incluem os avisos de terceiros (`THIRD-PARTY-NOTICES.txt`). Cada release traz o instalador, um `.zip` portátil e `SHA256SUMS.txt`.

### Limitações conhecidas

- Só Windows 11, no monitor primário. DPI testado em 100%, 125% e 150%; vários monitores e reinício do `explorer.exe` não foram testados.
- Em cerca de 3,2% das rajadas da tecla Windows o foco do SearchHost aparece de forma transitória; em cerca de 0,4% das capturas de teste o dock não apareceu.
- O comportamento com a tela de bloqueio não foi validado.
- A recuperação da barra de tarefas e dos ícones é um esforço: se todos os processos forem encerrados à força ou o PC desligar de repente, a barra pode ficar oculta até a próxima execução (`pomar.exe --restore-taskbar`).
- Ações da Central de Controle (tema, notificações, Wi-Fi, Bluetooth, volume, brilho) permanecem após fechar o Pomar.
- O fundo do vidro vem de captura de tela: vídeo protegido por DRM sai preto.
- Instalador e executável não são assinados; o SmartScreen pode avisar.

## English

### [Unreleased]

**Theme**
- New `pomar.exe --import-theme <folder> [--dry-run]` applies a theme bundle: dock, glass and bar take the bundle values (always through `sanitized()`), and the bundle apps that exist on Windows become the pinned dock apps, in the bundle order. `--dry-run` prints the plan (mapped apps, skipped apps with the reason, values) and changes no file. A real import writes in one operation, keeps an immutable snapshot of the previous `config.json` (`config.import-<UTC date>-<name>.json`) and refreshes `config.json.bak`; if `config.json` changes between reading and writing the import refuses instead of reverting the edit, unknown members inside the sections are preserved; importing the same bundle again gives the same `config.json`. A bundle with `path`, an extra file, a symlink (the folder itself included, junctions too) or an oversized `theme.json` is refused before any write.

**Dock**
- New icon style `dock.icon_style` (`original` by default, optional `glass`), switchable live in Settings. In glass style each icon becomes a light glyph on a glass tile: seven system apps (Explorer, Terminal, Notepad, Settings, Calculator, Paint and Task Manager), the Recycle Bin and Pomar itself use glyphs drawn for the project; every other app gets a glyph computed from its extracted icon, and falls back to the original icon when the result is not readable. A valid `icon_overrides` entry still shows as is, without a tile.
- The first-party glyphs follow a provenance rule documented in `docs/glyphs.md`: no Apple, Microsoft or brand artwork.

### [0.0.1-rc.1] - release candidate

First public release, published as a pre-release. It works and has its own installer, but it is still being tested.

**Liquid glass**
- Own glass material: blur, edge refraction, specular highlight, shadow and light/dark adaptation.
- Appearance Auto, Light or Dark, following the Windows theme.
- Minimum 4.5:1 contrast on all text; menus, labels, popovers and Settings share the same glass.

**Menu bar and Control Center**
- Translucent top bar with focused app, Window menu, clock and status items (network, volume, battery, calendar).
- Control Center: Wi-Fi, Bluetooth, airplane mode, Do Not Disturb, dark mode, brightness and volume.
- Auto-hide with slide and fade, with a configurable delay.

**Dock**
- Spring magnification, running indicator, glass labels, bottom, left or right position.
- Divider line that doubles as a resize grip; the dock grows and shrinks with animation as apps open and close.
- Pin and unpin from the context menu, by dragging an item out of the dock, or by dropping an `.exe` or `.lnk` from Explorer on it; Store and packaged apps are identified by AppUserModelID.
- Drag to reorder pinned apps and also open, unpinned apps; the order is stored in `config.json`.
- Auto-hide and work-area reservation.

**System and installer**
- No taskbar button (tray only); the Windows taskbar is hidden and restoration is attempted on exit, on crash (watchdog) and at the next start.
- Launcher with a global hotkey (takes over the Windows key, Win+S, Win+Q and Ctrl+Esc by default; local history on by default) and desktop icon layout preservation. See the privacy section of the README.
- Up to three `pomar.exe` processes run (main, keyboard helper and watchdog).
- Own installer and uninstaller, per-user, no administrator rights, Portuguese or English, silent mode (real exit code). They only write to an empty folder or a previous install, ask Pomar to quit instead of force-killing it, and ship the third-party notices (`THIRD-PARTY-NOTICES.txt`). Each release ships the installer, a portable `.zip` and `SHA256SUMS.txt`.

**Known limitations**
- Windows 11 only, primary monitor only. DPI tested at 100%, 125% and 150%; multiple monitors and `explorer.exe` restarts were not tested.
- About 3.2% of Windows-key bursts show a transient SearchHost focus; the dock was missing in about 0.4% of test captures.
- Lock-screen behavior was not validated.
- Taskbar and icon recovery is best effort: if every process is killed or the PC loses power, the taskbar can stay hidden until Pomar runs again (`pomar.exe --restore-taskbar`).
- Control Center actions (theme, notifications, Wi-Fi, Bluetooth, volume, brightness) persist after Pomar exits.
- The glass background comes from a screen capture: DRM-protected video renders black.
- Installer and executable are unsigned; SmartScreen may warn.
