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

## Como testar

1. `scripts/pomar-windows.ps1` lista as janelas visíveis do Pomar; a coluna `affinity` deve ser 0 em todas (fora do instante da captura).
2. `pomar.exe --capture-probe --seconds 3` imprime quadros, luma média e quadros pretos (deve ser zero).
3. `scripts/nvidia-record.ps1` dispara a gravação de 3 s pelo atalho e informa o novo `.mp4`; confirme que não é preto.

## Não validado

Windows.Graphics.Capture não foi sondado diretamente, apenas DXGI e a gravação real da NVIDIA.
