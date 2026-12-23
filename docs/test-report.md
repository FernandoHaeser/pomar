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

## Rodada 2 (barra de tarefas, bandeja, ajustes, instalador)

Capturas: `docs/img/round2-scene-dune.png` (dock e barra), `docs/img/round2-dock.png` (recorte do dock) e `docs/img/round2-settings.png` (janela de Configurações). A imagem de referência de terceiros foi só olhada e não está no repositório.

### Automatizados

- `cargo test --workspace`: 59 testes do app e 19 do instalador passam. `cargo fmt --check` e `cargo clippy --workspace --all-targets -- -D warnings` sem avisos.

### Medido de verdade

- Barra de tarefas: sem botão do Pomar (`scripts/list-windows.ps1`, `appwindow=False`). Com o Pomar aberto a bandeja do Windows some; encerrar só o processo principal faz o vigia restaurar em até 3 s; `taskkill /im pomar.exe` (mata o vigia também) deixa o estado preso e `pomar.exe --restore-taskbar` restaura. `--taskbar-state` mostrou `tray_visible=true` ao fim de todos os testes.
- Neste build (26300, barra à esquerda) `ABM_SETSTATE`, `StuckRects3` e `SPI_SETWORKAREA` não surtem efeito; o que funciona é ocultar as janelas `Shell_TrayWnd` e `Shell_SecondaryTrayWnd`. A faixa de 48 px que o Explorer reserva continua reservada.
- Bandeja: menu e clique esquerdo (abre Configurações) por mensagens postadas à janela da bandeja. Configurações: posição à esquerda e auto-ocultar acionados com cliques reais e gravados no JSON. Alça do dock: arrasto real de 30 px mudou `icon_size` de 56 para 86 e gravou.
- Instalador em pasta isolada (`scripts/installer-sandbox.ps1`, com `APPDATA`/`LOCALAPPDATA` redirecionados): `/S /D=... /DESKTOP` saiu com 0 e criou arquivos, atalhos, chave `Uninstall`, chave `Run` e config; `/uninstall /S` removeu tudo, inclusive com o Pomar aberto (processo encerrado, barra restaurada) e apagou a própria cópia temporária. Após as correções finais a repetição passou sem sobras em `%TEMP%`.

### Não validado

- Vários monitores, DPI diferente de 100 %, barra do Windows no topo ou à direita, e o caminho de auto-ocultar por `ABM_SETSTATE` (só funciona em builds em que a chamada tem efeito).
- Reinício do `explorer.exe` com a barra oculta, e o `restore_if_stuck` na partida seguinte a uma falha real.
- Telas do instalador além de boas-vindas e final (licença, opções com o seletor de pasta, progresso, confirmação de desinstalação) e o idioma pt-BR não foram revisados visualmente. Na primeira execução da interface o instalador avançou até o fim após um único clique roteirizado; a causa não foi identificada.
- Assinatura de código: o instalador não é assinado, então o SmartScreen pode avisar.

## Segunda rodada do QA (23/12/2026)

- **Área útil na saída:** `original_work` guardava a área já reduzida pela barra e pelo dock do Pomar (`[48,36,1920,918]`) e a saída a reaplicava. Agora a área final é calculada pela geometria da barra nativa (monitor menos a faixa da barra), depois de liberar os appbars, com guarda de órfão (`work-guard.json`) e um único watchdog por processo. Medido: fluxo do QA (altura 36, ícones 72, margem 31, reserva do dock, ocultar a barra nativa desligar e ligar, WM_CLOSE) termina em `48,0,1872x1080`; encerrar o processo à força também restaura em 5 s.
- **Escala do Windows:** `scripts/set-scale.ps1 -Percent N` troca a escala pela API de configuração de vídeo (a mesma do Configurações). As janelas do Pomar não recebiam `WM_DPICHANGED`; a escala passou a vir do DPI efetivo do monitor, com uma vigia de 400 ms. Medido a 125% e 150%, ao vivo e na partida a frio: dock 772x193 e 928x231 (de 618x154), barra com 35 e 42 px, ampliação e rótulo dentro do vidro.
- **Vidro fora de lugar:** o quadro em renderização gravava a posição antiga (UpdateLayeredWindow) por cima da nova; agora a posição é relida antes de gravar. Resolve a barra sem escurecimento (relógio 1,2 para 7,7) e o vidro do dock abaixo da tela ao desligar o auto-ocultar ou trocar de borda.
- **Contraste:** o segmento selecionado e os inativos das Configurações subiram para 14,5 e 8,8 (eram 2,92 e 3,4); teste unitário cobre claro e escuro.
- **Win+X:** reposicionar dock e barra deixou de recolocá-las acima de menus do shell já abertos.
- **Limites medidos:** rajadas da tecla Windows e dock ausente na captura estão em `docs/launcher.md` e `docs/capture-compat.md`. Bloqueio e desbloqueio de sessão não foram validados.

## Terceira rodada do QA (23/12/2026): fluidez do dock

O dock mudava de largura de uma vez quando um app abria ou fechava (item novo cortado por um quadro, vidro saltando). Agora o vidro cresce e encolhe em 240 ms com saída suave, os ícones existentes deslizam para a nova posição e o ícone novo entra com fade e escala. A animação só vale para mudança de comprimento ao longo da borda, com a mesma borda e sem auto-ocultar; qualquer outro reposicionamento continua imediato.

Evidência por captura real (frames a cada 10 ms, 100%): abrir o Paint levou a borda esquerda do vidro de 204 para 180 px em cerca de 26 quadros, sem salto; fechar fez o caminho inverso em cerca de 15 quadros. Em 125% e 150% o dock em repouso aparece inteiro (último ícone, divisor e pontos de app aberto dentro do vidro), centralizado em 960 px e com a mesma margem inferior.

Limite conhecido: a troca de escala do Windows reorganiza os ícones da área de trabalho; a restauração do layout salvo desfaz isso.

## Quarta rodada do QA (23/12/2026): linha divisora do dock

A linha separadora já era uma alça (cursor de redimensionar, arrasto muda o tamanho dos ícones), mas estava mal ajustada: com altura de ícone mais 8 px e alinhada ao centro da faixa inteira do dock, ela ficava cerca de 7 px acima do centro dos ícones; não acompanhava a ampliação; e o arrasto aceitava tamanhos maiores do que cabem na tela, que o dock então encolhia por conta própria.

Agora a linha ocupa a mesma altura dos ícones, alinhada pela base como eles (portanto centralizada), com o traço a 72% dessa altura. Durante a ampliação ela se desloca para o meio entre os dois vizinhos e cresce com a média da escala deles, em qualquer borda. O arrasto aplica o novo tamanho na hora no próprio dock (sem esperar a volta do Rust) e o vidro acompanha a cada passo. Limites: mínimo de 32 px e máximo de 128 px, reduzido para o maior tamanho em que todos os itens ainda cabem na largura do monitor (o rótulo mostra o valor já limitado). Documentação de uso: arraste a linha para cima ou para baixo (dock embaixo) ou para os lados (dock lateral) para redimensionar; botão direito abre o menu do dock.

Evidência por captura real: em 100%, 125% e 150% a linha aparece centralizada nos ícones, move-se com a ampliação e o arrasto chega ao mínimo (32 px) e ao máximo permitido (103 px em 100%, 60 px em 150% com 14 itens) com o dock inteiro dentro da tela e centralizado. Sequência de quadros do arrasto: a borda direita do dock avança de forma contínua (cerca de 20 px a cada 6 quadros), sem saltos.
