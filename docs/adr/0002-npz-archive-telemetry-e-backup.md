# ADR-0002 — NPZ ativos/arquivados, análise, backup e telemetria

> STATUS: PROPOSTO/BASE — aceitar após testes/restore e revisão.

## Contexto

O Erika 27B gera NPZ de hidden states/MPS por turno e os arquiva. O usuário
exige que NPZ sejam sempre salvos, inclusive os arquivados, e reanalisados a
base do próprio sistema-modelo; backup manual/processo a cada 30 min e em
mudanças substanciais; telemetria de PID/memória/feedback/input-output; e
atenção a OOM/acúmulo. A VM pode cair em até ~24 h.

## Decisão

1. **NPZ não são apagados/renomeados pela análise.** O servidor mantém 64
   ativos e arquiva os antigos; `scripts/analyze_npz_archive.py` processa
   ativos + arquivados, grava JSONL por arquivo e summary, com hash/size e
   métricas por camada. Não grava vetores brutos; 0600.
2. **Backup inclui ativos, arquivados, logs/probes, `activations.jsonl`,
   análise e telemetria.** O supervisor roda a cada 30 min, valida
   manifesto/hashes/remote e só marca `valid` após upload/verificação; retenção
   2 válidos. Config local ignorada; exemplo/docs versionados.
3. **Telemetria read-only**: PID/RSS/VSZ/CPU, GPU, NPZ, backup, feedback
   (tokens/métricas) e probe opcional. Não grava prompt/resposta brutos; probes
   explícitos ficam privados em `/tmp/.../logs/probes`. Um proxy/log de I/O real
   ainda é necessário para capturar tudo.
4. **Pensamento/max tokens**: `enable_thinking` pode ser ligado por requisição;
   max 512/1024 testados; 90k single-request é o caso validado. Concorrência
   de duas cargas grandes não é prometida (500 observado).
5. **omni_worker**: mapa/read-only, sem copiar/transferir; validações pequenas
   só com escopo; revisão Erika com evidência/testes; autonomia ampliada só
   com aprovação.
6. **Erika review**: fluxo com diff/intento/testes, veredito, achados
   `arquivo:line`, limitações; não aplica patch nem substitui teste.

## Consequências

- Discurso/NPZ cresce (ativos 64 + archive); backup cresce e retenção 2
  limita; precisa monitorar disco/retenção.
- Análise de 129 NPZ leva ~15 s; a cada 30 min é aceitável; aumentar arquivo
  exige ajuste/limite.
- Backup inclui dados privados/probes; permanece em GDrive privado/local
  0700/0600; não publicar.
- RSS do llama-server pode crescer (~+308 MB em 10 probes curtos); causa não
  atribuída; monitorar VRAM/RSS e reiniciar se crescimento sem limite.
- Não há prova de 90k em série longa, 1 grande+1 pequena, visão (sem mmproj)
  ou restore completo; esses são pendentes.

## Validação executada

- 133 NPZ (64/69), 0 erros de análise.
- Backup `20261210T133109Z-fdc6826c`: valid, 353 arquivos,
  127.073.562 bytes, remoto, sem erros/avisos; inclui logs de 90k coding.
  Backup `20261210T130225Z-278acf79` (344/122.191.160) permanece válido.
- 14 testes novos/operacionais passam; `bash -n`/py_compile OK.
- 10 probes curtos: VRAM 19.490 MiB antes/depois; RSS llama-server +~308 MB;
  RAM 52 GiB/47 GiB disponíveis; sem OOM.
- Thinking 512: 147 completion/11,39 s; coding 1024: 326/24,46 s; ambos
  `stop` e respostas corretas.
- Duas cargas grandes simultâneas: HTTP 500; sequencial OK.

## Pendente

- Drill de restore completo; série 90k/longa; 1 grande+1 pequena; 2048/4096;
  causar/mitigar RSS; proxy/log de I/O real; revisão Erika em mudança real;
  decisão de autonomia/frentes do omni_worker.
