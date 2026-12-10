# Protocolo de revisão de documentos, READMEs e decisões

## Princípio

Nenhum documento, README ou decisão é "final" por ser escrito. Todos passam por
avaliação antes de virar referência pública. O repositório é privado enquanto a
base não estiver revisada.

## Status

- `BASE` — rascunho; pode conter imprecisões, caminhos ainda não sanitarizados
  e referências pendentes. Não citar como estável.
- `EM REVISÃO` — alguém está checando factualidade, licença, testes e segredos.
- `REVISADO` — checklist concluído, com data e responsável registrados.
- `NÃO FINALIZADO` — decisão ou documento depende de validação externa
  (jurídica, de dados, de hardware ou de teste).

Toda mudança de status deve registrar data, quem revisou e o que ficou pendente.

## Checklist

1. **Verdade/factual**: afirmações constem de arquivos, testes ou métricas
   consultadas; distinguir medido, inferido e especulativo.
2. **Caminhos e links**: caminhos relativos quando o documento for público;
   sem `/home`, `/content`, `/tmp`, IPs, nomes de máquina ou IDs internos.
3. **Segredos/PHI**: nenhum token, chave, senha, dado pessoal ou peso/Parquet
   versionado; rodar `scripts/security_check.sh`.
4. **Licença**: código original Apache-2.0; GPL-2.0 de
   `kernel_module/omnimind_ternary.c` preservado e fora do escopo Apache-2.0;
   dependências e conteúdo de terceiros declarados.
5. **Testes**: comando/versionamento, resultado e escopo; não marcar "passou"
   sem execução registrada.
6. **Idioma/ortografia**: português limpo, sem erros do autor; nomes de módulos,
   classes e teoria consistentes; sem duplicação de seções.
7. **Rastreabilidade**: decisão vinculada a ADR/data/commit/evidence; alternativas
   e consequências registradas; não apagar histórico de decisões.
8. **Público/privado**: dados públicos no Hugging Face; privados separados;
   `public_hf_only=true` e gate de sanitização antes de publicar.

## ADR

Use `docs/adr/NNNN-titulo.md` para decisões relevantes. Registre:

- contexto e problema;
- opções consideradas;
- decisão e justificativa;
- consequências e riscos;
- status (proposto/aceito/substituído/derogado), data, decisor;
- evidências (arquivos, testes, comandos) e pendências.

ADR não apaga decisões antigas: substitui por referência e mantém o histórico.

## Publicação

Antes de tornar público:

- sanitizar caminhos, segredos, PHI e binários;
- rodar `bash scripts/security_check.sh` e o sanitizer;
- confirmar `LICENSE`, `README`, `CONTRIBUTING`, `SECURITY` e índice de docs;
- rodar os testes e gates de CI;
- abrir revisão/PR; aprovar humana/Artífice;
- registrar data, versão, hashes e pendências no status.

## Manutenção

- Revisar por change, não por ansiedade: cada alteração relevante passa pelo
  checklist.
- Não repetir erros de digitação do autor; corrigir e registrar a correção.
- Manter os `MAPAMENTO_*` como base até uma revisão explícita; depois, atualizar
  status para `REVISADO` ou `NÃO FINALIZADO` com o motivo.
