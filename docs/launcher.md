# Launcher do Pomar

O launcher é uma janela de busca central, de vidro líquido, que abre por atalho global. Ele existe porque, com a barra de tarefas do Windows escondida, apertar a tecla Windows abria o menu Iniciar no canto da tela. Agora a tecla Windows pode abrir o launcher do Pomar.

Tudo roda localmente. Nenhum texto digitado é enviado a servidor algum. A linha "Pesquisar na web" só abre o navegador padrão quando o usuário a seleciona.

## Como usar

| Ação | Atalho |
| --- | --- |
| Abrir ou fechar | Alt+Espaço (configurável), tecla Windows sozinha, Win+S, Win+Q ou Ctrl+Esc |
| Navegar | Seta para cima e para baixo, ou Tab |
| Abrir o item | Enter |
| Abrir a pasta do item | Ctrl+Enter |
| Abrir o item de número N | Ctrl+1 até Ctrl+9 |
| Fechar | Esc, ou clicar fora |

O botão de lupa na barra de menus também abre o launcher.

## O que ele busca

- **Aplicativos:** atalhos do menu Iniciar (`ProgramData` e `AppData`) e aplicativos da Microsoft Store (`Get-StartApps`).
- **Arquivos e pastas (sem ícone extraído do arquivo, só o glifo genérico, para não ler atalhos ou `desktop.ini` não confiáveis):** usa o índice do Windows Search quando ele existe e, como reserva, um índice leve próprio de Desktop, Documentos, Downloads, Imagens, Vídeos e Músicas (profundidade até 5, até 80 mil entradas).
- **Configurações do Windows:** cerca de 40 páginas `ms-settings:` com nomes e palavras-chave próprios.
- **Calculadora:** expressões (`12*(3+4)/2`, `15% de 200` como `200+15%`, funções, `pi`), conversões de unidades (`10 km to mi`, `100 f to c`) e moedas com cotação fixa offline, marcada como aproximada. Enter copia o resultado.
- **Comandos do Pomar:** abrir configurações, mostrar ou esconder o dock, alternar o tema, Wi-Fi e Bluetooth, sair.
- **Web:** sempre a última linha, abre a busca no navegador padrão.
- **Histórico:** com a busca vazia, mostra os itens recentes. Itens usados com frequência sobem no ranking.

## Arquitetura

- `src/hotkey.rs`: thread com laço de mensagens, `RegisterHotKey` e o gancho opcional da tecla Windows.
- `src/launcher/`: `Engine` numa thread própria. `calc.rs` (parser e conversões), `rank.rs` (normalização, pontuação e uso), `index.rs` (apps e arquivos), `catalog.rs` (comandos e páginas de configuração), `winsearch.rs` (cliente do Windows Search).
- `src/launcher_window.rs`: janela de vidro centralizada a 18% da altura do monitor, com animação de 130 ms e fechamento ao perder o foco.
- `ui/launcher.*`: interface em WebView2.

A interface só conhece ids. O mapa `id → ação` fica no processo Rust, então a interface não consegue pedir para abrir um caminho arbitrário.

### Windows Search

Um processo PowerShell oculto e persistente (`%LOCALAPPDATA%\Pomar\winsearch.ps1`) consulta o índice por ADODB (`Search.CollatorDSO`). O texto é reduzido a letras, números, espaço, ponto, sublinhado e hífen antes de entrar na consulta, e a busca fica restrita ao perfil do usuário, sem `AppData`, pastas com ponto, `node_modules` e `target`. Só uma consulta fica em andamento por vez e a mais recente espera na fila, para digitação rápida não criar atraso acumulado. Os resultados chegam depois da lista local e a lista é republicada.

### Tecla Windows

Com a opção ligada, um gancho `WH_KEYBOARD_LL` observa a tecla Windows. Se ela for solta sem que outra tecla tenha sido apertada durante o toque, o Pomar injeta uma tecla neutra (VK `0xE8`, marcada com `dwExtraInfo` próprio) para o Windows não abrir o menu Iniciar e então abre o launcher. Win+S, Win+Q e Ctrl+Esc, que abririam a pesquisa e o menu Iniciar do Windows, são interceptados no mesmo gancho (a tecla é engolida e o launcher alterna). Qualquer outra combinação (Win+X, Win+E, Win+D e as demais) passa intacta. Eventos com a marca do Pomar são ignorados. A opção é desligável em Configurações, na seção "Pesquisa".

Limites conhecidos: o gancho não vê teclas enviadas a janelas elevadas por outro nível de integridade em alguns casos, e outro programa com gancho de teclado pode interferir na ordem dos eventos.

### Vidro

A thread de vidro é dona da geometria da janela de vidro do launcher: o retângulo alvo é aplicado junto com o bitmap em uma única chamada `UpdateLayeredWindow`, então posição, tamanho e conteúdo nunca ficam fora de sincronia. Ao abrir, a janela de vidro fica escondida até o primeiro quadro novo ficar pronto (acabou a imagem antiga por 2 a 3 quadros). A thread acorda na hora por `unpark` em vez de esperar o próximo ciclo. Ao crescer a lista, o vidro cresce primeiro e a janela com o conteúdo segue 30 ms depois, então o conteúdo nunca aparece sem vidro atrás.

## Privacidade

- Nenhuma consulta sai da máquina.
- O histórico fica em `%LOCALAPPDATA%\Pomar\launcher-usage.json` (contagem e data de uso por item, no máximo 500 itens) e pode ser desligado em Configurações.
- O índice de arquivos fica só em memória.

## Medições

Medido com entrada real (`SendInput`) e captura de tela a cerca de 143 quadros por segundo, com `scripts/interact-probe.ps1`:

| Evento | Primeira mudança | Estável |
| --- | --- | --- |
| Abrir (Alt+Espaço) | 55 a 80 ms | 100 a 120 ms |
| Fechar (Esc) | 30 a 60 ms | 75 a 95 ms |
| Digitar uma letra (apps) | 19 a 25 ms | 19 a 58 ms |
| Primeira letra após abrir | 22 ms | 49 ms |

A meta de menos de 50 ms de digitação até o resultado para aplicativos foi atingida. Resultados do Windows Search chegam em geral algumas centenas de milissegundos depois.

## O que foi validado

- Alt+Espaço abre e fecha; Esc fecha; clicar fora fecha.
- Enter abre aplicativos (Bloco de Notas) e a busca na web; Ctrl+Enter abre a pasta do arquivo no Explorer.
- Comando "Show or Hide Dock" esconde e devolve o dock.
- Tecla Windows sozinha abre o launcher sem abrir o menu Iniciar; Win+X continua abrindo o menu de atalhos do Windows.
- Calculadora: `12*(3+4)/2` dá 42.
- Histórico registrado após abrir um aplicativo.
- Testes unitários: calculadora, ranking, parser do atalho, filtro do Windows Search e índice.

## O que não foi validado

- Wi-Fi e Bluetooth pelo launcher (usam o mesmo código do Centro de Controle, mas não foram acionados para não mexer nos rádios da máquina).
- Alternar tema pelo launcher.
- Vários monitores e escalas de DPI diferentes de 100%.
- Desligar a tecla Windows nas Configurações com o Pomar em execução.
- Ctrl+Esc, Win+S e Win+Q foram testados com `SendKeys` e `SendInput`. O encadeamento de acordes rápidos do script de teste às vezes não chega ao gancho, o que não ocorre com `SendKeys`; teclado físico não foi testado.

## Segunda pressão da tecla Windows

Reproduzido com `scripts/winkey-probe.ps1` (entrada real por `SendInput`, com a struct `INPUT` de 40 bytes em x64). Cenários: Win, Win com 400 ms de intervalo, Win, Win com 80 ms, Win segurado por 1,5 s, Win depois de Esc.

- **Sintoma:** com o launcher aberto pela tecla Windows, a segunda pressão fechava o launcher mas abria o Menu Iniciar (janela "Search" do `SearchHost.exe` em primeiro plano). Com 80 ms de intervalo o launcher ainda ficava visível.
- **Causa:** enquanto a janela do launcher está em primeiro plano, o gancho `WH_KEYBOARD_LL` não recebe as teclas injetadas (os batimentos da thread do gancho continuavam, então a thread não estava travada). Sem ver a segunda pressão, o Pomar não conseguia engolir o toque e o Windows abria o Iniciar. A causa exata dentro do Windows não foi isolada. Também não foi possível testar com teclado físico.
- **Correção em três camadas:**
  1. O estado do toque virou `WinTracker`, uma máquina de estados com testes unitários (toque simples, repetição automática, combinações, modificadores). O toque é engolido de verdade: o Pomar retém o KEYUP real, injeta uma tecla neutra e só então injeta o KEYUP da tecla Windows, tudo marcado com `dwExtraInfo` próprio e em outra thread, para o gancho nunca ficar preso.
  2. A própria janela do launcher fecha ao receber Win solta sem outra tecla no meio (`ui/launcher.js`). Uma pressão de abrir logo depois de fechar (menos de 250 ms) é ignorada, para os dois caminhos não se anularem.
  3. Se o Menu Iniciar abrir mesmo assim, um `SetWinEventHook` de primeiro plano reconhece o `SearchHost.exe` ou o `StartMenuExperienceHost.exe` enquanto o launcher está aberto (ou fechou há menos de 600 ms), só com a tomada da tecla Windows ligada, e fecha o menu com Esc.
- **Resultado:** nos cenários Win,Win (400 ms), Win,Win (80 ms), Win segurado e Win depois de Esc, o launcher abre e fecha, o foco volta à janela anterior e nenhuma tecla fica presa. Nos dois cenários de segunda pressão o gancho estava cego e o Menu Iniciar foi fechado pela camada 3 (2 de 2).
- **Custo do gancho:** média de 0,8 µs e máximo de 3,4 µs por evento em 400 eventos digitados (`--stats`), longe do limite de 300 ms em que o Windows desativa ganchos lentos.
- **Combinações:** Win+X abre o menu de atalhos e Win+D mostra a área de trabalho sem abrir o launcher. Win+L e Win+número não foram acionados (travariam a sessão ou abririam apps); eles seguem o mesmo caminho de Win+X, em que qualquer tecla com a Win pressionada marca a combinação e deixa o evento passar, coberto por testes unitários.

## Rajadas da tecla Windows (QA, 2026-12-23)

- **Medição:** `scripts/winkey-bursts.ps1`, sementes 7 e 11. Antes: 3 em 200 (duas rajadas com o Iniciar visível por 0,6 s ou mais). Depois do reforço: 1 em 200 (seed 7) e 10 em 500 (seed 11, 3.747 toques, 9.496 chamadas), todas com o Menu Iniciar visível de 4 a 8 sondagens (cerca de 15 a 30 ms) e fechado em seguida. Nenhuma persistiu.
- **Reforço:** (1) o Esc que fecha o Iniciar agora é repetido (0, 60, 120, 200, 320, 500 e 800 ms) enquanto o primeiro plano continuar sendo `SearchHost`/`StartMenuExperienceHost`, porque o Esc injetado cedo demais é ignorado por um Iniciar que ainda carrega; (2) a janela de tolerância passou de 600 ms para 1,5 s e também conta a partir do último toque da tecla Windows, não só da última mudança de visibilidade do launcher; (3) a soltura real da tecla Windows é retida e reinjetada depois da tecla neutra quando a máscara ainda está na fila.
- **Limite:** meta de 0 em 1000 **não atingida** pela métrica do QA, que conta qualquer instante com o `SearchHost` em primeiro plano. O Iniciar ainda abre em cerca de 2% das rajadas e é fechado em até 30 ms; a causa de ele abrir nesses casos não foi isolada (hipótese: gancho cego com o launcher em primeiro plano, já descrita acima). Teclado físico não foi testado.

### Segunda rodada do QA (23/12/2026)

- **QA:** semente 7, 125 rajadas, 925 toques e 2.352 chamadas `SendInput`: 4 rajadas (3,2%) com o `SearchHost` em primeiro plano por 69 a 96 ms; nenhuma persistente.
- **Tentativa:** adicionar repetições do Esc em 25, 50 e 80 ms (além de 0, 60, 120...) para encurtar o caso em que o primeiro Esc é ignorado. Medido de novo com `scripts/winkey-bursts.ps1 -Bursts 125 -Seed 7`: 6 de 125 rajadas, com 2 a 5 sondagens de 3 ms em cinco delas e 26 sondagens (cerca de 80 ms) em uma. Sem ganho mensurável, **a mudança foi descartada** e os atrasos continuam 0, 60, 120, 200, 320, 500 e 800 ms.
- **Limite conhecido:** o instante em que o `SearchHost` ganha o primeiro plano antes do Esc fazer efeito (de 15 ms a cerca de 90 ms) não é evitável com o gancho atual, porque a ativação do Iniciar acontece no próprio processo do Windows. Nenhum caso deixa o Iniciar aberto.
