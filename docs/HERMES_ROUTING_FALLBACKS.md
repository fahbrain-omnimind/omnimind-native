# Roteamento, fallbacks, auxiliary, contexto e turnos no Hermes

> STATUS: BASE / RASCUNHO — valores verificados em 2026-12-10; config viva
> não alterada. Use como base para decisão e teste, não como promessa de
> disponibilidade/preço.

## Valores atuais verificados

| Item | Valor atual | Observação |
|---|---|---|
| Hermes | v1.0.0 (2026.9.24), local `2e0157dd9307` | stable |
| `model.provider` | `nous` | definido |
| `model.model` | não definido | o provedor/serviço define |
| `model.context_length` | não definido | ajuste manual para modelos customizados de 1M |
| `agent.max_turns` | `150` | padrão de CLI é `unlimited` ou este valor |
| `auxiliary.vision.provider` | `auto` | herda o principal |
| `auxiliary.compression.provider` | `auto` | herda o principal |
| `fallback_providers` | `[]` | nenhum fallback configurado |
| MCP | 3 servidores, todos `all` | `omnimind-state`, `omnimind-hf`, `omnimind-hypergraph` |
| Skills | 42 habilitadas (39 builtin, 3 local) | 0 desabilitadas |

A linha de comando `--max-turns N` controla iterações de ferramentas por
turno; o default é `unlimited`, ou `agent.max_turns` na config. O valor atual
é 150; a documentação que foi passada menciona 90. A diferença deve ser
decidida explicitamente, não assumida.

## Pontos que você trouxe

1. **Auxiliary**: definir provedores específicos para `vision` e `compression`;
   `provider: auto` herda o principal. A config atual já tem `auto`, mas sem
   modelos explícitos. Para visão, o modelo Erika é texto-only (sem mmproj);
   visão exige mmproj/multimodal e teste próprio.
2. **Fallback**: `fallback_providers` / `hermes fallback add` para rotas
   alternativas; rate-limit alterna com backoff até o primário normalizar.
   A config atual não tem fallback; `hermes fallback check` diz isso. Não
   depender de troca automática até testar.
3. **Contexto**: `model.context_length` manual para modelos customizados de
   1M. Erika usa 90k no servidor; o Hermes não tem esse valor configurado.
   Para 1M, definir e testar memória/VRAM/KV; não prometer 1M só pelo catálogo.
4. **Turnos**: `agent.max_turns` e `--max-turns` limitam iterações autônomas.
   O default do CLI é ilimitado; a config atual é 150. Para tarefas longas,
   fixar um limite por sessão e monitorar `--run-budget`/tempo.

## Proposta de configuração (aplicar só após teste)

Exemplo conceitual; não é a config viva e pode precisar ajuste de schema:

```yaml
model:
  provider: nous
  context_length: 90000        # ou 1000000 para modelo 1M, após teste
agent:
  max_turns: 90                # para turno interativo/explícito
auxiliary:
  vision:
    provider: auto             # ou provedor/modelo específico
  compression:
    provider: auto
fallback_providers:
  - model: nvidia/nemotron-3-ultra-550b-a55b:free
  - model: upstage/solar-mini-4-5
```

A ordem dos fallbacks e o custo/latência precisam ser medidos; free rotaciona
e pode falhar. Para turnos agenticos longos, 150 pode ser necessário; para
interativo, 90 é mais previsível. Use `--max-turns` por execução quando
quiser sobrescrever.

## Teste mínimo antes de confiar

- `hermes config get agent.max_turns`, `model.context_length`,
  `fallback_providers`, `auxiliary.*`.
- `hermes fallback check` e uma chamada forçada de rate-limit/429, se possível.
- 90k local com Erika (texto/coding) e um fallback/cloud pequeno para comparar.
- Contexto 1M apenas com modelo/memória testados; 90k já tem evidência Erika.
- Visão só com mmproj/`multimodal: true`; não testar sem isso.
- Registrar status, tokens, latência, custo e erro; não confiar em catálogo.

## Integração com Erika/omni_worker

- Local: Erika 27B em `127.0.0.1:8098`/llama `18098`; 90k validado em um
  pedido; 2 cargas grandes simultâneas 500; sequencial OK.
- Cloud: 550B free/Solar Mini/120B como candidatos; descoberta dinâmica
  (`scripts/list_free_models.py`), sem modelo a priori.
- MCP/tools: expor capacidades read-first; cognição (IIT/MPS/affect) como
  diagnóstico, não substituta do LLM.
- Segurança: config local 0600/ignorado; sem segredos em docs; GPU/upload/
  publicação/cópia com aprovação.
- omni_worker: somente leitura; não copiar; usar capacidades/baterias para
  validação; processos atuais: Erika 27B em 8098/18098 e control plane 8081
  (código antigo nas novas rotas); omni_worker não está rodando.

## Pendente

- Config viva não alterada; aplicar 90/150/1M/fallback só com teste e decisão.
- Fallback real, 1M, visão e direct Hermes↔Erika não testados.
- Gemma local não baixado; monografia usa Kaggle/T4/`omni_worker`.
- Auditoria de código-fonte Hermes completa pendente.