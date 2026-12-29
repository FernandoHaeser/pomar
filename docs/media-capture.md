# Roteiro de captura de mídia para o README

Lista de capturas que o dono faz no Windows 11 para completar o README. Os arquivos atuais de `docs/img/` ficam como estão; nada abaixo existe ainda. Ao terminar, rode `tools/media/optimize.sh`, confira o tamanho e só então referencie as imagens nos dois README (`README.md` e `README.en.md`), com o mesmo arquivo nos dois.

## Preparação (uma vez)

| Item | Valor |
| --- | --- |
| Build | `pomar.exe` do commit que vai para a release (`make dev`, ou o `.exe` do CI de `main`) |
| Config | A de teste (`C:/pomar-teste/config.json`), com os apps padrão. Nunca use o `config.json` pessoal |
| Resolução e escala | Tela em 1920x1080 e escala 100%. Se a tela for maior, mude a resolução do Windows em vez de redimensionar depois |
| Região de captura | Tela inteira nas cenas (1920x1080); para GIF, recorte só a região útil (dock e arredores), no máximo 1280 px de largura |
| Wallpapers | Dois fundos de teste sem marca nem pessoa: um **claro** e um **escuro**. Pode usar os fundos já usados em `docs/img/scene-dune.png` (claro) e `scene-aurora.png` (escuro). Nunca use wallpaper da Apple, foto com direitos reservados nem o seu papel de parede pessoal. Use `pomar.exe --capturable --backdrop <wallpaper.png>` para o vidro usar a imagem como fundo |
| Ruído | Esconda ícones da área de trabalho, feche notificações, ative Não Perturbar, ponha a bandeja sem apps pessoais, sem nome de usuário visível |
| Ícones do dock | Apps genéricos do Windows (Explorer, Edge, Bloco de Notas, Calculadora, Paint, Terminal). Nada de app pessoal nem de cliente |
| Cursor | Cursor padrão do Windows, tamanho padrão |

## Ferramenta

**ScreenToGif** (recomendada para GIF) ou **ShareX** (para PNG e GIF).

- ScreenToGif: modo Gravador, quadro fixo na região recortada, 30 fps, depois Editor: remover quadros parados no início e no fim, "Salvar como" GIF com encoder Gifski (qualidade 80 ou mais) ou o padrão do ScreenToGif.
- ShareX: Captura > Região, ou Gravação de tela (GIF) com 30 fps; salvar em PNG para as cenas.
- Salve tudo em uma pasta de trabalho fora do repositório; só copie para `docs/img/` o que passar na lista de conferência abaixo.

## Regras para todo GIF

- Duração **menos de 8 s** por GIF, com laço (loop infinito).
- 30 fps na gravação; se passar de 1,5 MiB depois do `optimize.sh`, reduza para 20 fps ou a largura para 960 px.
- Começar e terminar em repouso (cursor fora do dock ou parado), para o laço não dar solavanco.
- Sem áudio, sem texto digitado que seja seu, sem notificação, sem bandeja com apps pessoais.
- Tamanho final de cada arquivo: **até 2 MiB** para GIF e **até 500 KiB** para PNG depois do `optimize.sh`.

## Capturas e GIFs

Nomes em minúsculas com hífen, em `docs/img/`. Cada item: fundo, o que mostrar, duração e arquivo de saída.

### PNG (cenas estáticas, 1920x1080, sem recorte)

| # | Arquivo | Fundo | O que mostrar |
| --- | --- | --- | --- |
| P1 | `glass-icons-light.png` | claro | Dock em `dock.icon_style: "glass"`, cursor parado fora do dock, barra de menu visível |
| P2 | `glass-icons-dark.png` | escuro | Mesma cena de P1 |
| P3 | `original-icons-light.png` | claro | Dock em `original`, mesma disposição de P1 (para comparar) |
| P4 | `icon-override-light.png` | claro | Um app com `icon_overrides` apontando para um PNG próprio (use um ícone feito por você ou genérico), os outros apps no estilo atual |
| P5 | `icon-override-dark.png` | escuro | Mesma cena de P4 |
| P6 | `launcher-light.png` | claro | Launcher aberto (`Alt+Space`) com uma busca de app digitada, por exemplo "calc" |
| P7 | `launcher-dark.png` | escuro | Mesma cena de P6 |
| P8 | `control-center-glass-dark.png` | escuro | Central de Controle aberta, com o dock em `glass` |

### GIF (menos de 8 s cada, recorte da região útil)

| # | Arquivo | Fundo | Roteiro |
| --- | --- | --- | --- |
| G1 | `dock-magnification.gif` | claro | Começa com o cursor fora do dock. Passa devagar da esquerda para a direita sobre todos os ícones (2 a 3 s) e volta em direção oposta; sai do dock. Mostra a ampliação com mola e os vizinhos se afastando. 5 a 7 s |
| G2 | `original-to-glass.gif` | escuro | Abre Configurações pelo menu da pera, muda **Icon style** de Original para Glass (a troca é ao vivo), deixa o dock visível 1 s, volta para Original no fim para fechar o laço. Mostrar o dock e a janela de Configurações no recorte. 6 a 8 s |
| G3 | `icon-override.gif` | claro | Com o `config.json` aberto ao lado (ou só o dock): adicionar uma entrada em `icon_overrides` e salvar; o ícone do app muda sem reiniciar; remover a entrada e salvar; o ícone volta. Recorte mostra dock e editor. 7 a 8 s |
| G4 | `control-center.gif` | escuro | Clica no ícone da Central de Controle na barra, o painel abre; liga e desliga o Não Perturbar; mexe no controle de brilho; fecha. Não ligue nem desligue Wi-Fi nem Bluetooth na gravação. 6 a 8 s |
| G5 | `launcher.gif` | claro | `Alt+Space`, digita "note", a lista filtra, seta para baixo, Enter abre o Bloco de Notas. Use só texto genérico. 5 a 7 s |

Depois de G1 a G5 gravados, o README ganha uma linha de GIFs logo abaixo da imagem principal; os PNG P1 a P8 substituem ou complementam as cenas atuais, a critério do dono.

## Depois da gravação

1. Copie só os arquivos aprovados para `docs/img/`.
2. `tools/media/optimize.sh docs/img/<arquivo>` (precisa de `gifsicle` para GIF e `oxipng` para PNG; se faltar a ferramenta de um tipo pedido, o script sai com código 3 e não altera nada). Instalar: `scoop install gifsicle oxipng` no Windows, `brew install gifsicle oxipng` no Mac.
3. O script só mexe nos arquivos ou pastas que você passar, e só dentro de `docs/img` e `docs/media`; recusa links simbólicos e arquivos com mais de um hard link (código 2). Cada arquivo é trocado de forma atômica, e só se o resultado for menor. `tools/media/optimize.sh --dry-run` lista o que seria processado sem alterar nada.
4. Confira tamanhos (limites acima) e abra cada GIF no navegador: tem laço, dura menos de 8 s, sem dado pessoal.
5. Referencie os arquivos em `README.md` e `README.en.md` (mesmos nomes, texto alternativo traduzido).

## Lista de conferência por arquivo

- [ ] P1 `glass-icons-light.png`
- [ ] P2 `glass-icons-dark.png`
- [ ] P3 `original-icons-light.png`
- [ ] P4 `icon-override-light.png`
- [ ] P5 `icon-override-dark.png`
- [ ] P6 `launcher-light.png`
- [ ] P7 `launcher-dark.png`
- [ ] P8 `control-center-glass-dark.png`
- [ ] G1 `dock-magnification.gif`
- [ ] G2 `original-to-glass.gif`
- [ ] G3 `icon-override.gif`
- [ ] G4 `control-center.gif`
- [ ] G5 `launcher.gif`
- [ ] Todos: menos de 8 s (GIF), até 2 MiB (GIF) e 500 KiB (PNG), sem dado pessoal, fundo sem direitos reservados
- [ ] Os dois README apontam para os mesmos arquivos
