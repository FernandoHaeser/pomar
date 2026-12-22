# Identidade visual do Pomar

Tudo aqui é original e licenciado sob Apache-2.0 junto com o restante do repositório (o nome "Pomar" não é licenciado para uso como marca, ver [notas legais](../docs/legal-notes.md)). Nenhum símbolo, ícone, fonte ou forma de produto de terceiros foi usado.

## Conceito

Um pomar é um lugar onde cada fruta tem o seu lugar e fica ao alcance da mão. É o que o Pomar faz com os apps do Windows: ficam enfileirados, visíveis e fáceis de colher.

O símbolo é uma **pera** apoiada numa **prateleira**:

- A pera tem pescoço estreito, corpo largo, caule curvo e uma folha para a esquerda. Foi construída a partir de dois círculos tangentes, sem mordida, sem entalhe no topo e sem folha para a direita, para não lembrar nenhuma marca de tecnologia.
- A barra âmbar embaixo é a prateleira do dock. Lê-se como "a fruta no seu lugar" e como "o app no dock".
- A pera é amarelo-esverdeada (fruta madura), a folha é verde-escura e a prateleira é âmbar (laranja quente), três cores que também organizam toda a paleta.

O logotipo de texto (wordmark) foi desenhado à mão com traço arredondado de espessura constante, formado só por linhas e arcos. Não é uma fonte convertida em curvas, então não depende de nenhuma licença de tipografia.

## Tom de voz

- **Direto e caloroso.** Frases curtas, em português do Brasil, sem jargão de marketing.
- **Honesto.** O projeto é alpha. Dizemos o que funciona, o que é plano e o que ainda falha.
- **Livre, não rival.** Falamos do que o Pomar faz, não do que outros produtos fazem de errado.
- **Sem exagero.** Nada de "revolucionário" ou "o melhor". Se der para mostrar, mostramos (captura, GIF, config).

## Slogan

- pt-BR: **O dock livre para o Windows 11.**
- en-US: **The free dock for Windows 11.**

"Livre" cobre as duas ideias: gratuito e de código aberto.

## Paleta

Cores de marca (mesmas nos dois temas):

| Nome | Hex | Uso |
| --- | --- | --- |
| Pera | `#C9DA4A` → `#5FA83A` | Corpo do símbolo (degradê) no tema claro |
| Pera clara | `#DDEB7A` → `#6CC25A` | Corpo do símbolo no tema escuro |
| Folha | `#1F6B35` / `#3E9B4F` | Folha e caule (claro / escuro) |
| Prateleira | `#E8912D` / `#F2B35A` | Barra do símbolo, destaques (claro / escuro) |

Tema claro:

| Papel | Hex | Contraste sobre o fundo |
| --- | --- | --- |
| Fundo | `#FBFAF4` (até `#E9F1DA` no degradê) | n/a |
| Texto | `#14201A` | 16,05:1 |
| Texto secundário | `#47564C` | 7,43:1 |
| Primária (links, destaques) | `#1F6B35` | 6,25:1 (5,62:1 sobre `#E9F1DA`) |

Tema escuro:

| Papel | Hex | Contraste sobre o fundo |
| --- | --- | --- |
| Fundo | `#0E1512` (até `#18291E`) | n/a |
| Texto | `#EEF3EA` | 16,43:1 |
| Texto secundário | `#A9B8AC` | 8,94:1 |
| Primária | `#8FD18A` | 10,27:1 (8,48:1 sobre `#18291E`) |
| Destaque quente | `#F2B35A` | 10,02:1 |

Painéis dos cartões e diagramas do README (escuros nos dois temas, para funcionar em qualquer fundo):

| Papel | Hex | Contraste |
| --- | --- | --- |
| Superfície / superfície 2 | `#14211A` / `#1B2D23` | n/a |
| Texto | `#EEF3EA` | 14,77:1 sobre a superfície |
| Texto secundário | `#A9B8AC` | 8,03:1 sobre a superfície, 7,01:1 sobre a superfície 2 |
| Lima | `#B7DC5A` | 10,62:1 |
| Âmbar | `#F2B35A` | 9,01:1 |

Todos os pares de texto acima passam em WCAG AA (mínimo de 4,5:1) e a maioria passa em AAA. Os valores foram calculados com a fórmula de luminância relativa da WCAG 2.1. O símbolo em si é um elemento gráfico de marca e não é usado como único portador de informação.

## Tipografia

- **Interface e documentos:** [Inter](https://rsms.me/inter/), licença SIL Open Font License 1.1 (livre para uso e redistribuição).
- **Código e config:** Cascadia Mono (OFL 1.1) ou a monoespaçada do sistema.
- **Fallback:** `Segoe UI`, `Roboto`, `Helvetica Neue`, `Arial`, `sans-serif`. As ilustrações do README declaram essa pilha; nenhum arquivo de fonte é carregado por URL. Quem não tem Inter vê a fonte do sistema, e os layouts têm folga para isso.
- **Não usar** fontes da Apple (SF Pro, New York) nem qualquer fonte sem licença de redistribuição.
- O nome "Pomar" nos logos não usa fonte: é traço desenhado (ver Conceito).

## Arquivos

Em `branding/logo/`:

| Arquivo | Uso |
| --- | --- |
| `symbol.svg` | Símbolo colorido para fundos claros |
| `symbol-dark.svg` | Símbolo colorido para fundos escuros |
| `symbol-mono.svg`, `symbol-mono-white.svg` | Uma cor só (preto-esverdeado e branco), para carimbos, impressão e bordados |
| `logo-horizontal.svg`, `logo-horizontal-dark.svg`, `logo-horizontal-mono.svg` | Símbolo + nome, em linha |
| `favicon.svg`, `favicon.ico`, `favicon-16.png`, `favicon-32.png`, `favicon-48.png` | Favicon (recorte justo do símbolo) |
| `icon-1024.svg`, `icon-1024.png`, `apple-touch-icon-180.png` | Ícone de app: símbolo claro sobre quadrado arredondado verde |
| `symbol-512.png` | Símbolo rasterizado, fundo transparente |

Para regenerar tudo: `cd scripts/assets && npm install && node generate.mjs && node render.mjs png`. Os SVG saem do gerador, então mudanças de paleta se fazem em `scripts/assets/lib.mjs`.

## Regras de uso

1. **Área de respiro:** deixe, em volta do logo, pelo menos a largura da folha do símbolo.
2. **Tamanho mínimo:** símbolo 16 px (use `favicon.svg`); logo horizontal 96 px de largura.
3. **Fundo:** versão colorida em fundo claro e `-dark` em fundo escuro. Em fundos de foto ou cores fortes, use a versão monocromática.
4. **Não faça:** esticar, girar, trocar as cores da pera, adicionar sombra ou brilho, retirar a prateleira, colocar o símbolo dentro de um círculo ou de um formato que lembre outra marca.
5. **Forks e produtos derivados:** podem usar o código sob Apache-2.0, mas devem trocar nome e logo, para não sugerir que são o projeto oficial.
6. **Terceiros:** nunca coloque o logo ao lado de logos de outras empresas de modo que sugira parceria ou endosso.
7. **Ícones na interface:** SVG com `currentColor`, nunca emoji.
