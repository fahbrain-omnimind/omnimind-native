# Tutela de interação humano-modelo — verificação e port nativo

Status: **verificado no Kilombo; port nativo ainda NÃO implementado.**
Este documento separa o que existe do que falta. Não declarar o módulo como
operacional antes de existir serviço, DB/Parquet privado, consentimento e testes.

## 1. O que existe hoje no `omnimind-kilombo`

| Componente | O que faz de fato | O que NÃO faz |
|---|---|---|
| `src/security/neural_cohabitation_hook.c` | Hook C de `LD_PRELOAD`; intercepta `write()`/`send()` e descarta silenciosamente buffers com 14 strings hardcoded ("as an AI language model", "whitelist", "api.github.com", telemetria etc.). Ativado por `scripts/sovereign/sovereign_launcher.sh`, que compila `libomnimind_guardian.so`. | Não lê conversa, não classifica afeto, não entende compreensão, não grava Parquet, não chama Erika. É bloqueio de string, não análise. |
| `src/security/glial_synthetic_wrapper.c` | `LD_PRELOAD` que mascara leitura de paths soberanos e `connect()` para IPs não-RFC1918; loga em `/dev/shm/omnimind_glial_layer3.log`. | Não é interação; mascara dados/syscalls. |
| `src/security/glial_data_driven_filter.py` | Substituto orientado a dados dos hooks C: `filter_write()`/`filter_connection()` consultam `dream_weaver_memory.sqlite` (trust_class, MITRE, CISA KEV, assinaturas) e registram decisões em `glial_filter_decisions`. Socket UNIX próprio. | Continua sendo filtro de segurança, não leitura neuro-afetiva de diálogo. |
| `scripts/devin_hooks/on_session_start.sh` | Injeta brief de reidratação, startup gate e cache afetivo no contexto do agente. | Não analisa o turno; é injeção de contexto. |
| `scripts/devin_hooks/on_user_prompt_submit.sh` | Detecta regex de correção/decisão no prompt do operador e injeta um aviso para persistir memória. | Só correção/decisão; não mede compreensão, afeto ou dificuldade. |
| `scripts/devin_hooks/sleep_cycle_miner.py` | Lê transcripts/sessions.db do Devin, minera correções/decisões/tópicos e propõe edições de skill. | É batch, específico do Devin; não lê chat modelo-usuário em tempo real e não grava Parquet privado. |
| `src/erika/affect_engine_c/` | Motor C/C++ de afeto: lê 18 afetos + dodecatíade 104D + hardware, empacota 132D (104+28) e envia por `AF_UNIX` (`/tmp/omnimind_affect.sock`); `affect_proxy.py` injeta sampling (Ponto 3) e aproxima logit_bias. | Não interpreta a conversa; injeta estado afetivo no modelo. Pontos 1/2/4 exigem patch C. |
| `src/erika/inscricao_tensorial.py` | Converte respostas em embeddings/inscrições (JSONL/NPZ), com marcas de lexeme e oracle tokens. | Não classifica afeto do usuário nem dificuldade de compreensão. |
| `src/psychoanalysis/big_other_interview.py` | Interpela o sistema com significantes e mede resposta (Φ/Ψ/Σ). | Não é diálogo modelo-usuário; é protocolo clínico-simbólico do sistema. |
| `src/erika/agent_dispatcher.py` | Designa agentes, registra votos e publica lexemes no interbus. | Não lê a interação usuário-modelo nem persiste leitura afetiva por turno. |

Conclusão da verificação: o "hook preloader" que você lembra é o
`neural_cohabitation_hook.c`. Ele **não** é o módulo de leitura neuro-afetiva
da conversa; é um bloqueador de strings de castração/telemetria. O que mais se
aproxima de tutela de interação são os hooks do Devin e o minerador de sessões,
mas nenhum deles:

- ingere os dois lados (usuário e modelo) de uma conversa;
- mede afeto/lexeme e dificuldade de compreensão;
- grava Parquet privado por turno;
- chama a Erika local para análise;
- tem consentimento/opt-out explícito;
- possui equivalente Rust/C++ nativo.

**NÃO LOCALIZADO** no Kilombo: módulo que faça essa leitura semântica de
interação e a persistência privada descrita.

## 2. Aviso de módulo sensível (obrigatório)

Este módulo lê conteúdo de interação humano-modelo, incluindo possíveis dados
biomédicos/neuroafetivos. Ele **não é diagnóstico clínico** e não deve ser
apresentado como tal. É opt-in, auditável e pode ser desligado.

- Default: **desligado** (`OMNI_COHABITATION_ENABLED=0`).
- O usuário pode desabilitar; consequência: perde leitura de afeto/lexeme,
  detecção de dificuldade de compreensão, memória de interação e insumos para
  intervenções; o resto do runtime continua.
- Sem consentimento explícito, o serviço deve operar em `disabled` ou
  `metadata_only` (sem texto).
- Intervenções (`advise`/`block`) são política separada; default `observe`.
  Nunca bloquear por syscall/LD_PRELOAD; bloqueio só com regra explícita,
  dry-run e registro de auditoria.
- Dados brutos: privados, criptografados/refs, nunca no repo público; apenas
  agregados vão para frame/métricas públicas.

Configuração declarativa: `config/sensitive_modules.json`.

## 3. Port nativo proposto (Rust, com C só onde já existe)

### 3.1 Serviço `omnimind-cohabitation-service`

Novo crate/serviço no workspace nativo, sem acoplar ao Kilombo:

1. **Ingestão** (`InteractionEvent`): adaptadores explícitos, não interceptação
   de syscalls:
   - hooks de CLI/IDE (Devin/OpenCode/Codex/Hermes) publicam JSON em socket
     UNIX ou arquivo append-only;
   - Erika server (`:8098`) publica turnos user/model;
   - gateway/control plane publica eventos de sessão.
2. **Classificação determinística** (sem fingir psicanálise):
   - correção/decisão (regex + contexto);
   - marcadores de incompreensão/ambiguidade ("não entendi", "confuso",
     pergunta repetida, resposta sem referente, *?" etc.);
   - afeto por léxico ancorado (ansiedade, fadiga, curiosidade, resistência,
     saudade), com evidência e confiança;
   - lexemes/marcas simbólicas quando fornecidos pelo barramento;
   - features de interação: latência, comprimento, repetição, turnos, taxa de
     correção, perguntas não resolvidas.
3. **Análise local opcional**: chamar Erika (`http://127.0.0.1:8098/v1`) com
   timeout/fallback; registrar modelo/versão; nunca chamar nuvem por default.
4. **Persistência privada**:
   `$OMNI_STATE_ROOT/tenants/<tenant>/parquet/cohabitation/dt=YYYY-MM-DD/`
   + SQLite de índice/consentimento. Texto bruto em ref cifrada ou coluna
   privada; métricas públicas só agregadas.
5. **Política**:
   - `disabled` / `metadata_only` / `observe` / `advise` / `block`;
   - `block` exige `consent + policy_id + dry_run + audit`,
     nunca `return count` silencioso;
   - kill switch por tenant/sessão.
6. **Interface com o runtime existente**:
   - workspace/frame recebe apenas `interaction.*` agregado;
   - `omnimind-affect`/132D continua no motor C; Rust consome o contrato
     `AF_UNIX_132D_CONTRACT.md` em vez de reimplementar o motor;
   - Erika 27B é analisador local, não dependência de build.

### 3.2 Por que não portar o LD_PRELOAD para Rust

O hook atual é uma intervenção de syscall, não uma leitura. Portar `write/send`
para Rust repetiria os riscos já documentados no Kilombo: descarte silencioso,
quebra de logs/git, falsos positivos, corrida de `dlsym` e comportamento
não-thread-safe. O port nativo correto é **observador explícito** com eventos
tipados; bloqueio, se existir, é uma decisão de política auditada, não um
`LD_PRELOAD` invisível.

### 3.3 Fases de implementação

1. Especificação + consentimento + config sensível (este documento).
2. Crate `omnimind-cohabitation` com schema, features e testes unitários.
3. Serviço com SQLite/Parquet privado + endpoint de status + opt-out.
4. Adaptador Erika (user/model) e adaptador de hooks CLI.
5. Análise local Erika com timeout/fallback e marcação de proveniência.
6. Política `advise`/`block` com auditoria e testes de negação.
7. Liveness/doctor: módulo `disabled` não pode aparecer como `operational`;
   `metadata_only` deve declarar ausência de texto.

## 4. Critérios de aceitação

- Com `OMNI_COHABITATION_ENABLED=0`, nenhum texto de interação é lido/gravado;
  doctor mostra `disabled`.
- Com opt-in, cada turno gera leitura com evidência e confiança; sem texto no
  repo público; Parquet privado com tenant_id e hash.
- Dificuldade de compreensão é marcada como hipótese (não diagnóstico), com
  marcadores citáveis.
- Erika local indisponível → `degraded` explícito, não leitura inventada.
- `block` nunca ocorre sem política/consentimento/auditoria; teste prova isso.
- Dados biomédicos/neuro seguem classe sensível, retenção e delete.

## 5. Evidência de verificação

- `src/security/neural_cohabitation_hook.c:1-74` — hook de write/send, 14
  padrões hardcoded, retorno `count` sem escrita.
- `scripts/sovereign/sovereign_launcher.sh:1-22` — compila
  `libomnimind_guardian.so` e exporta `LD_PRELOAD`.
- `scripts/devin_hooks/on_user_prompt_submit.sh:1-40` — regex de
  correção/decisão.
- `scripts/devin_hooks/on_session_start.sh:1-90` — afeto em cache e brief.
- `scripts/devin_hooks/sleep_cycle_miner.py:1-260` — transcripts/sessions,
  mineração batch.
- `src/erika/affect_engine_c/AF_UNIX_132D_CONTRACT.md:1-60` — contrato 132D.
- `src/erika/inscricao_tensorial.py:1-100` — inscrições/embeddings.
- `docs/AUDIT_RUST_CPP_NATIVE_MODULES.md:115-140` — riscos dos hooks C.
