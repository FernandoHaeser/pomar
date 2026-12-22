# Como contribuir

Obrigado por querer ajudar. O Pomar é alpha, então qualquer ajuda conta: relatar bug, testar em outro monitor ou DPI, melhorar texto, escrever código.

## Antes de começar

- Abra uma issue descrevendo o problema ou a ideia antes de um PR grande.
- Procure em [`docs/roadmap.md`](docs/roadmap.md) e nas issues se já está planejado.
- Leia [`docs/architecture.md`](docs/architecture.md) para entender os módulos.

## Ambiente

```powershell
cargo build
cargo test
cargo clippy --all-targets
cargo fmt --check
```

Requisitos: Windows 11, Rust estável 1.85+, toolchain MSVC e Build Tools do Visual Studio (C++). A interface fica em `ui/`; `ui/dev/index.html` abre no navegador com dados simulados.

## Regras do código

- Identificadores, nomes de arquivo e chaves de JSON em inglês.
- Sem comentários no código: o nome claro e os testes explicam. O porquê vai na descrição do PR.
- Nada de injeção de DLL, serviço com privilégio ou rede por padrão. Só APIs públicas do Windows.
- Todo texto vindo da UI (IPC) é tratado como não confiável: valide no Rust.
- Inclua teste quando a lógica for testável sem janela (config, resolução de apps, geometria).

## Commits e PR

- Commits curtos, uma ideia por commit. Mensagem em português ou inglês, no imperativo.
- No PR, explique o que mudou e por quê, e diga como testou (incluindo versão do Windows, DPI e número de monitores quando relevante).

## Declaração de originalidade

Ao abrir um PR você declara que:

1. o trabalho é seu, ou de código com licença compatível (MIT, Apache-2.0, BSD) citada no PR e em `THIRD_PARTY.md`;
2. não copiou código, ícones, fontes, sons ou texto de produtos de código fechado, nem de projetos sem licença livre;
3. concorda em licenciar sua contribuição sob Apache-2.0, a licença do projeto.

Ícones, cursores, fontes e qualquer marca de terceiros não entram no repositório. Veja [`docs/legal-notes.md`](docs/legal-notes.md).

## Identidade visual

Ativos de marca ficam em [`branding/`](branding/brand.md) e os SVG do README em `docs/assets/`. Eles são gerados por `scripts/assets/`; edite o gerador, não o SVG final.

## Conduta

Participar significa seguir o [Código de Conduta](CODE_OF_CONDUCT.md).
