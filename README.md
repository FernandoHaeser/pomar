# Pomar

Projeto open source e gratuito para deixar o Windows 11 com um dock inferior de apps, sem injetar nada no Explorer.

"Pomar" é nome de trabalho. Não afiliado a nenhum fabricante de sistema operacional ou de produto parecido.

![Dock](docs/img/dock-real.png)

## Recursos do MVP

- Dock sem borda, sempre acima, com blur do DWM e cantos arredondados
- Apps fixados: atalhos `.lnk`/`.exe` de uma pasta e/ou lista no `config.json`
- Ampliação ao passar o mouse, rótulo com o nome, animação ao abrir
- Indicador de app aberto; apps abertos e não fixados aparecem após um separador
- Clique abre o app, ou traz a janela para frente se já estiver aberto
- Reserva da área de trabalho (appbar) ou auto-ocultar
- Clique direito: Open, Reload config, Open config folder, Quit Pomar
- Config recarregada automaticamente ao salvar

## Requisitos

- Windows 11 com WebView2 Runtime (já vem no sistema)
- Rust estável (1.85+) com toolchain MSVC e Visual Studio Build Tools (C++)

## Build e execução

```powershell
cargo build --release
.\target\release\pomar.exe
.\target\release\pomar.exe --config C:\caminho\config.json
cargo test
```

Na primeira execução é criado `%APPDATA%\Pomar\config.json` com apps padrão. Atalhos colocados em `%APPDATA%\Pomar\Pinned` entram no dock (ordem alfabética). Logs em `%LOCALAPPDATA%\Pomar\pomar.log`. Para sair: clique direito no dock, "Quit Pomar".

Com `reserve_work_area` ligado, o dock fica acima da barra de tarefas do Windows. Para trocar a barra pelo dock, ative "Ocultar automaticamente a barra de tarefas" nas configurações do Windows.

## Config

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

## Testes

`ui/dev/index.html` abre a interface no navegador com dados simulados. `scripts/capture.ps1`, `hover-test.ps1` e `click-test.ps1` capturam a tela e simulam mouse no dock real.

## Limitações conhecidas

- Apps da Store são associados ao fixado só pelo nome do executável; sem AppUserModelID.
- A área transparente acima do dock captura cliques.
- Só monitor primário; dock sempre embaixo.
- Vizinhos não se deslocam na ampliação (leve sobreposição).

## Documentação

[Pesquisa e stack](docs/research.md) · [Arquitetura](docs/architecture.md) · [Roadmap](docs/roadmap.md) · [Notas legais](docs/legal-notes.md)

## Licença

Apache-2.0. Veja [LICENSE](LICENSE).
