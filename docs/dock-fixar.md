# Fixar e desafixar apps no dock

O dock tem três formas de mexer na lista de fixados, todas gravadas em `config.json` e válidas depois de reiniciar o Pomar.

## Como usar

1. Com o botão direito em um app aberto e não fixado, escolha **Manter no dock** (em inglês, **Keep in Dock**). O item passa para o grupo dos fixados e fica no dock mesmo depois de fechar o app.
2. Com o botão direito em um app fixado, escolha **Remover do dock** (**Remove from Dock**). Se o app está aberto, o item continua até o app fechar, agora no grupo dos não fixados. Se está fechado, o item some e o dock encolhe com animação.
3. Arraste um item fixado para fora do dock (para longe da borda da tela). Passando de cerca de 1,1 vez o tamanho do ícone o item esmaece, ganha um selo de remoção e o rótulo "Remover do dock"; soltar remove. Soltar antes desse limite apenas reordena.
4. Arraste um atalho (`.lnk`) ou um executável (`.exe`) do Explorer ou da área de trabalho para cima do dock. O dock ganha um contorno enquanto o arquivo está por cima, e soltar fixa o app.
5. Clique em um item fixado fechado abre o app; com o app aberto, traz a janela para frente. Um app fixado e aberto aparece uma vez só.

O item do Pomar (configurações) não pode ser removido pelo menu; use `show_pomar_item` no `config.json`.

O idioma do menu segue o idioma de exibição do Windows (português ou inglês). Para forçar, use `"language": "pt-BR"` ou `"language": "en"` no `config.json`; `"auto"` é o padrão.

## O que é gravado

- `apps`: a lista de fixados, em ordem de inclusão. Cada entrada tem `name`, `path`, `args` e, quando o app é empacotado (MSIX ou da Microsoft Store), `aumid`.
- `pinned_order`: a ordem escolhida ao arrastar. Itens novos entram no fim.
- `open_order`: a ordem dos apps abertos e não fixados (veja a seção abaixo).
- `unpinned`: chaves de apps que vêm da pasta `pinned_folder` e foram removidos pelo usuário. O Pomar nunca apaga arquivos da sua pasta de atalhos; ele só esconde o item. Fixar de novo remove a chave daqui.

## Apps abertos e não fixados

Os apps abertos que não estão fixados ficam depois do divisor e também podem ser reordenados arrastando, com os vizinhos deslizando como nos fixados. Regras:

- A reordenação vale só dentro da zona dos abertos: soltar sobre a zona dos fixados não fixa o app nem o move para lá, o item para no primeiro lugar dos abertos. Para fixar, use o menu ou arraste para o dock um `.exe` ou `.lnk`.
- Um app que abre entra no fim da lista dos abertos. Um app que fecha sai da lista e não deixa lugar reservado; se abrir de novo, volta para o fim.
- A ordem escolhida não muda sozinha: abrir ou fechar outros apps só adiciona ou remove os próprios itens, sem reembaralhar o resto.
- A ordem fica em `open_order` no `config.json`, com a mesma chave de identidade dos fixados (AppUserModelID ou caminho). Ao reiniciar o Pomar, os apps que continuam abertos mantêm a posição; quem não estiver aberto naquela hora é esquecido.
- Fixar um app aberto o tira dessa lista (ele passa para os fixados); desafixar o coloca no fim dos abertos.
- Um app com várias janelas conta como um item só; o item some quando a última janela fecha.

## Identidade de um app

Cada item tem uma chave estável, usada para ordenar, remover e evitar duplicados:

- Com `aumid` (AppUserModelID): `aumid:` mais o identificador em minúsculas. Vale para apps UWP e empacotados, e é a identidade que sobrevive às atualizações, que trocam o número da versão na pasta `WindowsApps`. O app abre por `shell:AppsFolder\<aumid>` e o ícone também vem de lá.
- Sem `aumid`: o caminho do executável, em minúsculas e com `\`. Variáveis como `%WINDIR%` são expandidas antes da comparação. Um executável dentro de `WindowsApps` também casa com o mesmo nome de arquivo fora dela.
- Atalhos `.lnk` soltos no dock são resolvidos para o alvo e os argumentos. Quando o atalho não tem alvo de arquivo (atalhos de apps da Store, por exemplo), o próprio `.lnk` é fixado.

O AppUserModelID de uma janela vem da propriedade da própria janela e, se faltar, do processo (`GetApplicationUserModelId`). Janelas de apps UWP, hospedadas pelo `ApplicationFrameHost`, agora aparecem no dock identificadas pelo AppUserModelID, com o título da janela como nome.

## Apps removidos

Um item fixado cujo alvo não existe mais (arquivo apagado, disco ausente, app desinstalado) não é mostrado, mas a entrada continua no `config.json` e uma linha "skip missing app" vai para o log. O critério é manter: se o disco voltar ou o app for reinstalado, o item reaparece no mesmo lugar. Para limpar de vez, apague a entrada de `apps`. Entradas com `aumid` contam como existentes enquanto o shell ainda conhece o identificador, mesmo que o caminho antigo tenha sumido.

## Limites conhecidos

- Soltar pastas, documentos ou arquivos `.url` no dock não faz nada; só `.exe` e `.lnk`.
- Soltar um atalho de um app da Store que aponta para `WindowsApps` fixa o caminho com versão; ele quebra quando o app atualiza. Para esses apps, prefira abrir o app e usar **Manter no dock**, que grava o AppUserModelID.
- Apps UWP sem janela visível ou suspensos (janela escondida pelo Windows) não aparecem como abertos.
- Fixar vem do alvo atual do item: se o mesmo executável serve a dois apps diferentes (por exemplo, hospedeiros genéricos), eles têm a mesma chave.
