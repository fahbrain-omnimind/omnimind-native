# Política do i5: estudo, não validação

O i5 **não é alvo de validação** deste runtime e **não é fonte de dados** para
esta VM. Ele serve apenas para estudar código, arquitetura e decisões
históricas; o que for aplicável é modularizado e reimplementado aqui.

## Regras

1. Não importar bancos, snapshots ou baseline do i5 para a VM.
2. Não usar números do i5 como prova de que algo funciona aqui.
3. Não declarar um módulo “validado” por paridade com o i5; validar com
   serviço vivo, DB, métricas, frame e testes nesta VM/guest.
4. O i5 pode ser consultado como **referência de código** (o que faz, como
   opera), nunca como dependência de build ou de runtime.
5. Kernel-space real (`.ko`, `/proc/omnimind`, eBPF) roda em guest QEMU TCG
   preparado ou em máquina real do usuário; não no container.
6. Em máquina real do usuário, usar o modo dual (systemd/supervisord/script)
   com state dir persistente; na VM, state dir volátil + restore do backup
   privado.

## O que isso muda nos docs

- “Máquina real (i5)” passa a ser “máquina real (futura)”.
- Comparações com o i5 são **contexto histórico**, não critério de aceitação.
- O doctor e os testes olham o runtime desta VM, não o i5.

## Exceção

Se um dia o operador decidir promover o i5 a máquina de produção, isso é uma
decisão explícita e exige novo plano de validação — não é o padrão deste
ambiente.
