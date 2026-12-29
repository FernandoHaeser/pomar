# Glifos próprios (modo de ícone vidro)

Os dez arquivos de `assets/glyphs/` são os glifos que o dock usa no modo `icon_style = "glass"` para os apps do sistema e para o ícone genérico. São desenhos originais do projeto, licenciados em Apache-2.0 junto com o código. Ficam embutidos no executável (`include_str!` em `src/builtin_icons.rs`); nunca são lidos de disco nem de pacote de usuário.

## Regras de desenho

- `viewBox="0 0 128 128"`; todo o desenho dentro de 16 a 112 (já contando a espessura do traço).
- `fill` e `stroke` só `#fff` ou `none`. A cor final vem do CSS (claro e escuro) e o relevo é feito por `filter`.
- Traço 8, pontas e juntas redondas. Sem gradiente, filtro, `<image>`, `href`, `<style>`, `<script>`.
- Elementos permitidos: `svg g path rect circle ellipse line polyline polygon`. O teste `every_first_party_glyph_passes_the_allow_list` em `src/builtin_icons.rs` falha para qualquer outro elemento, atributo fora da lista, `url(`, `href`, `script`, `style`, `image`, `foreignObject`, `<!ENTITY`, `<!DOCTYPE`, atributo `on*` ou cor diferente de `#fff` e `none`.

## Proveniência (gate de três camadas)

Nenhum glifo entra no repositório sem as três camadas. Estado em 2026-12-29:

| Camada | O que é | Estado |
| --- | --- | --- |
| 1. Construção registrada | A geometria de cada glifo está abaixo, com primitivas e coordenadas. Construídos a partir de retângulos, círculos, arcos e linhas; nenhuma imagem de terceiros foi aberta, traçada ou vetorizada. Autoria: assistente de IA (Claude) a pedido do dono, em 2026-12-29, revisada pelo dono | Feita |
| 2. Revisão cruzada de outra família de modelo | Modelo de outra empresa, sem o contexto da conversa, recebe o código-fonte dos SVG e responde se algum repete proporção, detalhe ou composição de ícones conhecidos da Microsoft ou da Apple. É evidência fraca: o modelo não vê o catálogo inteiro | Feita em 2026-12-29, com correções; ver "Registro da camada 2" |
| 3. Comparação humana do dono | Lado a lado, no PC dele, com o ícone equivalente do Windows 11 (sem importar arquivo): "é distinguível em proporção e detalhe? sim/não". Um "não" devolve o glifo para redesenho | **Pendente** (preencher a tabela abaixo) |

### Camada 3: respostas do dono

| Glifo | Distinguível do ícone do Windows 11? | Data |
| --- | --- | --- |
| explorer | pendente | |
| terminal | pendente | |
| notepad | pendente | |
| settings | pendente | |
| calculator | pendente | |
| paint | pendente | |
| task-manager | pendente | |
| recycle-bin | pendente | |
| pomar | não se aplica (símbolo da marca do próprio projeto) | |
| app | pendente | |

### Registro da camada 2

Rodada de 2026-12-29: revisão por modelo de outra família (Codex CLI, sem o contexto da conversa, só o código-fonte dos SVG), com o pedido "assuma que há pelo menos 3 defeitos graves; diga se cada glifo repete proporção, detalhe ou composição de ícones da Microsoft ou da Apple e cite qual".

- Semelhança **de composição** com metáforas convencionais, sem contorno idêntico estabelecido (o próprio revisor diz que não dá para julgar proporção exata só pelo código): pasta (explorer), terminal, engrenagem, calculadora, paleta, lixeira e janela. Essas metáforas são de uso comum e não são protegíveis como forma; mantidas.
- Semelhança **específica**: `task-manager` repetia a composição de um retângulo com traço de eletrocardiograma. **Redesenhado** como mostrador com ponteiro.
- Defeitos de geometria apontados e **corrigidos**: alça da lixeira quase fechada (2 unidades de abertura, agora 12); fileira de baixo da calculadora a 3 unidades da borda (agora 7,5); anel da engrenagem com 20 unidades de espessura contra 8 do traço (agora 14); abas do bloco de notas cruzando a borda da página (agora só acima dela); linha de base do terminal diferente da seta (agora iguais).
- Não corrigido de propósito: `pomar.svg` é preenchimento do símbolo da marca, não traço 8; o caule fica fino (3,4 unidades). Registrado como exceção.
Segunda rodada (2026-12-29, mesmo método, sobre o conjunto corrigido): o revisor não estabeleceu cópia de contorno ou proporção de nenhum glifo, repetiu que há vocabulário comum de metáforas (terminal, engrenagem, lixeira e janela são as mais genéricas) e disse não conseguir sustentar defeitos graves de geometria. Pontos menores levantados, todos **mantidos de propósito** e decididos pelo dono na camada 3: o anel da engrenagem pesa mais que o traço dos demais (14 contra 8 unidades); a base do mostrador do `task-manager` fica separada do arco; as abas do bloco de notas viram saliências curtas a 56 px; o teclado da calculadora não tem operadores; o caule do `pomar.svg` é fino e o glifo é preenchido (exceção já registrada). Nenhuma legibilidade a 56 px foi observada pelo revisor, que não viu imagens.

- Limite: o revisor não viu as imagens renderizadas nem o catálogo completo dos ícones de sistema; a camada 3 (dono) continua sendo a que decide.

## Geometria de cada glifo

Medidas de caixa feitas rasterizando a 512 px e lendo a caixa do alfa (4 unidades por unidade de desenho, resultado em unidades de `viewBox`).

| Arquivo | Primitivas | Caixa medida |
| --- | --- | --- |
| `explorer.svg` | contorno de pasta (arcos de raio 10, aba de 12 por 14 entre x 50 e 62) e uma linha em y 64, traço 8 | x 16 a 112, y 30 a 106 |
| `terminal.svg` | retângulo 88 por 72 raio 14, seta `M42 54 l16 12 -16 12`, traço `M68 78 h20` (mesma linha de base do fim da seta) | x 16 a 112, y 24 a 104 |
| `notepad.svg` | retângulo 64 por 78 raio 10, três abas curtas em x 48, 64 e 80 (de y 20 a 28), três linhas de texto em y 56, 70 e 84 | x 28 a 100, y 16 a 110 |
| `settings.svg` | oito retângulos 12 por 22 raio 3 girados de 45 em 45 graus ao redor de (64, 64) mais um anel de raio externo 34 e interno 20 (`evenodd`) | x 16 a 112, y 16 a 112 |
| `calculator.svg` | retângulo 64 por 88 raio 12, visor `M46 42 h36`, nove círculos de raio 4,5 em grade 3 por 3 (linhas em y 62, 77 e 92) | x 28 a 100, y 16 a 112 |
| `paint.svg` | contorno de paleta com seis curvas e quatro círculos de raio 6 | x 16 a 112, y 16 a 112 |
| `task-manager.svg` | mostrador: arco `M20 72 A44 44 0 0 1 108 72`, ponteiro `M64 72 L86 48`, cubo central (círculo de raio 7) e base `M32 100 h64` | x 16 a 112, y 24 a 104 |
| `recycle-bin.svg` | tampa `M28 44 h72`, alça `M52 44 V24 h24 v20`, corpo trapezoidal e duas barras verticais | x 24 a 104, y 20 a 106 |
| `pomar.svg` | os três caminhos do símbolo da marca (`branding/logo/symbol-mono-white.svg`, sem a prateleira) reescalados por `translate(1 2.8) scale(0.246)` | x 36 a 92, y 16 a 112 |
| `app.svg` | retângulo 88 por 76 raio 14, linha da barra de título em y 52, dois círculos de raio 4 | x 16 a 112, y 22 a 106 |

## Licença e limites

- Apache-2.0, como o restante do repositório. Nada de SF Symbols, Segoe Fluent Icons, ícones do Windows ou da Apple, nem de bibliotecas de ícones de terceiros (nem as de licença permissiva), na v1.
- Logos de marcas de terceiros nunca viram arquivo no repositório. No modo vidro, o glifo automático de um app de terceiros é calculado em tempo de execução, no PC do usuário, a partir do ícone do próprio executável dele, e não é redistribuído (mesma base da linha "Ícones dos apps no dock" de `docs/legal-notes.md`).
- Testes do algoritmo usam imagens geradas por código. Capturas de documentação mostram só os glifos próprios.
