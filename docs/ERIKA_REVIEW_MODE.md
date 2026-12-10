# Modo revisão da Erika (código/mudanças)

> STATUS: BASE / RASCUNHO — fluxo proposto; usar com verificação humana/
> automatizada antes de aplicar.

## Para que serve

A Erika revisa mudanças no sistema: diffs, arquivos, portas, correções de
segurança, testes e impacto. A revisão é uma captura/análise independente, não
uma substituição de teste ou de aprovação humana. O objetivo é encontrar
erros, riscos e pontos que o autor pode ter pulado, com evidência.

## Fluxo

1. **Coletar**: `git diff`/arquivos, intent, comandos de teste e saída, ambiente
  /versões, restrições de licença/segurança. Incluir o diff completo ou
   trechos por arquivo; não depender de memória.
2. **Contextualizar**: identificar linguagem/framework, fronteira
   Apache-2.0/GPL-2.0 (kernel), dados/PHI/segredos, escopo e o que não deve
   ser mudado.
3. **Enviar para a Erika** com `prompts/erika_review_code.md`; escolher modelo
   por capacidade/dinâmica (550B free/longo quando disponível; Solar Mini 4.5
   para diff curto; crédito só autorizado). Usar `max_tokens` adequado (1024+
   para diff/debug) e `enable_thinking=true` quando a análise exigir raciocínio
   explícito.
4. **Receber**: veredito, achados com `arquivo:line`, evidência, severidade,
   correção mínima e como verificar; pontos positivos; testes rodados/não
   rodados; limitações.
5. **Validar**: re-ler os achados no código, rodar os comandos/teste sugerido,
   checar se o achado é real/falso positivo. Não aplicar patch automaticamente.
6. **Registrar**: salvar a revisão (sem segredos/PHI), o diff/commit de entrada,
   modelo/params, data e veredito; atualizar o índice/ADR se for decisão.
7. **Aplicar/aprovar**: humano ou agente validado; depois rodar testes e novo
   diff; commit/push se autorizado. Backup antes de mudança substancial.

## Formato de saída esperado

- Veredito: aprovar / aprovar com ressalvas / reprovar.
- Achados: severidade, `arquivo:line`, evidência, impacto, correção mínima,
  verificação.
- Testes: executados/não executados/falhas reais.
- Limitações/incerteza.
- Ação necessária antes de merge/aplicar.

## Integração operacional

- Usar `review_loop.py`/fluxos de revisão existentes quando o contexto do
  `omni_worker` se aplicar; aqui o foco é o `omnimind-native` e mudanças do
  sistema.
- Para diff grande, dividir por arquivo/módulo; priorizar crítico/alto; pedir
  truncamento/arquivos específicos em vez de perder evidência.
- Registrar a revisão em `/tmp/omnimind/erika_review/reviews` ou repo autorizado;
  o backup pode incluir essa pasta (ver `config/backup_supervisor.local.json`).
- Não usar revisão como substituto de `pytest`, `bash -n`, `security_check` ou
  teste de restore.

## Modelos/capacidade

- Descoberta dinâmica; não fixar 550B/Solar por a priori. Verificar disponibilidade,
  contexto, preço/capacidade e rotação de free.
- 550B free para diff/contexto longo; Solar Mini 4.5 para curto/com crédito;
  Erika local para revisão de código quando a tarefa for ela.
- Pensamento: `enable_thinking=true` ajuda em raciocínio; `false` para
  respostas curtas/formatadas. Registrar o que foi usado.

## Segurança/licença

- Não expor segredos/PHI; redigir e marcar se encontrados.
- Não fundir Apache-2.0 e GPL-2.0; o kernel `omnimind_ternary.c` permanece
  GPL-2.0 fora do escopo Apache.
- Não copiar código/dados de `omni_worker` privado; propostas genéricas/referências.
- Não aplicar alteração que exija publicação/upload/push sem aprovação.
