# ADR-0003 — Roteamento Hermes, fallbacks, auxiliary, contexto e turnos

> STATUS: PROPOSTO/BASE — aceitar após teste/config explícita e revisão.

## Contexto

O usuário quer interagir diretamente com Hermes, estudar sua arquitetura
open source e integrar skills/funções/cognição; pede turnos longos de 90k
(local/cloud), fallback para rate-limit, auxiliares de visão/compressão,
contexto manual para modelos 1M e controle de iterações por turno. O ambiente
tem Hermes v1.0.0, 42 skills, 3 MCP, `model.provider=nous`, `agent.max_turns
=150`, `model.context_length` ausente, auxiliares `auto` e
`fallback_providers=[]`. Não há GGUF de Gemma local; o Erika 27B é o modelo
local com evidência de 90k. `omni_worker` deve ficar em leitura.

## Decisão

1. **Documentar antes de aplicar.** Criar/atualizar `HERMES_ARCHITECTURE_...`
   e `HERMES_ROUTING_...`; não mudar config viva sem teste/backup.
2. **Valores explícitos, não a priori.** `model.context_length` para modelos
   customizados/1M; `agent.max_turns` por perfil (90 interativo, 150 agentico,
   `--max-turns` por execução); auxiliares `auto` até haver modelo específico.
3. **Fallback com teste.** Configurar `fallback_providers` e validar
   `hermes fallback check`/429; ordem/custo/latência medidos. Sem fallback,
   não prometer troca automática.
4. **Local/cloud.** Local Erika/llama para 90k e privacidade; cloud 550B/
   Solar/120B para capacidade/raciocínio; descoberta dinâmica sem fixar
   modelo; free rotaciona.
5. **Cognição/funções.** MCP/tools read-only para estado/NPZ/telemetria/backup;
   cognição (IIT/MPS/affect) como ferramenta de diagnóstico, não substituta
   do LLM. Exposição direta Hermes↔Erika por HTTP/MCP/IPC, com escopo.
6. **Segurança.** Config local 0600/ignorado; sem segredos em docs; GPU/
   upload/publicação/cópia com aprovação; omni_worker read-only.
7. **90k/Gemma.** Erika validado em 90k; Gemma-4 do estudo é Kaggle/T4/
   omni_worker, não local. Benchmark coding/90k com Erika como proxy; Gemma
   local só após download/VRAM/aprovação. Baterias psicodiagnósticas ficam
   como manifesto/scaffold para validação futura, não execução.

## Consequências

- Config viva pode permanecer 150/sem fallback até decisão; docs dão a
  diferença entre texto e realidade.
- Fallback/1M/visão/90k em série não são promessas; exigem teste.
- Modelo maior/cloud aumenta latência/custo e depende de disponibilidade.
- Integração direta aumenta superfície de ataque; escopo/approval/roteamento.
- Gemma local ocupa VRAM; pode exigir parar Erika/offload/swap.

## Validação executada

- Hermes v1.0.0; 42 skills; 3 MCP; `agent.max_turns=150`;
  `model.context_length` ausente; auxiliares `auto`; fallback vazio.
- `--max-turns` default `unlimited` ou config; docs dizem 90.
- Erika 90k validado em um pedido; 2 grandes simultâneas 500; sequencial OK.
- `cargo test --workspace --exclude omnimind-py`: 449 passados, 0 falhas
  (nesta rodada); `omnimind-py` separado.
- Testes Python/Manifests a adicionar neste ADR.

## Pendente

- Aplicar/provar config 90/150/1M/fallback; fallback 429; 1M; visão com
  mmproj; direct Hermes↔Erika; coding/90k com Gemma local; auditoria de
  fonte Hermes completa; restore/backup e segurança.