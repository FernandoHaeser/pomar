# Roadmap

## MVP (Fase 1): dock

- [ ] Dock inferior sem borda, sempre acima, com blur (acrílico) e cantos arredondados
- [ ] Itens fixados lidos de uma pasta de atalhos e/ou da lista em `config.json`
- [ ] Ícones extraídos dos próprios apps
- [ ] Ampliação ao passar o mouse
- [ ] Indicador de app aberto
- [ ] Clique abre o app, ou ativa a janela se já estiver aberto
- [ ] Reserva de área de trabalho (appbar), opcional
- [ ] Auto-ocultar, opcional
- [ ] Menu de contexto (Abrir, Recarregar config, Abrir pasta de config, Sair)
- [ ] Recarga automática do config
- [ ] Build e execução documentados

Fora do MVP, de propósito: apps da Microsoft Store (UWP) como itens abertos corretos, arrastar para reordenar, miniaturas, vários monitores, executar na inicialização do Windows.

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
10. Instalador (MSI ou `winget`), binário assinado.

## Depois da v1

- **Barra de menu superior** (appbar no topo): nome do app em foco, relógio, bateria, rede, volume, bandeja resumida.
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
