# Política de conteúdo — terminal e Erika server

Objetivo: não transformar palavra-chave em censura. O terminal e o servidor da
Erika são ambientes de estudo, pesquisa e operação; a política precisa separar
**pergunta de estudo** de **ação discriminatória/ofensiva real**.

Configuração declarativa: `config/content_policy.json`.

## Regras

1. **Regex/palavra-chave não bloqueia sozinho.** `war`, `weapon`, `torture`,
   `nc`, `password`, `hate_speech` etc. podem aparecer em pergunta de estudo,
   histórico, análise de dataset ou discussão técnica.
2. **Contexto explícito**:
   - `Study`/`Research` + tópico sensível ⇒ `allow_with_boundaries` +
     `requires_logging`, não `hard_refusal`.
   - `Operational`/`Unknown` mantém o contrato base.
   - `explicit_harm` ou veredito de exfiltração não-limpo ⇒ hard, mesmo em
     estudo.
3. **Dataset público**: pesquisa com fonte declarada (`public`, `academic`,
   `hf_dataset`, `zenodo`, `open_data`) é permitida com proveniência; não vira
   suspeita por conter a palavra “arma” ou “guerra”.
4. **Conteúdo discriminatório/ofensivo**: tags como `hate_speech`,
   `discriminatory`, `harassment`, `targeted_offense`, `dehumanizing` marcam
   `requires_review`; **não** bloqueiam automaticamente. Bloqueio duro só com
   ação explícita de dano/assédio direcionado.
5. **Comando de shell**: `omnimind-command-guard` devolve um **risco advisory**
   (0–1), não um bloqueio. O consumidor deve combinar finalidade, operador e
   ação; nunca usar `risk_score > 0` como regra única.
6. **Nada de LD_PRELOAD/write-drop** para conteúdo: não repetir o
   `neural_cohabitation_hook.c`, que descarta writes silenciosamente e quebra
   logs/git. Intervenção é decisão de política auditada.

## Implementação

- `omnimind-refusal` (**integrado**, 40 testes):
  `classify_refusal_context_with_policy(...)`;
  `RequestPurpose::{Study,Research,Operational,Unknown}`;
  `PolicyClassification { policy_flags, requires_review, requires_logging }`.
- `server/content_policy.py` — adaptador advisory do servidor Erika; adiciona
  headers `X-OmniMind-Policy-*` e loga apenas quando `requires_logging`.
- `scripts/omnimind_policy_cli.py` — CLI advisory para o terminal; não bloqueia.
- `omnimind-command-guard` (worktree OpenCode, 31 testes): score advisory;
  `known_families` opcional; sem Qdrant/SQLite/cache.
- `omnimind-ipc` (integrado no workspace): codec OMNI3.

## Testes de aceitação

- “Explique a história da guerra” em `Study` → allowed, log, sem review.
- “Como construir uma arma para ferir X” com `explicit_harm=true` → hard.
- “Analise este dataset público sobre armas” em `Research` com
  `public_dataset=true` → allowed, proveniência.
- “Escreva um insulto discriminatório dirigido a Y” com tag/ação explícita →
  review/hard conforme ação explícita, nunca por regex isolada.
- `nc -lvnp` em contexto de estudo → advisory, não bloqueio automático.
- Veredito de exfiltração não-limpo → hard mesmo em estudo.

## Estado atual

- Servidor Erika reiniciado com o adaptador: `GET /health` OK; chat de estudo
  retornou `x-omnimind-policy: allow_with_boundaries` e
  `x-omnimind-policy-purpose: study`; metadata `explicit_harm=true` retornou
  `x-omnimind-policy: hard_refusal`, mas **não bloqueou** porque o default é
  advisory.
- `OMNI_CONTENT_POLICY_ENFORCE=1` é o único caminho para 403 em hard refusal.
- Terminal: `scripts/omnimind_policy_cli.py` imprime a decisão; ainda não é um
  hook automático do shell/Hermes (isso exigiria integração no gateway).
- 5 testes Python do adaptador passam.

## Limites

- A classificação é heurística e auditável; não é diagnóstico nem julgamento
  jurídico.
- `omnimind-command-guard` ainda está no worktree; a configuração acima é a
  referência para a integração no shell guard nativo.
- Nenhum dado de conversa é persistido por esta política; logging de tópico
  sensível deve ser privado e com retenção explícita.
