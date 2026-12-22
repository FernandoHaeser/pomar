# Pesquisa: vidro líquido e controles do sistema no Windows 11

Escrita a partir da documentação pública da Microsoft e de testes na máquina de desenvolvimento (Windows 11 26300, notebook com Wi‑Fi, Bluetooth e bateria). Nada de código, ícone, fonte, som ou wallpaper de produtos de terceiros.

## Parte 1: como obter vidro líquido

O "vidro líquido" tem cinco ingredientes: desfoque do que está atrás, refração nas bordas (o fundo parece curvar), saturação/brilho do fundo, realce especular na borda e sombra suave. A tabela compara as opções públicas.

| Opção | O que dá | Limite | Custo |
| --- | --- | --- | --- |
| Mica (`DWMWA_SYSTEMBACKDROP_TYPE = DWMSBT_MAINWINDOW`) | Material opaco com o wallpaper | Só mostra o wallpaper, não os apps atrás; cantos fixos | Quase zero |
| Acrylic (`DWMSBT_TRANSIENTWINDOW`, ou `SetWindowCompositionAttribute`) | Desfoque do que está atrás, ruído, tinta | Raio do desfoque e saturação fixos; ignora região arredondada no modo antigo; sem refração | Baixo (compositor do DWM) |
| `DwmEnableBlurBehindWindow` com região | Desfoque do DWM em forma arbitrária | Só desfoque; sem saturação, refração ou especular | Baixo |
| `Windows.UI.Composition` / DirectComposition com `CompositionBackdropBrush` | Backdrop vivo, efeitos de Win2D (blur, saturação, mapa de deslocamento) | Em Win32 o backdrop de outros processos não é acessível ao `CompositionBackdropBrush` fora de apps XAML/UWP; exige DirectX e Win2D (dependência grande) | Médio (GPU) |
| Captura do que está atrás + sombreamento próprio | Controle total: refração, dispersão, especular, sombra | Precisa capturar a tela; a captura tem custo e o conteúdo é "um quadro atrás" | Configurável (CPU) |

### Decisão

Abordagem própria por captura, porque é a única que entrega refração com apps de qualquer processo atrás, sem GPU específica, sem dependência nova e sem admin:

1. Cada superfície de vidro (prateleira do dock, barra de menu, painéis) é uma janela Win32 em camadas (`WS_EX_LAYERED`) com alfa por pixel (`UpdateLayeredWindow`), abaixo de uma janela WebView2 transparente que desenha o conteúdo (ícones, texto).
2. As janelas do Pomar usam `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`. Assim uma cópia da tela (`BitBlt` do DC da tela) mostra o que está atrás do vidro, sem realimentação.
3. Uma thread por superfície recorta a região atrás, desfoca (três passes de caixa, equivalente a Gaussiano), e sombreia cada pixel com uma distância assinada ao retângulo arredondado (SDF): refração (o ponto de amostragem desloca para dentro perto da borda, com leve dispersão cromática), saturação, tinta que se adapta ao fundo claro/escuro, realce especular na borda (luz no canto superior esquerdo), brilho interno no topo e sombra externa.
4. Desempenho: em repouso a thread captura a 3 Hz e só redesenha se o hash do fundo mudar; durante animações (auto-ocultar, abertura de painel, janelas se movendo) sobe para 30 Hz. O tempo de cada quadro é medido; com `quality: "auto"` o Pomar degrada sozinho (alta, equilibrada, simples) se o quadro passar do orçamento. O nível "simples" usa só desfoque e tinta, sem refração e sem dispersão, com taxa baixa.
5. Fallback e testes: `glass.quality` aceita `high`, `balanced`, `simple`, `flat` (cor sólida translúcida, sem captura) e `auto`. O renderizador é função pura sobre buffers e tem testes unitários.

Limites assumidos: o fundo vem de uma captura com atraso de até um quadro, então janelas arrastadas por trás têm leve defasagem; o conteúdo protegido por DRM (vídeo) sai preto na captura e o vidro mostra preto atrás dele. Em monitores com DPI diferente de 100% as coordenadas são físicas (o app é per-monitor DPI aware), então o recorte coincide.

## Parte 2: leitura e alteração do sistema por API pública

Legenda: **Usuário** = funciona sem elevação; **Parcial** = lê, mas alterar exige a página de Configurações.

| Controle | API usada | Ler | Alterar | Admin? |
| --- | --- | --- | --- | --- |
| Wi‑Fi (rádio) | WinRT `Windows.Devices.Radios.Radio` (`RequestAccessAsync`, `SetStateAsync`) | Sim | Sim | Não (o primeiro acesso pode pedir consentimento) |
| Redes Wi‑Fi (lista, sinal, conectada) | WLAN API (`WlanEnumInterfaces`, `WlanScan`, `WlanGetAvailableNetworkList`) | Sim | Conectar a perfis já salvos (`WlanConnect`); desconectar (`WlanDisconnect`) | Não. Rede nova com senha: abrir Configurações |
| Bluetooth (rádio) | `Windows.Devices.Radios.Radio` (tipo `Bluetooth`) | Sim | Sim | Não |
| Dispositivos Bluetooth | `Windows.Devices.Enumeration.DeviceInformation` + `BluetoothDevice` (pareados, estado de conexão) | Sim | Não há API pública para conectar/desconectar dispositivo clássico: abre Configurações | Não |
| Volume | Core Audio (`IMMDeviceEnumerator`, `IAudioEndpointVolume`) | Sim | Sim (volume e mudo) | Não |
| Brilho (monitor externo) | DDC/CI via `dxva2` (`GetMonitorBrightness`, `SetMonitorBrightness`) | Sim, se o monitor suportar | Sim | Não | (não implementado nesta fase) |
| Brilho (tela interna de notebook) | WMI `root\wmi`: `WmiMonitorBrightness`, `WmiMonitorBrightnessMethods.WmiSetBrightness` | Sim | Sim | Não para o usuário interativo |
| Tema claro/escuro | `HKCU\...\Themes\Personalize` (`AppsUseLightTheme`, `SystemUsesLightTheme`) + `WM_SETTINGCHANGE` ("ImmersiveColorSet") | Sim | Sim | Não |
| Bateria e energia | `GetSystemPowerStatus` | Sim | Modo de energia: abre Configurações | Não |
| Não Perturbar / Assistente de foco | Não há API pública. O interruptor "Notificações" (`HKCU\...\PushNotifications\ToastEnabled`) é público e documentado pela UI de Configurações | Sim (esse valor) | Sim (esse valor), com equivalência parcial | Não |
| Modo avião | `IRadioManager` (Radio Management API) é para OEMs; o WinRT `Radio` liga e desliga cada rádio | Estado deduzido dos rádios | Desliga/religa Wi‑Fi e Bluetooth e lembra o estado anterior (equivale funcionalmente ao modo avião, mas o indicador do sistema não muda) | Não |
| Configurações | `ms-settings:` por `ShellExecute` | n/a | Abre a página certa | Não |

Exige elevação ou não tem API pública: criar/alterar perfil Wi‑Fi com senha por política de empresa (WLAN com perfil novo e gravação em escopo de todos os usuários), alterar o estado oficial de Não Perturbar, o indicador oficial do modo avião e parear dispositivos Bluetooth novos. Nesses casos o painel mostra o estado e o botão abre a página correspondente das Configurações.

Brilho em desktop sem monitor DDC: o controle fica desabilitado e mostra "indisponível neste monitor".

### Local e Wi‑Fi

A partir do Windows 11 24H2, a lista de SSIDs do `WlanGetAvailableNetworkList` pode vir sem nomes quando o acesso à localização está desligado para apps da área de trabalho. O painel detecta lista vazia de nomes e oferece abrir `ms-settings:privacy-location`.

## Resultado

As duas decisões estão implementadas: vidro por captura + SDF (módulo `glass`) e controles pelos módulos `system::*`, todos em processo de usuário, sem elevação. O relatório de testes está em `docs/test-report.md`.
