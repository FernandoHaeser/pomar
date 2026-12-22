# Relatório de testes (fase 2)

Máquina: notebook com Windows 11 (build 26300), tela interna 1920x1080 a 100%, Intel UHD + NVIDIA RTX 3050 Laptop, Wi-Fi Intel AX201, Bluetooth, bateria. Taskbar do Windows à esquerda. Rust 1.100, `windows` 0.62, `wry` 0.58.

## Automatizados

- `cargo test`: 34 testes passam (renderizador do vidro: SDF, normais, desfoque, refração só nas bordas, qualidade `flat`, histerese claro/escuro, extensão de bordas, meia resolução; config; geometria do dock, da barra e do painel; ações do sistema e lista de páginas de Configurações; origem do IPC; parse do brilho; mesclagem de redes Wi-Fi; nome do app em foco).
- `cargo build` (debug) e `cargo build --release` (LTO): sem erros nem avisos. Executável release: cerca de 1,2 MB, com ícone e versão embutidos (confirmado por `FileVersionInfo` e `ExtractAssociatedIcon`).

## Controles testados de verdade

Cada controle foi acionado pela interface (clique real do mouse com `scripts/click.ps1`) e o resultado foi conferido fora da interface (`pomar.exe --probe`, `netsh`, registro). Todos voltaram ao estado original ao fim (Wi-Fi ligado e desconectado, Bluetooth desligado, volume 0,91, brilho 100, tema escuro, notificações ligadas).

| Controle | Resultado |
| --- | --- |
| Bluetooth liga/desliga | OK, rádio mudou (WinRT `Radio`) e o ícone da barra atualizou |
| Wi-Fi liga/desliga | OK (probe e modo avião) |
| Lista de redes Wi-Fi | OK: SSIDs, sinal, cadeado, "Saved" para perfil salvo |
| Conectar a rede salva | OK: `netsh` mostrou `connected` na rede salva |
| Desconectar | OK: `netsh` mostrou `disconnected` |
| Modo avião | OK: desliga Wi-Fi e Bluetooth, grava o estado anterior em `airplane.json`, e restaura ao desligar. É emulação por rádios: o indicador oficial do Windows não muda |
| Não Perturbar | O valor `ToastEnabled` do usuário mudou e voltou. Não verificado: se o Windows deixa de exibir banners na hora (não há API pública do Assistente de foco) |
| Tema claro/escuro | OK: `AppsUseLightTheme`/`SystemUsesLightTheme` mudaram e o broadcast foi enviado; voltou ao escuro |
| Volume | OK: slider 0,50 e 0,91 conferidos pelo Core Audio |
| Brilho (tela interna) | OK: 60 e 100 conferidos por WMI (cada ajuste leva cerca de 1 s por usar um PowerShell filho) |
| Menu Window (minimizar, zoom, restaurar, fechar) | Comandos validados com `--probe --do` numa janela de teste: minimizou, restaurou, maximizou, restaurou, fechou. Pela barra, o log confirma o envio do comando à janela em foco; o alvo "em foco" mudou durante os testes manuais, então o fluxo completo clique-menu-janela não foi confirmado numa janela de teste |
| Atalhos para Configurações | Código e lista de páginas testados por unidade; abrir página não foi exercitado de ponta a ponta para não mexer nas janelas do dono |
| Barra: relógio, app em foco, bateria, volume, ícones de estado | OK, vistos nas capturas; o nome vem de `FileDescription` do executável |
| Painel fecha com clique fora/Esc, fade, mola | Observado em uso; Esc não foi acionado por script |

## Vidro

- Verificado nas capturas em `docs/img/`: wallpaper escuro (aurora), claro (dune) e colorido (meadow). O modo claro/escuro troca sozinho (texto escuro sobre dune, claro sobre aurora).
- Captura ao vivo (sem `--backdrop`): validada com `--dump-glass`, que mostrou o vidro renderizado sobre o conteúdo real e sem realimentação (as janelas do Pomar saem da captura).
- Nas capturas de README o fundo do vidro vem do PNG do wallpaper (`--backdrop`), igual ao que está desenhado atrás. A captura ao vivo e a por imagem usam o mesmo renderizador.

## Medidas (release, 1920x1080, 100%)

CPU medida pelo tempo de processador de `pomar.exe` e dos processos WebView2 do Pomar, em 15 a 20 s. "Núcleo" é um núcleo lógico (a máquina tem 16).

| Cenário | `pomar.exe` | Todos os processos do Pomar | Memória (soma das working sets, com compartilhamento contado várias vezes) |
| --- | --- | --- | --- |
| Repouso (dock + barra) | 1,25 % de um núcleo | 1,38 % de um núcleo | cerca de 470 MB |
| Passando o mouse no dock (ampliação) | 0,70 % | 3,0 % | cerca de 480 MB |
| Abrindo e fechando a Central de Controle em laço | 2,17 % | 9,6 % | cerca de 500 MB |

- Tempo por quadro do vidro (inclui a captura de tela): dock 354x136 de 8 a 12 ms; barra 1904x62 de 7 a 15 ms; painel 432x428 de 13 a 25 ms. A captura (`BitBlt` do DC da tela, com `CAPTUREBLT`) responde por 3 a 10 ms; o sombreamento, por 2 a 6 ms. Em repouso são 3 quadros por segundo e só quando o fundo muda; em animação, até 30 por segundo, durante 250 a 500 ms.
- GPU: o contador `GPU Engine` do Windows ficou em 0 % para os processos do Pomar. O vidro é calculado na CPU e o WebView2 usa pouca GPU nesses cenários, mas o contador não é confiável para medir isso; considere o valor como "não medido com precisão".
- Os scripts `scripts/measure.ps1` e as opções `--stats` reproduzem as medidas.

## O que não foi testado

- DPI diferente de 100 % e monitores com escalas diferentes (o código usa pixels físicos e `scale_factor`, mas não foi exercitado).
- Vários monitores (barra e dock só no primário), monitor externo e brilho por DDC/CI (não implementado: só a tela interna, por WMI).
- Ausência de hardware: máquina sem Wi-Fi, sem Bluetooth ou sem bateria (o código esconde os itens sem rádio/bateria, mas não foi testado sem esses dispositivos).
- Conectar a rede nova com senha, conectar/desconectar dispositivo Bluetooth (sem API pública), pareamento.
- Efeito real de Não Perturbar sobre as notificações; efeito do modo avião sobre o indicador do sistema.
- Barra com auto-ocultar e dock com auto-ocultar na versão nova (a lógica foi generalizada para as duas bordas e coberta por testes de geometria, mas a animação não foi capturada).
- Taskbar no topo ou à direita, reinício do `explorer.exe`, sessão com vários usuários, bloqueio de tela, vídeo em tela cheia por cima do vidro.
- Wallpaper do sistema real: as capturas usam wallpapers de teste atrás do Pomar.
- A lista de redes Wi-Fi mostra nomes de redes vizinhas; as capturas do README não incluem essa tela.
