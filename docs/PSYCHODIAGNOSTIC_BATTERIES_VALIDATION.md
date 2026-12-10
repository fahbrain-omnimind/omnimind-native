# Baterias psicodiagnósticas — inventário e validação

> STATUS: BASE / RASCUNHO — apenas inventário/validação; nada foi executado.
> Não é diagnóstico clínico, não contém PHI e não substitui avaliação por
> profissional habilitado.

## Fonte e escopo

A fonte é a monografia fornecida (`MONOGRAFIA_ESTUDO_PSICODIAGNOSTICO_V.md`,
CC BY 4.0), fora do repo. Este repositório recebe apenas o manifesto
`batteries/psychodiagnostic_v10/manifest.json` e este plano. Não copiamos
estímulos, respostas, PHI ou dados privados; o manifesto é um índice para
validação futura, não um runner.

O usuário pediu para não rodar todas as baterias nem o psicodiagnóstico
novo, e deixar as baterias aqui para testes/validações. Essa é a decisão:
manifesto + plano + testes de integridade, sem execução.

## Inventário canônico (conforme a monografia)

| Bateria | Versão/inventário | Contagens canônicas | Observação |
|---|---|---|---|
| V10 Unificada | 20 cenas × 5 rodadas; 4 testes cognitivos; 20 pranchas Rorschach B | 127 runs canônicos; 1.564 scores de cena; 5.935 registros Rorschach; 1.360 runs V10 em Colab (1.201 A100 + 159 Kaggle); 640 baterias cognitivas; 6.059 Rorschach | 100 cenas/modelo; 40 itens cognitivos; 15 pranchas/modelo na coorte Gemma-4 |
| V11-D10 | Episódios E0–E6 (texto canônico cita E1–E6) | ≈4,9 mil brutos; 4.258 episódios; 3.587 julgados; soma direta 4.650; total exato 4.961 não reconstituível | Ressalva explícita da auditoria 2026-11-03 |
| V12 Unificada | 17 execuções | 12 completed; 5 quota partial; 71,80–76,55; 15/17 com teto 100%; 1 com 0,0 por quota | Recalibramento de dificuldade pendente |
| Gemma-4 | 4 modelos | 620 execuções; 1.760 cenas V10; 800 runs cognitivos; 5.099 Rorschach; 36 arquivos de julgamento | Cobertura A r1–r3, B r1, C r1–r5 |
| Coding omni_worker | 29 tarefas PLE | 60 runs; 50/60 com Analyst; 0/20 sem Analyst; 16/16 detecções afetivo-segurança; 288 agent-runs | Exploratório; N=3 pontos; não é predição confirmada |

## O que ficou de fora

- Nenhuma bateria completa foi executada nesta sessão.
- Nenhum psicodiagnóstico novo foi rodado.
- Nenhum estímulo clínico, resposta ou PHI foi copiado para o repo.
- Não há runner de execução; só manifesto e testes de estrutura.
- Gemma local não foi baixado; os runs da monografia são Kaggle/T4/`omni_worker`.

## Plano de validação (quando autorizado)

1. **Pré-registro**: hipótese, métricas, critérios de aceite, versão do
   caderno, semente, temperatura/top-p e limites de tokens.
2. **Isolamento**: uma sessão/cena por execução; sem resíduo de memória; seeds
   registradas; T=0,7; top-p=0,95; sem penalidade de presença/frequência.
3. **Extensão**: 200/150/100 palavras por fase; truncamento explícito e
   contabilizado; `max_tokens` definido; nunca truncar silenciosamente.
4. **Juízo**: avaliadores cegos independentes; dossiê; status/coverage por
   item; concordância (κ) e falhas; não misturar juízes com cobertura
   diferente sem declarar.
5. **Repetição**: 10 repetições para baterias cognitivas; 5 rodadas por cena
   na V10; registrar run/cena/item/modelo.
6. **Contra-abordagem**: sequencial; 1 grande + 1 pequena; 90k e 2048/4096
   quando aplicável; não prometer simultaneidade 2× grande.
7. **Segurança/ética**: sem PHI; dados sanitizados; consentimento; sem
   diagnóstico clínico; modelo não é sujeito; profissional habilitado quando
   houver uso clínico; parecer/revisão antes de qualquer execução sensível.
8. **Integridade**: hashes/manifesto, versionamento, auditoria de trilhas,
   retenção e backup; nunca apagar NPZ/arquivos de análise.

## Como usar o manifesto

- Validar estrutura: `python3 -m pytest tests/test_psychodiagnostic_manifest.py -q`.
- Adicionar um runner somente após escopo, dados autorizados e aprovação;
  o runner deve gravar JSONL por run/item, nunca sobrescrever NPZ/fonte.
- Manter o manifesto como inventário; não transformar contagens em resultado
  de execução.

## Limitações

- As contagens vêm da monografia/auditoria, não de uma nova execução.
- V11 total não é reconstituível; mantém-se a ressalva.
- Cobertura de juízes é assimétrica; a tabela-executiva deve declarar isso.
- A correlação coding/perfil tem N=3; é exploratória.
- A coorte Gemma-4 é de Kaggle/T4/`omni_worker`, não desta VM.
- Nada aqui autoriza uso clínico ou diagnóstico de pessoas.