# Compatibilidade com captura de tela

## Problema

Com o Pomar aberto, o app da NVIDIA (Instant Replay, ShadowPlay e gravação de desktop) não gerava arquivo nenhum. O gravador captura o desktop inteiro e o Pomar mantinha janelas excluídas da captura.

## Causa

Todas as janelas do Pomar (vidro e rosto WebView) chamavam `SetWindowDisplayAffinity` com `WDA_EXCLUDEFROMCAPTURE` (valor 17). Era uma forma de evitar que a captura do fundo para o desfoque enxergasse o próprio vidro. Nenhuma janela cobre o monitor inteiro (barra 1920x28, vidro 1936x44, dock cerca de 538x148); o problema era só a afinidade.

## Prova

Gravação real com a NVIDIA (atalho Alt+F9, arquivos em `Videos\NVIDIA\Desktop`):

| Cenário | Arquivo gerado |
| --- | --- |
| Sem Pomar | sim (7,57 MB) |
| Pomar com afinidade 17 | não |
| Pomar com `--capturable` (afinidade 0) | sim |
| Pomar com `--no-bar`, ainda com afinidade | não |
| Build corrigido, sem afinidade | sim (7,4 a 7,6 MB) |

No build corrigido o `ffmpeg signalstats` mediu luma média 56,8 em 332 quadros, ou seja, o vídeo não é preto. A sonda DXGI (`pomar.exe --capture-probe --seconds 3`) leu 1920x1080 sem quadros pretos com Pomar fechado (42 fps) e aberto (87 a 117 fps).

## Correção

- Nenhuma janela do Pomar mantém afinidade de exclusão de forma permanente.
- Em 26300 o `BitBlt` sem `CAPTUREBLT` não omite mais janelas em camadas: o vidro capturava a si mesmo e as faces, gerando retroalimentação (o vidro saturava até virar azul sólido ou um arco-íris com as cores dos ícones do dock).
- A captura do fundo agora marca vidro e faces com `WDA_EXCLUDEFROMCAPTURE` apenas durante o `BitBlt` (sob um mutex global) e volta a `WDA_NONE` logo depois. Medido: gravação NVIDIA com afinidade permanente não gera arquivo; com a alternância gera (2 de 2 gravações, 7,5 MB).
- `scripts/glass-color.ps1` compara a cor média do fundo capturado (`--dump-glass` grava `<nome>-backdrop.png`) com a cor média do vidro na tela: fundo cinza neutro 21/21/21 resultou em vidro 62/62/62 (espalhamento entre canais 0,0).

## Custo conhecido da alternância

Enquanto a afinidade está em 17, gravadores e capturas de tela não enxergam as janelas do Pomar. Medido com 581 quadros ociosos de um recorte de tela: 4 quadros (0,7%) sem o dock, ou seja, cerca de 2 quadros por capturas espaçadas de 1,5 s. Para manter isso raro:

- O fundo é capturado numa área 48 px maior que o vidro e reaproveitado por 450 ms enquanto a animação roda e o vidro cabe na área capturada (mover, crescer, animar altura não recapturam).
- Em repouso a captura acontece a cada 330 ms enquanto o fundo muda e a cada 1,5 s quando ele fica estável (3 capturas iguais).
- `scripts/frame-sequence.ps1` registra quadros em sequência (com `-NoTrigger` mede o repouso; sem ele aciona Alt+Espaço e mede a abertura do launcher).

## Dock ausente em 0,9% das amostras (QA, 2026-12-23)

- **Investigação:** a ausência vem exatamente do `WDA_EXCLUDEFROMCAPTURE` aplicado durante o `BitBlt`: o DWM leva um ou dois quadros para aplicar e remover a afinidade, e uma captura externa que cai nesse intervalo (cerca de 20 ms) não vê a janela. `BitBlt` sem a exclusão captura o próprio vidro (retroalimentação), e a captura só do contorno não detecta mudanças sob o vidro, então a exclusão não pode ser eliminada sem prejudicar o desfoque. Reapresentar a janela depois da captura não ajuda: o quadro perdido é o da própria captura externa.
- **Mitigação aplicada:** com o fundo estável o intervalo de captura subiu de 1,5 s para 4 s, e a sondagem de tema do Windows passou a ocorrer a cada 400 ms sem capturar o fundo. Medido de novo com `scripts/frame-sequence.ps1 -NoTrigger` por 20 s: 10 de 2.872 amostras (0,35%) sem o ícone, contra 8 de 895 (0,89%) antes.
- **Limite:** não é possível chegar a zero com esta técnica. A gravação da NVIDIA continua sem perda (verificada antes e depois).
- **Segunda rodada do QA (23/12/2026):** 7 de 1.774 amostras (0,395%) sem o ícone, em 12,3 s a cerca de 144 amostras por segundo: são três capturas de 4 s, cada uma com uma lacuna de 2 a 3 quadros. Taxa igual à da rodada de desenvolvimento (0,35%) e menor que a anterior ao intervalo de 4 s (0,89%). Decisão: **mantida como limite conhecido**. Reduzir mais exigiria alongar o intervalo calmo, o que atrasaria o vidro ao mover janelas atrás dele; uma captura por eventos do sistema (mover, mostrar e ocultar janelas) permitiria 12 s ou mais e fica como próximo passo.

## Como testar

1. `scripts/pomar-windows.ps1` lista as janelas visíveis do Pomar; a coluna `affinity` deve ser 0 em todas (fora do instante da captura).
2. `pomar.exe --capture-probe --seconds 3` imprime quadros, luma média e quadros pretos (deve ser zero).
3. `scripts/nvidia-record.ps1` dispara a gravação de 3 s pelo atalho e informa o novo `.mp4`; confirme que não é preto.

## Não validado

Windows.Graphics.Capture não foi sondado diretamente, apenas DXGI e a gravação real da NVIDIA.
