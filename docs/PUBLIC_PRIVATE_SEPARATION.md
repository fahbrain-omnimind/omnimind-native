# Base pública x base privada — OmniMind

Regra dura: **o repositório público contém código, contratos, schemas, migrações,
testes sintéticos e documentação. Nunca contém segredo, banco, Parquet, log de
produção, checkpoint, peso de modelo ou backup.**

`/content/load_secrets.sh` está **fora do repositório** e deve continuar assim.
Ele é o bootstrap da VM pessoal, não parte da base pública. `chmod 600` após
cada carga. GitHub Actions Secrets não substituem esse arquivo: eles servem
para CI/CD, não para o runtime da VM.

## 1. O que é público

- `crates/`, `src/`, `tests/`, `scripts/` (sem caminhos privados fixos).
- `runtime/manifest.yaml`, contratos, schemas, migrações idempotentes.
- Docs, diagramas, fixtures **sintéticas** e dados de exemplo sem valor real.
- Configuração de exemplo (`*.example.json`) com placeholders, nunca valores da VM.

## 2. O que é privado

- Credenciais: GH, GLAB, HF, NVIDIA, OpenRouter, Tailscale, Sonar, Daytona.
- Bancos SQLite, WAL/SHM, Parquet, logs, métricas de produção.
- Backups, manifests de restore, checkpoints, modelos GGUF e artefatos grandes.
- Qualquer caminho de usuário, tenant, instituição ou dataset real.

## 3. Layout multi-tenant (escala)

Um código, N bases privadas. O tenant nunca é deduzido de um caminho global;
ele é resolvido pelo control plane/instalador e passado explicitamente.

```text
$OMNI_STATE_ROOT/                         # ex.: ~/.local/share/omnimind
  tenants/<tenant>/<instance>/
    run/                                  # PID/socket/frame por instância
    db/                                   # SQLite por serviço, nunca compartilhado
    parquet/                              # lake por tenant
    logs/
    artifacts/
    models/                               # pesos locais opcionais

$OMNI_BACKUP_ROOT/                        # GDrive, NAS ou disco
  tenants/<tenant>/<instance>/
    <YYYYMMDDTHHMMSSZ>/
      manifest.json                       # inclui tenant_id e instance_id
      data/...
```

Invariantes:

1. **DB por tenant** (ou DB por serviço por tenant), com `tenant_id` no schema e
   no manifest. Não existe “banco global” com linhas de vários clientes.
2. **Backup por tenant**, com ACL restrita e criptografia em repouso. Um tenant
   não enxerga o prefixo do outro.
3. **Runtime isolado**: `OMNI_RUN_ROOT` por instância; não usar `/tmp/omnimind/run`
   compartilhado em produção multi-tenant.
4. **Migração versionada**: a base pública traz o schema/migração; cada base
   privada aplica e registra a versão. Dados não viajam no repositório.
5. **Modelo e dados têm donos**: pesos, embeddings e datasets ficam no state
   root do tenant, não em `crates/`.

## 4. Segredos

Ordem de precedência recomendada:

1. EnvironmentFile do systemd, `600`, fora do repo:
   `~/.config/omnimind/secrets.env`.
2. Bootstrap manual da VM (`/content/load_secrets.sh`, `600`), apenas para
   sessões interativas.
3. GitHub Actions Secrets **somente** para CI/CD (build, deploy, testes que
   precisam de token). Nunca são embutidos no artefato público.

Regras:

- Não imprimir token em log, relatório, prompt ou argv.
- `chmod 600` depois de cada carga; nunca commitar.
- Rotacionar tokens que passaram por auditoria/chat.
- O `security_check.sh` deve varrer tracked **e** untracked não ignorados; o
  `.gitignore` é a primeira barreira, não a única.
- CI: `gitleaks`/`trufflehog` + `git status --ignored` no release.

## 5. GitHub

- Repositório público: código, docs, examples, migrations sem dados.
- Secrets do GitHub: apenas Actions; não use “variables” para credenciais.
- Actions não devem fazer upload de DB/Parquet/log como artifact público.
- Deploy por OIDC é preferível a token de longa duração.
- `load_secrets.sh` não entra no repo nem em artifact de CI.

## 6. GDrive / backup

- Um folder por `tenant/instance`; acesso restrito ao dono/serviço.
- Sem “qualquer pessoa com o link”.
- Manifest com hashes SHA-256, contagem, versão de schema e `tenant_id`.
- Retenção explícita (ex.: 2 cópias) e restore testado; backup não é arquivo
  morto.
- Upload sanitizado: tokens/IPs/caminhos internos redigidos antes de sair.

## 7. Instalação

```bash
OMNI_STATE_DIR="$HOME/.local/share/omnimind/tenants/<tenant>/<instance>" \
OMNI_BACKUP_ROOT="/mnt/gdrive/omnimind/tenants/<tenant>/<instance>" \
  scripts/omnimind_install.sh --state-dir "$OMNI_STATE_DIR" \
  --backup-root "$OMNI_BACKUP_ROOT"
```

Sem `OMNI_BACKUP_ROOT`, o backup supervisor usa o diretório temporário privado
do processo; nunca um caminho `/content/...` fixo no código público.

## 8. Checklist de release

- [ ] `git status` limpo e commits atômicos.
- [ ] `load_secrets.sh`, DBs, Parquet, backups e modelos fora do índice.
- [ ] `gitleaks` e `security_check.sh` sem achados.
- [ ] Nenhum `/content/...` ou caminho de usuário no código público.
- [ ] Instalador testado em estado limpo e em máquina real/systemd.
- [ ] Backup/restore de um tenant sintético testado.
- [ ] Licença compatível com publicação definida.
