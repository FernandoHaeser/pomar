# Relatório de interação: barra, painéis e dock

Objetivo: deixar a interação limpa e lisa (hover suave, abrir e fechar rápido, nada em branco, sem foco roubado). Todas as medidas abaixo usam entrada real (`SendInput`, movimento gradual com suavização, cliques com 45 ms, Esc com 60 ms) e captura de tela contínua de uma região, com `scripts/interact-probe.ps1`. O capturador roda a cerca de 140 amostras por segundo; um "quadro" aqui é uma amostra em que a imagem mudou (limiar de diferença média de 0,02 por canal). `gaps>25ms` conta intervalos acima de 25 ms entre quadros que mudaram durante uma animação, o que usamos como proxy de quadro perdido.

Como repetir: `scripts/run-shot.sh meadow "$PWD/shots/run/cfg.json"` e depois, por exemplo,
`powershell -File scripts/interact-probe.ps1 -Region "1480,0,440,620" -Steps "glide:1745,14,10,8;click;wait:700;esc;wait:600" -Strip frames.png`.
`scripts/foreground.ps1` imprime a janela em primeiro plano (usado para checar roubo de foco).

## Problemas achados e correções

| Problema | Antes | Depois |
| --- | --- | --- |
| Painel abria como caixa de vidro vazia e o conteúdo entrava em fases (desfoque, mola de 460 ms, cartões escalonados até 190 ms de atraso) | conteúdo estável só após cerca de 500 ms; 60 quadros alterados em 528 ms, 2 intervalos acima de 25 ms | abertura em 0,12 s de opacidade e 0,18 s de mola leve, sem filtro de desfoque nem escalonamento; estável em cerca de 60 ms depois do clique (medido 5 a 7 quadros), nenhum intervalo acima de 25 ms |
| Trocar de painel com outro aberto (por exemplo Bateria para Wi-Fi) deixava o vidro em branco para sempre: o Rust só chama `shown()` quando o painel estava oculto e o JS tirava a classe `open` | caixa vazia 1,5 s depois do clique (captura `docs/img/interaction-switch-wifi.png` mostra o resultado corrigido) | o painel mantém `open` e troca o conteúdo com um fade de 0,14 s |
| Vidro do painel subia em passos de 33 ms atrelados ao tick (30 quadros por segundo) e esperava até 330 ms para acordar | fade de cerca de 160 ms em degraus | fade por tempo decorrido (120 ms), tick de 16 ms enquanto anima e acordar imediato ao mudar a opacidade |
| Fechar: o vidro sumia em 150 ms enquanto a face esperava 150 ms | corte seco no último quadro | fade do vidro e da face em 130 ms |
| Esc era detectado por sondagem a cada 25 ms | com uma tecla sintética de menos de 1 ms (pior caso), 2 de 3 execuções não fecharam; teclas reais duram cerca de 50 ms | sondagem a cada 12 ms; com tecla de 60 ms fechou em 3 de 3 execuções |
| Alvos da barra: o item tinha 22 px de altura (altura da barra menos 6) | clique morto nas bordas de cima e de baixo | o item ocupa a altura toda da barra (mínimo 28 px de largura e a altura da barra, 28 px por padrão); a pílula visual é um pseudo-elemento com 3 px de margem |
| Hover claro quase invisível (9 % de preto) e pílula tocando a vizinha | pouco contraste | 12 % de preto, 2 px entre itens, pílula com easing de 160 ms e leve escala ao pressionar |
| Interruptores (Wi-Fi, Bluetooth) com 26 px de altura | alvo abaixo de 28 px | área de clique estendida em 3 px por lado (32 px) |
| Slider de brilho voltava ao valor antigo ao soltar até a próxima leitura do sistema | salto visível | override de 2,5 s como já existia para o volume |

## Medidas depois das correções

Máquina: Windows 11 build 26300, tela 1920x1080, vidro em qualidade `auto`.

- Hover em item da barra: o primeiro quadro alterado aparece de 0,2 a 9 ms depois de o cursor chegar; a pílula completa em cerca de 50 ms. Entre itens (movimento de 100 px) 7 a 12 quadros, maior intervalo 20 ms.
- Abrir Central de Controle por clique: primeiro quadro alterado 20 a 60 ms depois de soltar o botão (cerca de 65 a 105 ms depois de apertar), animação completa em cerca de 120 a 180 ms. Maior intervalo entre quadros 15 ms em 5 de 6 execuções, uma execução com 49 ms no troca-painel.
- Fechar por clique fora ou no botão da barra: 6 a 10 quadros, maior intervalo 15 ms, fim em cerca de 60 ms depois do clique.
- Fechar por Esc: primeiro quadro 4 a 9 ms depois da tecla, fim em cerca de 60 a 80 ms, maior intervalo 20 ms (uma execução com 28 ms).
- Dock: entrar no ícone responde em menos de 3 ms depois da chegada do cursor; varrer 300 px sobre os ícones gerou 79 a 80 quadros em 550 ms com maior intervalo de 8 a 14 ms e nenhum acima de 25 ms (ampliação com mola lisa). Sair do dock: 25 a 36 quadros, maior intervalo 8 a 17 ms.
- Slider de volume arrastado 184 px para a esquerda e de volta: 35 e 31 quadros, maior intervalo 22 e 28 ms (um intervalo acima de 25 ms por trecho, na amostragem do capturador).
- Foco: abrir a Central e trocar de painel não mudou a janela em primeiro plano (`scripts/foreground.ps1` antes e depois).

Antes das correções, a mesma varredura de abertura da Central mostrou 63 quadros em 528 ms (conteúdo ainda entrando) e 2 intervalos acima de 25 ms (55 ms no maior), e a troca de painel deixava o vidro vazio.

## Não validado

- Monitores de taxa diferente de 60 Hz, DPI diferente de 100 % e vários monitores.
- Latência real de hover no WebView2 abaixo da resolução do capturador (cerca de 7 ms por amostra).
- O painel do Wi-Fi mostra "Looking for networks…" por vários segundos neste notebook (a varredura é lenta no driver); não alterei a varredura.
- Cliques fora da barra durante o teste caíram na janela que estava embaixo; usei posições neutras, mas o clique fora não foi confirmado como "passa para a janela de baixo" em todos os casos.
- Menus do logo, do app e Window foram verificados só pelo comportamento geral dos painéis (mesmo código de abertura e fechamento).
- O launcher de pesquisa (próxima etapa) não faz parte deste relatório.
