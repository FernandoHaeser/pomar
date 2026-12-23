# Estresse da janela de Configurações

Script: `scripts/settings-stress.ps1` (usa a configuração de teste, nunca a do dono).

## O que o script faz

1. Abre e fecha a janela 50 vezes pelo item da marca no dock (fecha pelo botão X) e confere, a cada passo, que existe uma única janela e que o vidro ocupa exatamente o retângulo dela mais a margem.
2. Arrasta a janela por oito trajetos e confere o alinhamento após cada um.
3. Clica no item da marca três vezes com a janela aberta (não pode abrir uma segunda janela).
4. Move o controle de desfoque 25 vezes de ponta a ponta, o tamanho dos ícones 8 vezes (o dock refaz o layout com a janela aberta), alterna um interruptor 40 vezes e aciona Alt+Espaço seis vezes.
5. Confere que o processo continua vivo e que o vidro continua alinhado.

## Bugs encontrados

| Bug | Causa | Correção |
| --- | --- | --- |
| Vidro desalinhado da janela (conteúdo deslocado, vidro mostrando o fundo fora do painel) | O vidro só se movia por evento de movimento da janela; qualquer movimento sem evento (ou evento perdido) deixava os dois separados | O vidro lê o retângulo da janela a cada quadro (`follow_window`), sem depender de evento |
| Vidro com tamanho antigo depois de refazer o layout | Corrida entre o redimensionamento da janela e a atualização do vidro | A limpeza do alvo não acorda mais a thread do vidro antes do `SetWindowPos` |
| Esc não fechava a janela | A janela de Configurações não recebia foco do teclado | Passou a ser uma janela interativa e recebe foco ao abrir |
| Linhas sem cartão no tema claro | Cartão branco translúcido sobre vidro claro, sem contorno | Contorno escuro sutil no tema claro |

Resultado final: 50 de 50 ciclos, 8 de 8 arrastos, rajadas de controles e Alt+Espaço sem falhas.
