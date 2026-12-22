# Launcher do Pomar

O launcher é uma janela de busca central, de vidro líquido, que abre por atalho global. Ele existe porque, com a barra de tarefas do Windows escondida, apertar a tecla Windows abria o menu Iniciar no canto da tela. Agora a tecla Windows pode abrir o launcher do Pomar.

Tudo roda localmente. Nenhum texto digitado é enviado a servidor algum. A linha "Pesquisar na web" só abre o navegador padrão quando o usuário a seleciona.

## Como usar

| Ação | Atalho |
| --- | --- |
| Abrir ou fechar | Alt+Espaço (configurável), ou tecla Windows sozinha |
| Navegar | Seta para cima e para baixo, ou Tab |
| Abrir o item | Enter |
| Abrir a pasta do item | Ctrl+Enter |
| Abrir o item de número N | Ctrl+1 até Ctrl+9 |
| Fechar | Esc, ou clicar fora |

O botão de lupa na barra de menus também abre o launcher.

## O que ele busca

- **Aplicativos:** atalhos do menu Iniciar (`ProgramData` e `AppData`) e aplicativos da Microsoft Store (`Get-StartApps`).
- **Arquivos e pastas:** usa o índice do Windows Search quando ele existe e, como reserva, um índice leve próprio de Desktop, Documentos, Downloads, Imagens, Vídeos e Músicas (profundidade até 5, até 80 mil entradas).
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

Com a opção ligada, um gancho `WH_KEYBOARD_LL` observa a tecla Windows. Se ela for solta sem que outra tecla tenha sido apertada durante o toque, o Pomar injeta uma tecla neutra (VK `0xE8`, marcada com `dwExtraInfo` próprio) para o Windows não abrir o menu Iniciar e então abre o launcher. Qualquer combinação (Win+X, Win+E, Win+D e as demais) passa intacta. Eventos com a marca do Pomar são ignorados. A opção é desligável em Configurações, na seção "Pesquisa".

Limites conhecidos: o gancho não vê teclas enviadas a janelas elevadas por outro nível de integridade em alguns casos, e outro programa com gancho de teclado pode interferir na ordem dos eventos.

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
- O vidro mostra por 2 a 3 quadros uma imagem antiga ao abrir, e acompanha o redimensionamento com atraso de até algumas centenas de milissegundos ao digitar muito rápido.
