# Roadmap

## MVP (Fase 1): dock

- [x] Dock inferior sem borda, sempre acima, com blur (acrílico) e cantos arredondados
- [x] Itens fixados lidos de uma pasta de atalhos e/ou da lista em `config.json`
- [x] Ícones extraídos dos próprios apps
- [x] Ampliação ao passar o mouse
- [x] Indicador de app aberto
- [x] Clique abre o app, ou ativa a janela se já estiver aberto
- [x] Reserva de área de trabalho (appbar), opcional
- [x] Auto-ocultar, opcional
- [x] Menu de contexto (Abrir, Recarregar config, Abrir pasta de config, Sair)
- [x] Recarga automática do config
- [x] Build e execução documentados

Fora do MVP, de propósito: apps da Microsoft Store (UWP) como itens abertos corretos, arrastar para reordenar, miniaturas, vários monitores, executar na inicialização do Windows.

## Fase 2 (0.2): vidro líquido, barra de menu e Central de Controle

- [x] Material de vidro próprio (captura do fundo, desfoque, refração com dispersão, saturação, especular, sombra, adaptação claro/escuro, qualidade `auto`)
- [x] Barra de menu no topo como appbar: menu do Pomar, app em foco, menu Window (minimizar, zoom, restaurar, fechar), relógio, status, auto-ocultar
- [x] Central de Controle: Wi-Fi, Bluetooth, modo avião, Não Perturbar, tema, brilho, volume, atalhos para as Configurações
- [x] Ícone e versão embutidos no `.exe`
- [ ] Vários monitores (barra em cada tela), captura de fundo com Windows.Graphics.Capture/DXGI (menos CPU), DPI diferente de 100% validado
- [ ] Menus por aplicativo (exigiria UI Automation), widgets de mídia na Central de Controle

## v1

1. Reordenar e fixar/desafixar por arrastar e soltar; escrita de volta no config.
2. Dock com vizinhos que se deslocam e prateleira que cresce com a ampliação.
3. Região de clique dinâmica (a área transparente não captura cliques).
4. Apps da Store e `AppUserModelID` para agrupar janelas corretamente.
5. Pilhas de pasta (Downloads, Documentos) e lixeira.
6. Pré-visualização ao passar o mouse sobre app aberto (DWM thumbnails).
7. Vários monitores e dock em outras bordas (esquerda, direita).
8. Iniciar com o Windows (entrada em `HKCU\...\Run`, ligada por escolha do usuário).
9. Sistema de temas por arquivo.
10. Instalador próprio feito (Rust + WebView2). Falta: binário assinado e pacote `winget`.

## Depois da v1

- **Launcher estilo Spotlight**: hotkey global, apps + arquivos + calculadora.
- **Mission Control** via DWM thumbnails; troca de desktops virtuais com fallback.
- **Widgets** HTML na área de trabalho.
- **Esquema de cursores e sons** originais, reversível.
- **Tema de janelas** (cantos arredondados e Mica/Acrylic em janelas de terceiros por `DwmSetWindowAttribute`), como módulo opcional.
- Botões semáforo: só como experimento opcional e desligado por padrão, por exigir técnicas frágeis (ver `research.md`).

## Fora de escopo

- Substituir a tela de bloqueio.
- Substituir o `explorer.exe` como shell.
- Qualquer coisa que exija injeção de DLL por padrão, driver ou serviço com privilégio.
