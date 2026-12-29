# Pacote de tema

Formato do pacote que o Pomar lê para importar um visual (medidas do dock, vidro, barra e lista de apps). Esta página define o formato; o leitor e validador em Rust está em `crates/pomar-core/src/theme.rs` e o esquema em `docs/theme-bundle.schema.json`.

## Princípios

- **Só configurações e a lista de apps.** O pacote nunca carrega ícones, imagens, papel de parede, SVG, caminhos, argumentos, comandos nem URLs. Os ícones dos apps vêm do `.exe` do próprio app no Windows ou do glifo de vidro do Pomar (`icon_source`).
- **O pacote é entrada não confiável.** Um tema baixado não pode executar nada nem apontar para arquivo algum. O programa que cada `source_id` abre é resolvido localmente pelo Pomar, nunca por dado do pacote.
- **Nada da Apple.** Ícones, papéis de parede e fontes da Apple não entram no pacote, no repositório nem em release (`docs/legal-notes.md`).

## Estrutura

Um pacote é uma **pasta** que contém exatamente um arquivo, `theme.json`, em UTF-8 sem BOM. Qualquer outro arquivo ou subpasta (inclusive `icons/`) faz o pacote ser recusado. A pasta é o formato da v1; não há `.zip` (o Pomar não tem dependência de compactação).

Exemplo completo em `themes/examples/pomar-default/theme.json`.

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
| `label` | texto | sim | 1 a 64 caracteres; sem caracteres de controle e sem `/`, `\`, `<`, `>` |
| `source_id` | texto | sim | id lógico do app de origem (ex.: `com.apple.finder`); 1 a 128 caracteres; começa com letra ou dígito; depois só letras, dígitos, `.`, `_`, `-` |
| `order` | inteiro | sim | 0 a 255; é a posição relativa no dock |
| `icon_source` | texto | não | `exe` (padrão) ou `glass_glyph` |

Regras que o esquema JSON não expressa e o leitor aplica: `order` único entre os apps, `source_id` único entre os apps, pasta só com `theme.json`, arquivo regular (nunca link simbólico ou pasta).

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

Recusado por campo desconhecido ou valor inválido: `path`, `args`, `command`, `icon`, `icons`, `wallpaper`, `url`, SVG, caminhos absolutos ou com `..`, `/`, `\` ou `:` em `name` e `source_id`.

## Arquivos de teste

- Esquema: `docs/theme-bundle.schema.json`.
- Casos compartilhados: `tests/fixtures/theme-bundle/cases.json` com pastas em `valid/` e `invalid/`. O teste Node (`tests/theme-bundle.test.mjs`) e o teste Rust (`crates/pomar-core/tests/theme_bundle.rs`) leem a mesma lista; cada caso inválido declara o código de erro que o leitor Rust devolve.
- Casos gerados na hora (arquivo grande demais, apps demais, pasta vazia, `theme.json` que é pasta ou link): descritos em `cases.json` com o campo `generated`.

## Códigos de erro do leitor

`io`, `not_directory`, `missing_theme_file`, `unexpected_entry`, `not_regular_file`, `file_too_large`, `invalid_json`, `unsupported_format_version`, `unknown_field`, `missing_field`, `invalid_value`, `too_many_apps`, `duplicate_order`, `duplicate_source_id`.
