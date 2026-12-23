# Ícones da área de trabalho

## O que acontecia

Com o Pomar rodando, a barra superior (28 px) e o dock reservam área de trabalho. O Explorer recalcula a grade dos ícones a cada mudança da área de trabalho. Medido com `IFolderView2` (`pomar --dump-icons`), no PC do dono (1920x1080, ícones pequenos, alinhar à grade ligado, organizar automaticamente desligado):

| Estado | Área de trabalho | Espaçamento (x, y) | Primeiro ícone |
| --- | --- | --- | --- |
| Sem o Pomar | 48,0 a 1920,1080 | 78 x 82 | 71, 2 (11 linhas por coluna) |
| Pomar com a barra reservando | 48,28 a 1920,1080 | 78 x 85 | 71, 30 |

Além do espaçamento maior, durante a transição o Explorer reorganiza os ícones: com a grade nova eles passam a caber em menos linhas e vários foram parar longe, em colunas à direita (x=1319 a 1553). Ao sair, as posições ficavam presas à grade de 85 px, sem voltar ao layout original. A causa é a grade, o tamanho do ícone e o DPI não mudam.

## O que o Pomar faz agora

- **Preservar layout dos ícones** (Configurações > Desktop, ligado por padrão): ao iniciar, o Pomar lê posição e nome de cada ícone por `IFolderView2` e grava em `%LOCALAPPDATA%\Pomar\desktop-icons.json` junto com a área de trabalho e o PID. Uma thread acompanha a área de trabalho, espera 700 ms de estabilidade e reaplica as posições salvas com `SelectAndPositionItems`.
- **Ao sair** (menu, tray, launcher), depois de liberar a barra e restaurar a barra de tarefas do Windows, o Pomar espera a área de trabalho original voltar e reaplica o layout.
- **Se o Pomar morrer**, o processo vigia (`--taskbar-watchdog`) restaura os ícones depois de restaurar a barra do Windows. Se nem o vigia rodar, o layout salvo é restaurado no próximo início, quando o dono do arquivo não existe mais.
- **`pomar --restore-taskbar`** restaura barra e ícones.
- **Reservar área do desktop** (Configurações > Desktop, ligado por padrão): desligado, a barra e o dock não reservam área. A área de trabalho não muda, a grade fica em 82 px e os ícones nem se mexem, mas janelas maximizadas passam por baixo da barra e do dock.
- Desligar "Preservar layout" descarta o arquivo salvo e não reaplica nada. Ligar durante a execução vale a partir do próximo início, porque o layout original só é conhecido antes de reservar a área.

## Medido

- Com a preservação ligada: durante a execução 11 linhas por coluna, sem ícones espalhados (espaçamento 85 px, grade nova do Windows); ao sair pelo launcher, as 21 posições idênticas às de antes de iniciar.
- Morte forçada do processo principal com a reserva ligada: o vigia devolveu a área de trabalho e as 21 posições, espaçamento de volta a 82 px.
- Reserva desligada: área de trabalho e as 21 posições idênticas durante toda a execução.

Não validado: vários monitores, DPI diferente de 100%, "organizar automaticamente" ligado, ordenação por nome.

## Terceira rodada: mover um ícone reorganizava todos

- **Sintoma:** depois de mover um único ícone, os demais saíam do lugar e a primeira coluna sumia, com um vão de uma coluna (78 px) à esquerda.
- **Causa:** o Pomar devolve à área de trabalho a faixa da barra do Windows oculta (`SPI_SETWORKAREA` sem aviso, porque com aviso o Explorer a toma de volta), mas o Explorer continua reservando essa faixa (48 px) para a validação da grade dos ícones. Os ícones eram guardados a partir da origem 0, onde a primeira coluna fica fora do limite que o Explorer ainda respeita; ao soltar um ícone, o Explorer revalida a grade e empurra todos os ícones dessa coluna para a próxima coluna válida. Medido: com a área de trabalho em `0,28` e a lista em `-78,28`, soltar o NVIDIA App moveu 14 ícones; com a origem dos ícones em `48,28` só o ícone solto muda.
- **Correção:** a grade dos ícones usa a área que o Explorer ainda honra (`taskbar::shell_work_area`: monitor menos a faixa da barra nativa); janelas continuam usando a faixa recuperada. Além disso, as posições guardadas são atualizadas a cada 2 s com a área estável, para que mover um ícone durante a sessão não seja desfeito na saída (só espaçamento, alinhar à grade e organizar automaticamente continuam os do início). Ao sair, a área da lista volta à do Explorer.
- **Reinício do Explorer:** o Pomar detecta a nova barra do Windows, recadastra a reserva da barra e do dock e reaplica as posições. Medido: 21 ícones idênticos, área `0,28`.

## Quarta rodada: a primeira coluna começava a 48 px da borda

Sintoma: com a barra nativa escondida pelo Pomar, a primeira coluna de ícones ainda começava a cerca de 48 px da borda esquerda.

Origem do 48: a barra de tarefas desta máquina fica na borda esquerda e tem 48 px de largura. O Pomar a esconde e devolve a faixa com a área útil do sistema (SPI_SETWORKAREA silencioso), então `SPI_GETWORKAREA` e `GetMonitorInfo` já informam 0. Mesmo assim o Explorer recalcula a área da área de trabalho a partir da barra nativa. Medido: após `WM_SETTINGCHANGE` para a área de trabalho, a lista de ícones volta para 48. Ele também não aceita a barra recolhida: `ABM_SETSTATE` e o bit de ocultar automaticamente do registro não surtem efeito neste Windows, e mover a janela da barra ou enviar `ABM_SETPOS` com largura 0 é ignorado. Ícones salvos com origem 0 eram empurrados para a coluna seguinte no primeiro soltar.

Correção: o Pomar mantém as posições do jeito que o Explorer as valida (origem em 48) e desloca a própria janela da lista de ícones (`SysListView32`) 48 px para a esquerda, alargando-a pelo mesmo valor. A coordenada 48 da lista passa a ser a borda esquerda da tela, então nenhum ícone muda de posição na lista, o Explorer continua feliz com a grade e a primeira coluna encosta na borda. O mesmo vale para uma barra no topo. Barras à direita ou embaixo não precisam do deslocamento (ícones já ocupam a área da tela sem a faixa).

O deslocamento é reaplicado a cada 200 ms (cobre reinício do Explorer) e removido na saída, no encerramento por falha (vigia) e em `--restore-taskbar`, o que devolve a área que o Windows teria com a barra visível. Limite: a faixa de 48 px da borda direita passa a ser a área que o Explorer considera inválida; ícones soltos ali são encaixados na coluna anterior.
