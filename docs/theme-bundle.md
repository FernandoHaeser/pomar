# Pacote de tema

Formato do pacote que o Pomar lê para importar um visual (medidas do dock, vidro, barra e lista de apps). Esta página define o formato; o leitor e validador em Rust está em `crates/pomar-core/src/theme.rs` e o esquema em `docs/theme-bundle.schema.json`.

## Princípios

- **Só configurações e a lista de apps.** O pacote nunca carrega ícones, imagens, papel de parede, SVG, caminhos, argumentos, comandos nem URLs. Os ícones dos apps vêm do `.exe` do próprio app no Windows ou do glifo de vidro do Pomar (`icon_source`).
- **O pacote é entrada não confiável.** Um tema baixado não pode executar nada nem apontar para arquivo algum. O programa que cada `source_id` abre é resolvido localmente pelo Pomar, nunca por dado do pacote.
- **Nada da Apple.** Ícones, papéis de parede e fontes da Apple não entram no pacote, no repositório nem em release (`docs/legal-notes.md`).

## Estrutura

Um pacote é uma **pasta** que contém exatamente um arquivo, `theme.json`, em UTF-8 sem BOM. Qualquer outro arquivo ou subpasta (inclusive `icons/`) faz o pacote ser recusado. A pasta é o formato da v1; não há `.zip` (o Pomar não tem dependência de compactação).

Exemplo completo em `themes/examples/pomar-default/theme.json`. Como aplicar: [Importar um pacote](#importar-um-pacote).

## Campos de `theme.json`

Todo objeto aceita só os campos listados abaixo; campo desconhecido recusa o pacote.

| Campo | Tipo | Obrigatório | Faixa ou valores |
| --- | --- | --- | --- |
| `format_version` | inteiro | sim | exatamente `1` |
| `name` | texto | sim | 1 a 48 caracteres; começa com letra ou dígito; depois só letras, dígitos, espaço, `.`, `_`, `-` |
| `dock` | objeto | não | ver abaixo |
| `glass` | objeto | não | ver abaixo |
| `bar` | objeto | não | ver abaixo |
| `apps` | lista | não | até 64 apps |
| `accent` | texto | não | `#rrggbb` minúsculo; reservado, a v1 do importador ignora |

`dock` (todos opcionais, mesmas faixas de `DockSettings::sanitized`):

| Campo | Tipo | Faixa |
| --- | --- | --- |
| `icon_size` | inteiro | 24 a 128 |
| `max_scale` | número | 1 a 2,5 |
| `magnify_radius` | número | 40 a 400 |
| `margin` | inteiro | 0 a 200 |
| `position` | texto | `bottom`, `left`, `right` |
| `auto_hide` | booleano | |
| `auto_hide_delay_ms` | inteiro | 0 a 2000 |
| `magnify` | booleano | |
| `show_indicators` | booleano | |

`glass` (opcionais, mesmas faixas de `GlassSettings::sanitized`):

| Campo | Tipo | Faixa |
| --- | --- | --- |
| `quality` | texto | `auto`, `high`, `balanced`, `simple`, `flat` |
| `mode` | texto | `auto`, `light`, `dark` |
| `intensity` | número | 0 a 1,5 |
| `blur` | número | 0 a 40 |
| `frost` | número | 0,3 a 1,8 |

`bar` (opcionais, mesmas faixas de `BarSettings::sanitized`):

| Campo | Tipo | Faixa |
| --- | --- | --- |
| `enabled` | booleano | |
| `height` | inteiro | 22 a 48 |
| `opacity` | número | 0 a 1 |

Cada item de `apps`:

| Campo | Tipo | Obrigatório | Regra |
| --- | --- | --- | --- |
| `label` | texto | sim | 1 a 64 caracteres; sem caracteres de controle (C0 U+0000 a U+001F, DEL e C1 U+007F a U+009F), sem separadores de linha (U+2028, U+2029), sem marcas e sobreposições de direção (U+061C, U+200E, U+200F, U+202A a U+202E, U+2066 a U+2069) e sem `/`, `\`, `<`, `>` |
| `source_id` | texto | sim | id lógico do app de origem (ex.: `com.apple.finder`); 1 a 128 caracteres; começa com letra ou dígito; depois só letras, dígitos, `.`, `_`, `-` |
| `order` | inteiro | sim | 0 a 255; é a posição relativa no dock |
| `icon_source` | texto | não | `exe` (padrão) ou `glass_glyph` |

Regras que o esquema JSON não expressa e o leitor aplica: nome de membro repetido no mesmo objeto recusa o pacote (também quando escrito com escape, como `"format\u005fversion"`, e em qualquer profundidade), `order` único entre os apps, `source_id` único entre os apps, pasta só com `theme.json`.

`theme.json` precisa ser arquivo regular. O leitor abre o arquivo uma única vez, sem seguir link simbólico nem ponto de reanálise (`O_NOFOLLOW` e `O_NONBLOCK` no Unix, `FILE_FLAG_OPEN_REPARSE_POINT` no Windows), confere no handle aberto que é arquivo regular e que cabe no limite, e lê desse mesmo handle. Link, FIFO, dispositivo e pasta são recusados sem bloquear. A própria pasta do pacote não pode ser link simbólico nem junção (qualquer ponto de reanálise no Windows): o leitor confere o último componente com `symlink_metadata` antes de abrir, sem barra final ou `.` que escondam o link, e recusa com o código `linked_directory`. Os diretórios acima da pasta continuam confiados (muitos sistemas têm links legítimos ali, como `/var` no Mac e pastas redirecionadas para o OneDrive no Windows); o leitor não protege contra quem os troca depois que o dono escolhe a pasta.

## Limites

| Limite | Valor |
| --- | --- |
| Tamanho de `theme.json` | 64 KiB (65536 bytes), verificado antes e durante a leitura |
| Apps | 64 apps |
| `name` | 48 caracteres |
| `label` | 64 caracteres |
| `source_id` | 128 caracteres |
| `order` | 255 |
| Entradas na pasta | 1 (`theme.json`) |

Comprimentos contam caracteres Unicode, não bytes. Inteiros aceitam `56` e `56.0`, mas não `56.5`. Valores fora da faixa recusam o pacote (não são ajustados em silêncio).

## O que o pacote nunca contém

Recusado por campo desconhecido ou valor inválido: `path`, `args`, `command`, `icon`, `icons`, `wallpaper`, `url` e SVG. `name` e `source_id` só aceitam letras ASCII, dígitos e `.`, `_`, `-` (e espaço em `name`), começando por letra ou dígito; por isso `/`, `\`, `:` e nomes começados por ponto são recusados. Sequências como `a..b` são aceitas porque esses campos nunca viram caminho de arquivo.

## Exportador no Mac

`tools/mac/export-theme.mjs` lê as preferências do Dock e a lista de apps fixados e grava uma pasta com só `theme.json`. Não exporta ícones, papel de parede, cor de destaque, vidro nem barra.

```sh
node tools/mac/export-theme.mjs --name "Meu Dock" [--out <pasta>] [--no-finder]
```

- Saída padrão: `themes/local/<nome-em-minusculas>/`, ignorada pelo git. A pasta precisa não existir ou estar vazia; nada é sobrescrito.
- Só quatro dados saem de cada app fixado: `label` (de `file-label`, sem os caracteres proibidos e cortado em 64), `source_id` (de `bundle-identifier`) e `order`. Caminhos, URLs e usuário do Mac nunca são lidos.
- O Finder não aparece na lista de fixados do Mac; o exportador o insere na posição 0 (use `--no-finder` para não inserir).
- Mapeamento do Dock, sempre ajustado às faixas deste formato: `tilesize` vira `icon_size`; `magnification` vira `magnify`; `largesize` ÷ `tilesize` (64 se faltar) vira `max_scale`, só com a ampliação ligada; `orientation` vira `position`; `autohide` vira `auto_hide`; `autohide-delay` (segundos) vira `auto_hide_delay_ms`; `show-process-indicators` vira `show_indicators`. Chave ausente no Mac (valor de fábrica) fica de fora do pacote. `magnify_radius` não existe no Mac e nunca é exportado.
- Falha ao executar `defaults` ou `plutil` (permissão negada, tempo esgotado, programa ausente) encerra o comando com código 2 e uma mensagem, sem gravar nada. Só a ausência de uma chave (valor de fábrica) conta como "não definido"; lista de apps fixados ausente vira lista vazia, falha de leitura nunca.
- Antes de gravar, o texto de `theme.json` passa pelo validador do `pomar-core` (`cargo run -p pomar-core --bin validate_theme`, lê o JSON da entrada padrão). Pacote recusado, ou validador que não roda (sem `cargo`), encerra com código 2 sem criar arquivo. Exige o toolchain Rust no Mac.
- Item sem `bundle-identifier` válido, repetido ou além do 64º é pulado e listado no relatório que o comando imprime.
- `--input <arquivo.json>` usa dados já coletados (`prefs` e `persistentApps`) no lugar do Mac; é o que os testes usam.

## Mapa de apps e resolução local

`assets/app-map.json` liga o `source_id` de um app do Mac a nomes do equivalente no Windows (`windows_names`, em ordem de preferência, em inglês e pt-BR). Lista vazia significa que o app não tem equivalente (Launchpad, FaceTime). A tabela é dado embutido no executável; o leitor e o casamento estão em `crates/pomar-core/src/app_map.rs`.

- O pacote só fornece `source_id` e `label`. Os dois servem apenas para escolher um item da lista de apps instalados na própria máquina (atalhos do Menu Iniciar e apps da Loja); o pacote nunca fornece caminho, argumento ou comando.
- Casamento por nome normalizado (minúsculas, sem acento, só letras e dígitos). Com entrada na tabela vale a tabela, na ordem dos nomes; sem entrada, vale o `label`.
- App pulado sai com o motivo: `no_equivalent`, `not_installed`, `ambiguous` (dois apps instalados diferentes com o mesmo nome) ou `duplicate_target` (dois apps do Mac apontariam para o mesmo app do Windows; o de menor `order` fica).
- `pomar.exe --resolve-theme <pasta>` lê o pacote com o leitor validador, resolve contra o Windows local e imprime cada app, o motivo dos pulados e a taxa de acerto. Só lê; não altera configuração nem arquivo algum. Sem a pasta, imprime o uso e sai com código 2 antes de iniciar o app; pacote recusado sai com código 1. Um app instalado que aparece no Menu Iniciar e na Loja com o mesmo título conta uma vez, como no índice do lançador. O Pomar é um app de janela: redirecione a saída (`pomar.exe --resolve-theme <pasta> | Out-String` no PowerShell) ou use o build de debug.

## Importar um pacote

`pomar.exe --import-theme <pasta> [--dry-run]` aplica o pacote ao `config.json` (o de `%APPDATA%\Pomar\` ou o de `--config <arquivo>`). Sem a pasta, imprime o uso e sai com código 2 antes de iniciar o app; pacote recusado ou falha de gravação sai com código 1. Como o Pomar é um app de janela, redirecione a saída (`| Out-String` no PowerShell) ou use o build de debug.

- **Recusa antes de gravar:** o pacote passa pelo leitor validador antes de qualquer outra coisa. Campo `path` (ou qualquer campo desconhecido), arquivo ou pasta além de `theme.json`, link simbólico, pasta do pacote que é link simbólico ou junção (ponto de reanálise), `theme.json` acima de 64 KiB ou valor fora da faixa saem com `theme bundle refused: ...` e nenhum arquivo é tocado.
- **`--dry-run`:** imprime o plano (valores de dock, vidro e barra, cada app mapeado com o programa do Windows escolhido, cada app pulado com o motivo, taxa de acerto) e termina com `dry run: no file was changed`. Só lê o `config.json`: não cria, não migra e não grava nada.
- **O que muda:** `dock`, `glass` e `bar` recebem só os campos que o pacote define, já ajustados por `sanitized()`; os outros campos e qualquer membro desconhecido dentro dessas seções ficam como estão, e uma seção que o pacote não toca nem é criada. Os apps que acharam equivalente viram os apps fixados do dock (`apps` e `pinned_order`), na ordem do pacote, e saem da lista de ocultos (`unpinned`). Se nenhum app casar, os apps do dock ficam como estão. Atalhos que estão na pasta `Pinned` não são alterados. Ícones, atalhos da área de trabalho, caminhos e `icon_overrides` não são tocados: o pacote v1 não carrega ícones (o `icon_source` de cada app é lido, mas ainda não muda o dock).
- **Uma gravação só:** tudo vai para o `config.json` em uma única troca atômica pelo mesmo caminho de gravação das Configurações. O plano parte do texto exato do `config.json` lido no começo; se o arquivo mudou antes da gravação (por exemplo, o Pomar aberto salvou uma margem ou a lista de apps ocultos), nada é aplicado, nenhum snapshot fica e o comando sai com código 1 e `config.json changed while the import was being prepared; run the import again`. Rode de novo: o plano é refeito sobre o arquivo novo e a edição é preservada.
- **Snapshot imutável:** antes da gravação, o `config.json` anterior é copiado, byte a byte, para `config.import-<AAAAMMDD>T<HHMMSS>Z-<nome>.json` na mesma pasta (hora UTC; `<nome>` é o nome do pacote reduzido a letras minúsculas, dígitos, `-` e `_`, no máximo 32 caracteres, então nunca sai da pasta). O arquivo é criado só se não existir; duas importações no mesmo segundo ganham `-1`, `-2`... e nenhum snapshot é sobrescrito. O `config.json.bak` também passa a guardar a versão anterior, mas é sobrescrito a cada gravação do Pomar; o snapshot não. Se não havia `config.json`, não há snapshot.
- **Idempotente:** importar o mesmo pacote duas vezes dá o mesmo `config.json` (a segunda importação ainda cria um snapshot, com o resultado da primeira).
- **Restaurar:** com o Pomar aberto ele recarrega o arquivo quando ele muda; feche-o antes se quiser evitar que uma gravação dele no meio atrapalhe. Escolha o snapshot que quer (`dir %APPDATA%\Pomar\config.import-*.json`) e copie-o de volta: `Copy-Item "$env:APPDATA\Pomar\config.import-20261229T120000Z-meu-dock.json" "$env:APPDATA\Pomar\config.json"`. O comando que a importação imprime já traz os dois caminhos. Para desfazer só a última gravação, copiar o `config.json.bak` também serve.

## Arquivos de teste

- Esquema: `docs/theme-bundle.schema.json`.
- Casos compartilhados: `tests/fixtures/theme-bundle/cases.json` com pastas em `valid/` e `invalid/`. O teste Node (`tests/theme-bundle.test.mjs`) e o teste Rust (`crates/pomar-core/tests/theme_bundle.rs`) leem a mesma lista; cada caso inválido declara o código de erro que o leitor Rust devolve.
- Casos gerados na hora (arquivo grande demais, apps demais, pasta vazia, `theme.json` que é pasta ou link): descritos em `cases.json` com o campo `generated`.

## Códigos de erro do leitor

`io`, `not_directory`, `linked_directory`, `missing_theme_file`, `unexpected_entry`, `not_regular_file`, `file_too_large`, `invalid_json`, `duplicate_key`, `unsupported_format_version`, `unknown_field`, `missing_field`, `invalid_value`, `too_many_apps`, `duplicate_order`, `duplicate_source_id`.
