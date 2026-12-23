# Changelog

O formato segue o [Keep a Changelog](https://keepachangelog.com/) e as versões seguem o [SemVer](https://semver.org/). Português primeiro, [English below](#english).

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

- Sem botão na barra de tarefas (só bandeja); a barra do Windows é ocultada e sempre restaurada ao sair, em falha e no próximo início.
- Launcher com atalho global e preservação do layout dos ícones da área de trabalho.
- Instalador e desinstalador próprios, por usuário, sem administrador, em português ou inglês, com modo silencioso. Cada release traz o instalador, um `.zip` portátil e `SHA256SUMS.txt`.

### Limitações conhecidas

- Só Windows 11, no monitor primário. DPI testado em 100%, 125% e 150%; vários monitores e reinício do `explorer.exe` não foram testados.
- Em cerca de 3,2% das rajadas da tecla Windows o foco do SearchHost aparece de forma transitória; em cerca de 0,4% das capturas de teste o dock não apareceu.
- O comportamento com a tela de bloqueio não foi validado.
- O fundo do vidro vem de captura de tela: vídeo protegido por DRM sai preto.
- Instalador e executável não são assinados; o SmartScreen pode avisar.

## English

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
- No taskbar button (tray only); the Windows taskbar is hidden and always restored on exit, on crash and at the next start.
- Launcher with a global hotkey and desktop icon layout preservation.
- Own installer and uninstaller, per-user, no administrator rights, Portuguese or English, silent mode. Each release ships the installer, a portable `.zip` and `SHA256SUMS.txt`.

**Known limitations**
- Windows 11 only, primary monitor only. DPI tested at 100%, 125% and 150%; multiple monitors and `explorer.exe` restarts were not tested.
- About 3.2% of Windows-key bursts show a transient SearchHost focus; the dock was missing in about 0.4% of test captures.
- Lock-screen behavior was not validated.
- The glass background comes from a screen capture: DRM-protected video renders black.
- Installer and executable are unsigned; SmartScreen may warn.
