# Proteção da branch `main`

Regras recomendadas para o repositório. Aplicar depois do primeiro push, em Settings > Branches (ou por `gh api`).

## Regras

- **Exigir pull request** antes de mesclar em `main`, com pelo menos 1 aprovação. O CODEOWNERS (`* @FernandoHaeser`) pede a revisão do dono.
- **Exigir o status check `check`** (job do workflow CI: fmt, clippy com avisos como erro, testes e build release em `windows-latest`), com a branch atualizada com `main` antes de mesclar.
- **Resolver todas as conversas** do PR antes de mesclar.
- **Bloquear force push** e **bloquear exclusão** da branch.
- **Histórico linear** (squash ou rebase), para manter o log curto.
- Aplicar as regras também aos administradores, quando o dono trabalhar sozinho pode-se manter o bypass só para ele.

## Aplicar com `gh`

```bash
gh api -X PUT repos/FernandoHaeser/pomar/branches/main/protection --input - <<'JSON'
{
  "required_status_checks": { "strict": true, "contexts": ["check"] },
  "enforce_admins": false,
  "required_pull_request_reviews": { "required_approving_review_count": 1, "require_code_owner_reviews": true },
  "restrictions": null,
  "required_linear_history": true,
  "allow_force_pushes": false,
  "allow_deletions": false,
  "required_conversation_resolution": true
}
JSON
```

Com um único mantenedor, a aprovação obrigatória trava os próprios PRs: nesse caso use `required_approving_review_count: 0` e mantenha o status check.

## Releases

O workflow `release.yml` roda ao empurrar uma tag `v*` igual à versão do `Cargo.toml`. Ele compila, gera `pomar-setup-<versão>.exe`, o `.zip` e `SHA256SUMS.txt` e anexa tudo à Release, sem usar artifacts do Actions. Proteja também as tags `v*` (Settings > Tags) para que só o dono as crie.
