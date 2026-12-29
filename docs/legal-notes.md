# Notas legais

Aviso: este texto é um registro de práticas do projeto, não é aconselhamento jurídico. Para lançamento público ou comercial, consulte um advogado.

## Marca e nome

- **Pomar** é nome de trabalho. Antes de divulgar, buscar conflito em: INPI (Brasil), USPTO, EUIPO, GitHub, crates.io, winget e lojas de apps.
- O projeto não usa o nome, o logotipo, a identidade visual nem a descrição de nenhum produto comercial. Quando for preciso citar outro produto (comparação, pesquisa), usa-se o nome em texto simples, sem logo, sem sugerir parceria ou endosso ("não afiliado a, não endossado por").
- "macOS", "Mac", "Dock", "Mission Control", "Spotlight" e "SF Pro" são nomes ou marcas da Apple. No código, nos menus e na documentação do usuário, usar termos próprios: "dock" como palavra comum para a barra de apps é aceitável como descrição genérica, mas os módulos futuros devem se chamar, por exemplo, "launcher" e "visão geral de janelas", não "Spotlight" e "Mission Control". Esses nomes aparecem apenas em documentos internos de pesquisa como referência de categoria.
- A licença Apache-2.0 não concede direito de uso do nome "Pomar" (cláusula 6). Se o projeto crescer, registrar a marca e publicar uma política de uso do nome para forks.

## Ativos visuais

Regra: nenhum ativo é copiado de produto de terceiros.

| Ativo | Origem no projeto | Licença |
| --- | --- | --- |
| Ícones dos apps no dock | Extraídos em tempo de execução do próprio executável ou atalho do usuário. Nada é embutido no repositório. | Pertencem aos fabricantes; uso local pelo próprio usuário |
| Ícone genérico de app (fallback) | SVG próprio, desenhado para o projeto | Apache-2.0 |
| Identidade visual (logo, ícones de marca, SVG do README) | Desenho próprio, gerado por `scripts/assets/`; ver `branding/brand.md` | Apache-2.0 (nome e logo não licenciados como marca) |
| Indicador de app aberto, prateleira, efeitos | CSS próprio | Apache-2.0 |
| Fonte da interface | Pilha `Inter`, `Segoe UI Variable`, `Segoe UI`, `system-ui`. Nenhum arquivo de fonte é distribuído no MVP: usa Inter se o usuário já tiver instalada, senão a fonte do Windows. | Inter é SIL OFL 1.1; Segoe UI é do próprio Windows e não é redistribuída |
| SF Pro, SF Symbols, ícones e cursores da Apple | **Não usados e proibidos no repositório** | Licença da Apple restringe uso a plataformas Apple |
| Sons e cursores futuros | Autoria própria ou licença livre compatível (CC0, CC-BY com atribuição registrada) | A definir por arquivo, listado em `THIRD_PARTY.md` |

Se um dia o Inter for distribuído junto do app, incluir o texto da OFL 1.1 e o aviso de copyright do projeto Inter.

## Clean-room

O Pomar é implementação independente. Práticas:

1. Nenhum código, decompilação, trace de execução ou dump de recursos de produtos comerciais ou fechados foi consultado ou usado.
2. Comportamentos são descritos por observação de uso público e por documentação oficial da Microsoft (Win32, DWM, Shell).
3. Código de projetos open source só é incorporado com licença compatível (MIT, Apache-2.0, BSD, ou GPL-3.0 caso o projeto adote GPL), com registro em `THIRD_PARTY.md` e preservando o aviso de copyright. Para ideias, ler código não é problema, mas copiar trechos exige a atribuição.
4. Contribuidores declaram, no PR, que o trabalho é próprio e que não copiaram material de produtos de código fechado. Um `CONTRIBUTING.md` com essa declaração (DCO ou texto próprio) entra antes de abrir para contribuições externas.
5. Ideias de interface (um dock embaixo, ampliação ao passar o mouse, indicador de app aberto) são conceitos comuns de usabilidade que existem em docks desde antes dos produtos atuais; a implementação, o visual e o texto aqui são próprios.

## Visual e arte (fase 2)

- O requisito de visual "similar ao do macOS atual" é lido como **mesma linguagem visual e comportamento** (vidro translúcido com refração e realce, barra superior, painel de controles com pílulas e sliders), implementado com código e arte próprios.
- Não usamos ícones, fontes (SF), wallpapers, sons, logotipos nem nomes de produtos da Apple. Os ícones da barra e da Central de Controle foram desenhados à mão em SVG (`ui/icons.js`); o logotipo da barra é a pera do Pomar (`ui/logo.svg`); a fonte é Inter ou, na falta, a do sistema (Segoe UI Variable). Os wallpapers de teste são gerados por `scripts/make-wallpapers.ps1`.
- Nomes de recursos: "Do Not Disturb" e "Airplane Mode" são termos genéricos também usados pelo Windows. "Control Center" e "menu bar" aparecem só como descrição de categoria; o Pomar não usa "Dock", "Spotlight" ou "Control Center" como nome de produto.
- Nada do Yadokari foi consultado ou usado.
- O ícone `.ico` do executável é o `branding/logo/favicon.ico` do próprio Pomar.

## APIs do sistema

- Todas as APIs usadas são documentadas pela Microsoft (appbar, janelas em camadas com `UpdateLayeredWindow`, `SetWindowDisplayAffinity`, `BitBlt`, EnumWindows, IShellItemImageFactory, ShellExecute, WinRT `Windows.Devices.Radios`/`Enumeration`/`Bluetooth`, WLAN API, Core Audio, registro do usuário `HKCU`). Brilho de tela interna usa WMI (`root\wmi`) por um PowerShell filho sem janela.
- Dependência de build nova: `embed-resource` (MIT) para embutir o ícone e a versão no `.exe`.
- WebView2 Runtime é distribuído pela Microsoft sob os termos próprios dela. O Pomar não o redistribui.

## Dependências (licenças)

| Crate | Licença |
| --- | --- |
| `windows` | MIT OR Apache-2.0 |
| `tao` | Apache-2.0 |
| `wry` | MIT OR Apache-2.0 |
| `serde`, `serde_json` | MIT OR Apache-2.0 |
| `png` | MIT OR Apache-2.0 |
| `base64` | MIT OR Apache-2.0 |
| `embed-resource` (build) | MIT |

Os avisos e textos de licença das dependências que realmente vão no executável e no instalador ficam em `THIRD-PARTY-NOTICES.txt`, gerado por `scripts/generate-third-party-notices.py` (também incluído no zip e instalado ao lado do programa). Regere o arquivo a cada alteração de dependências; um teste confere os componentes principais.

## Privacidade

O Pomar não coleta telemetria nem envia dados. A lista de redes Wi-Fi e de dispositivos Bluetooth é lida localmente e só aparece no painel; não é gravada nem registrada em log. As páginas da interface têm política CSP restritiva e o IPC só aceita mensagens da origem `pomar://`. O estado de memória do modo avião fica em `%LOCALAPPDATA%\Pomar\airplane.json`.

## Ícones próprios dos apps padrão

Os ícones de Calculadora, Terminal, Bloco de Notas, Configurações e Paint exibidos no dock (`assets/icons/*.svg`) são desenhos originais do projeto, licenciados em Apache-2.0 junto com o código. Eles substituem o ícone do executável só nesses apps; os demais continuam usando o ícone do próprio executável, que o Windows entrega via `IShellItemImageFactory`. Ícones quadrados sem canto transparente ganham máscara arredondada em tempo de execução.

## Modo de ícone vidro e glifos próprios

- Os dez glifos de `assets/glyphs/*.svg` (Explorer, terminal, bloco de notas, configurações, calculadora, paint, gerenciador de tarefas, lixeira, símbolo do Pomar e ícone genérico) são desenhos originais, construídos a partir de primitivas geométricas e licenciados em Apache-2.0. Nenhum foi copiado, traçado ou vetorizado a partir de ícones da Apple (SF Symbols), da Microsoft (Segoe Fluent Icons, ícones do Windows) ou de bibliotecas de terceiros. A proveniência de cada um e o gate de três camadas (construção registrada, revisão cruzada, comparação do dono) estão em `docs/glyphs.md`.
- Logos de marcas de terceiros nunca entram no repositório. No modo `glass`, o glifo de um app de terceiros é uma silhueta calculada em tempo de execução, no PC do usuário, a partir do ícone do executável dele, sem redistribuição. É uma alteração local da imagem da marca; por isso o padrão continua sendo `original` e a documentação não promete fidelidade ao logo.
- Fixtures de teste do algoritmo são geradas por código; nenhuma captura de ícone de terceiros é versionada.

## Rodada 2: APIs, dados e instalador

- APIs públicas e documentadas: `SHAppBarMessage`, `SystemParametersInfo`, `ShowWindow` em janelas do shell (`Shell_TrayWnd`), `Shell_NotifyIconW`, `DwmSetWindowAttribute` (acrílico e cantos) e `IShellLinkW`. Ocultar a janela da barra de tarefas não é um recurso documentado para isso, é um recurso do sistema de janelas; por isso o estado é sempre restaurado e há `--restore-taskbar`.
- Registro: só `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Pomar` e `...\Uninstall\Pomar`, removidos na desinstalação. Nenhuma escrita em `HKLM`, nenhum serviço, nenhum driver.
- O instalador não coleta nem envia dados; não há rede. Instalação por usuário, sem elevação. A licença Apache-2.0 é mostrada e embutida (`LICENSE.txt`).
- Ícones de calculadora, terminal, bloco de notas, configurações e pintura são desenhos próprios (`assets/icons/*.svg`), sem relação com ícones da Microsoft ou da Apple.
- A imagem de referência de terceiros usada para comparar o visual foi só olhada; não está no repositório e nenhum pixel dela foi copiado.
