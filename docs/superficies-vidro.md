# Inventário de superfícies de vidro

Estado após o bloco 10 (branch `feat/liquid-glass-menubar`). "Vidro" significa janela `PomarGlass` própria (captura do fundo, desfoque, tinta adaptativa com contraste WCAG AA), seguindo Claro/Escuro/Automático.

| Superfície | Antes | Depois |
| --- | --- | --- |
| Dock | vidro | vidro (segue a ampliação, esconder automático com deslizar e esmaecer) |
| Barra de menus | vidro | vidro (esconder automático com atraso configurável) |
| Popovers (volume, calendário, Wi-Fi, Bluetooth, bateria) e Central de Controle | vidro | vidro |
| Configurações | vidro | vidro, com busca e seções |
| Launcher | vidro | vidro, com animação de abertura |
| Menu de contexto do item do dock | menu nativo do Windows | vidro próprio (`menu_window.rs`, `ui/menu.*`) |
| Menu de contexto da alça do dock | menu nativo do Windows | vidro próprio |
| Menu da bandeja | menu nativo do Windows | vidro próprio |
| Azulejo de ícone do dock (`dock.icon_style = "glass"`) | ícone colorido do app, sem azulejo | glifo claro sobre azulejo de vidro em CSS (gradiente, aro e brilho), com variantes para tema claro e escuro; fica de fora quando há `icon_overrides` válido |
| Rótulo do nome do ícone no dock | pílula HTML translúcida, sem desfoque | pílula de vidro própria (`dock-label`) |
| Rótulo de tamanho ao redimensionar o dock | pílula HTML translúcida | pílula de vidro própria (mesma janela do rótulo) |
| Instalador (crate `installer`) | janela com fundo do sistema (DWM transient backdrop) | sem mudança: já usa o material de vidro do próprio Windows |
| Seletor de pasta do instalador | diálogo nativo `IFileOpenDialog` | sem mudança: diálogo do sistema, não personalizável |

## Não convertido

- Seletor de pasta do instalador: é o diálogo do Windows.
- Instalador: usa o material do DWM, não o vidro do Pomar (não há captura própria do fundo).

## Validação

- Menus: captura real do menu do item do dock em tema escuro e claro; fechar ao clicar fora (segunda clique) e reabrir sem piscar (tolerância de 250 ms ao perder foco).
- Rótulos: captura real em tema escuro e claro.
- Não validado: menu da alça e da bandeja por captura (cobertos por testes de dados e roteamento); rótulo durante movimento rápido entre ícones (o vidro acompanha em até um quadro de atraso); vários monitores (menus abrem no monitor principal).
