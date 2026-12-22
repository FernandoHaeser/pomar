<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/banner-dark.svg">
    <img alt="Pomar: o dock livre para o Windows 11" src="docs/assets/banner-light.svg" width="100%">
  </picture>
</p>

<p align="center">
  <a href="LICENSE"><img alt="Licença Apache-2.0" src="docs/assets/badge-license.svg"></a>
  <img alt="Plataforma Windows 11" src="docs/assets/badge-platform.svg">
  <img alt="Feito em Rust" src="docs/assets/badge-rust.svg">
  <img alt="Status alpha" src="docs/assets/badge-status.svg">
</p>

<p align="center">
  <a href="#o-que-é">O que é</a> ·
  <a href="#recursos">Recursos</a> ·
  <a href="#instalação">Instalação</a> ·
  <a href="#configuração">Configuração</a> ·
  <a href="#roadmap">Roadmap</a> ·
  <a href="#como-contribuir">Contribuir</a> ·
  <a href="README.en.md">English</a>
</p>

<p align="center"><img alt="" src="docs/assets/divider.svg" width="100%"></p>

## O que é

Pomar é um **dock de apps para o Windows 11**: uma prateleira de vidro na parte de baixo da tela, com ícones que crescem quando o mouse passa, indicador de app aberto e clique para abrir ou trazer a janela para frente.

É **gratuito e de código aberto** (Apache-2.0), escrito em Rust, e **não injeta nada no Explorer**: roda como um programa comum, em um processo só, usando apenas APIs públicas do Windows.

> **Status: alpha.** O dock funciona e é usável, mas há limitações conhecidas (veja [abaixo](#limitações-conhecidas)). Ainda não há instalador nem binários publicados.

<p align="center">
  <img alt="O dock do Pomar com o cursor sobre o Terminal: o ícone cresce e aparece o rótulo" src="docs/img/dock-hover.png" width="640">
  <br>
  <sub>Captura real do app rodando no Windows 11, com o cursor sobre o item "Terminal".</sub>
</p>

## Por que existe

Quem usa Windows e gosta de um dock hoje acaba escolhendo entre apps pagos ou fechados, ou programas que mexem fundo no sistema. O Pomar existe para ser a opção **aberta, gratuita e discreta**: o código está à vista, o comportamento é configurável por um arquivo de texto e nenhuma parte exige privilégio de administrador, driver ou DLL injetada.

Também é um projeto de aprendizado: a [pesquisa](docs/research.md), a [arquitetura](docs/architecture.md) e as [notas legais](docs/legal-notes.md) estão no repositório para quem quiser entender (ou copiar a ideia) com clareza.

<p align="center"><img alt="" src="docs/assets/divider-dock.svg" width="100%"></p>

## Recursos

<p align="center">
  <img alt="Dock: ícones ampliados, indicador de app aberto, blur e cantos redondos. Disponível." src="docs/assets/card-dock.svg" width="32%">
  <img alt="Config em JSON com recarga automática. Disponível." src="docs/assets/card-config.svg" width="32%">
  <img alt="Barra de menu no topo. Roadmap." src="docs/assets/card-menubar.svg" width="32%">
  <br>
  <img alt="Launcher com atalho global. Roadmap." src="docs/assets/card-launcher.svg" width="32%">
  <img alt="Visão de janelas em grade. Roadmap." src="docs/assets/card-overview.svg" width="32%">
  <img alt="Tema de janelas com cantos redondos e Mica. Roadmap." src="docs/assets/card-theme.svg" width="32%">
</p>

**Já existe (MVP):**

- [x] Dock sem borda, sempre acima, com blur do DWM e cantos arredondados
- [x] Apps fixados por atalhos `.lnk`/`.exe` de uma pasta e/ou por lista no `config.json`
- [x] Ícones extraídos dos próprios apps
- [x] Ampliação ao passar o mouse, rótulo com o nome, animação ao abrir
- [x] Indicador de app aberto; apps abertos e não fixados aparecem depois de um separador
- [x] Clique abre o app, ou traz a janela para frente se já estiver aberto
- [x] Reserva da área de trabalho (appbar) ou auto-ocultar
- [x] Clique direito: Open, Reload config, Open config folder, Quit Pomar
- [x] Config recarregada automaticamente ao salvar

**Planejado (roadmap):**

- [ ] Reordenar e fixar/desafixar arrastando; vizinhos que se deslocam na ampliação
- [ ] Região de clique dinâmica, apps da Microsoft Store, vários monitores, iniciar com o Windows
- [ ] Barra de menu no topo, launcher com atalho global, visão de janelas e tema de janelas (módulos opcionais)

<p align="center">
  <img alt="Animação vetorial: o cursor passa pelo dock e cada ícone cresce conforme a distância" src="docs/assets/dock-magnify.svg" width="80%">
</p>

<p align="center"><img alt="" src="docs/assets/divider.svg" width="100%"></p>

## Instalação

Ainda não há instalador nem binário publicado: por enquanto, compile do código. Leva poucos minutos.

<p align="center">
  <img alt="Passo a passo: compile, execute, libere a barra de tarefas, personalize o config.json" src="docs/assets/install-steps.svg" width="100%">
</p>

**Requisitos:** Windows 11 com WebView2 Runtime (já vem no sistema), Rust estável 1.85+ com toolchain MSVC e Visual Studio Build Tools (C++).

```powershell
git clone <url-do-repositorio> pomar
cd pomar
cargo build --release
.\target\release\pomar.exe
```

Outras formas de rodar:

```powershell
.\target\release\pomar.exe --config C:\caminho\config.json
cargo test
```

Na primeira execução é criado `%APPDATA%\Pomar\config.json` com apps padrão. Atalhos colocados em `%APPDATA%\Pomar\Pinned` entram no dock em ordem alfabética. Logs em `%LOCALAPPDATA%\Pomar\pomar.log`. Para sair: clique direito no dock, "Quit Pomar".

Com `reserve_work_area` ligado, o dock fica acima da barra de tarefas do Windows. Para trocar a barra pelo dock, ative "Ocultar automaticamente a barra de tarefas" nas configurações do Windows.

## Configuração

O arquivo fica em `%APPDATA%\Pomar\config.json` e é recarregado ao salvar:

```json
{
  "dock": {
    "icon_size": 48,
    "max_scale": 1.5,
    "magnify_radius": 130,
    "bottom_margin": 8,
    "reserve_work_area": true,
    "auto_hide": false,
    "tint": "#1c1c1e73"
  },
  "pinned_folder": "%APPDATA%\\Pomar\\Pinned",
  "apps": [
    { "name": "Notepad", "path": "%WINDIR%\\notepad.exe", "args": "" }
  ],
  "show_running_unpinned": true
}
```

| Chave | O que faz |
| --- | --- |
| `dock.icon_size` | Tamanho do ícone em pixels (24 a 128) |
| `dock.max_scale` | Fator máximo de ampliação (1.0 a 2.5; 1.0 desliga) |
| `dock.magnify_radius` | Distância do cursor, em pixels, em que a ampliação age (40 a 400) |
| `dock.bottom_margin` | Espaço entre o dock e a borda de baixo (até 200) |
| `dock.reserve_work_area` | Reserva a área de trabalho (appbar) para as janelas não ficarem atrás do dock |
| `dock.auto_hide` | Esconde o dock quando o cursor sai |
| `dock.tint` | Cor da tinta do vidro (`#RRGGBBAA`) |
| `pinned_folder` | Pasta de atalhos que viram itens fixados |
| `apps` | Lista de apps fixados (`name`, `path`, `args`) |
| `show_running_unpinned` | Mostra apps abertos que não estão fixados |

Variáveis de ambiente como `%WINDIR%` e `%APPDATA%` são expandidas.

## Como funciona

<p align="center">
  <img alt="Arquitetura: arquivos do usuário alimentam o pomar.exe, em Rust, que controla a face WebView2 e a janela shelf Win32 sobre as APIs públicas do Windows" src="docs/assets/architecture.svg" width="90%">
</p>

Detalhes em [docs/architecture.md](docs/architecture.md).

<p align="center"><img alt="" src="docs/assets/divider-dock.svg" width="100%"></p>

## Roadmap

<p align="center">
  <img alt="Linha do tempo: MVP do dock pronto, v1 é o próximo passo, depois barra de menu, launcher, visão de janelas e tema de janelas" src="docs/assets/roadmap-timeline.svg" width="100%">
</p>

O plano completo, com a lista da v1, está em [docs/roadmap.md](docs/roadmap.md). Fora de escopo, de propósito: substituir a tela de bloqueio ou o `explorer.exe`, e qualquer coisa que exija injeção de DLL, driver ou serviço com privilégio por padrão.

## Limitações conhecidas

O Pomar é alpha. Seja franco com você mesmo antes de usar como dock principal:

- Apps da Microsoft Store são associados ao item fixado só pelo nome do executável; não há `AppUserModelID` ainda, então alguns aparecem como itens separados.
- A área transparente acima do dock captura cliques do mouse.
- Só funciona no monitor primário, e o dock fica sempre embaixo.
- Os vizinhos não se deslocam na ampliação: há uma leve sobreposição de ícones.
- Não testado em DPI diferente de 100%, em vários monitores, com blur sobre wallpaper claro nem após o reinício do `explorer.exe`.
- Ainda não há instalador, assinatura de código nem "iniciar com o Windows".

## Como contribuir

Bug, ideia, teste em outra configuração de tela, melhoria de texto ou código: tudo ajuda. Comece pelo [CONTRIBUTING.md](CONTRIBUTING.md), que traz o ambiente, as regras do código e a declaração de originalidade. Ao participar, você concorda com o [Código de Conduta](CODE_OF_CONDUCT.md).

Para ver a interface sem rodar o app, abra `ui/dev/index.html` no navegador (dados simulados). Os scripts `scripts/capture.ps1`, `hover-test.ps1` e `click-test.ps1` capturam a tela e simulam o mouse no dock real. Os SVG deste README são gerados por `scripts/assets/` (veja [branding/brand.md](branding/brand.md)).

## Documentação

[Pesquisa e stack](docs/research.md) · [Arquitetura](docs/architecture.md) · [Roadmap](docs/roadmap.md) · [Notas legais](docs/legal-notes.md) · [Identidade visual](branding/brand.md)

## Licença

[Apache-2.0](LICENSE). O nome e o logo "Pomar" não são cobertos pela licença de uso como marca: forks devem usar outro nome e outro logo (veja [branding/brand.md](branding/brand.md)).

## Avisos de marca

Pomar é um projeto independente. **Não é afiliado, patrocinado nem endossado** pela Apple Inc., pela Microsoft Corporation, nem pelo Yadokari ou por seus autores.

- "Windows", "Windows 11", "WebView2" e "Microsoft Store" são marcas da Microsoft Corporation.
- "Apple", "macOS", "Dock", "Spotlight" e "Mission Control" são marcas da Apple Inc. Aparecem aqui só para descrever categorias de recursos; o Pomar não usa o nome, o logo, os ícones nem as fontes da Apple.
- "Yadokari" é nome do respectivo produto e de seus autores, citado apenas como referência. O Pomar é uma implementação independente e não usa código, ativos nem marca dele.
- "Rust" é marca da Rust Foundation; o selo "feito em Rust" é um desenho próprio, não o logo oficial.
- Os ícones de apps que aparecem no dock real são extraídos, na sua máquina, dos próprios programas, e pertencem aos seus fabricantes. As ilustrações deste README usam ícones genéricos próprios.
