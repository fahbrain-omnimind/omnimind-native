# Realidade da VM: proc nativo, QEMU/TCG e o que é degradação de verdade

## 1. Função, não nome

A VM não tem o kernel Linux do OmniMind, então `/proc/omnimind` não existe.
Isso **não é degradação**: a função de “ver e escutar processos” é exercida
pelo `/proc` nativo da VM.

- O `omnimind-workspace-service` registra a fonte como
  `mode=vm_native_proc`, com `vm_proc_root=/proc`, `vm_proc_available=true`
  e `process_count` real.
- `host_signal` continua lendo `/proc/stat`, `/proc/meminfo`, `/proc/loadavg`,
  cgroups e `nvidia-smi`.
- `/proc/omnimind` e `.ko` são um **recurso de kernel real**; quando existirem
  (guest QEMU ou i5), a mesma função passa a `mode=kernel_proc`.

O doctor só marca falha se **nem** `/proc` nativo existir. Ausência de
`/proc/omnimind` não derruba o runtime da VM; ausência de fonte real de
processos derruba.

## 2. QEMU no Colab/VM sem KVM

O container não expõe `/dev/kvm`. O QEMU usa **TCG** (emulação por software).
Receita mínima:

```bash
qemu-system-x86_64 \
  -M q35 \
  -m 4G \
  -cpu max \
  -smp 2 \
  -accel tcg,thread=multi \
  -hda disco.qcow2 \
  -vnc :0
```

- `-cpu max`: habilita o superconjunto de instruções do emulador.
- `-smp 2` (ou `-smp sockets=1,cores=2,threads=1`): ajuste aos vCPUs da VM.
- `-accel tcg,thread=multi`: usa múltiplas threads do host; evita travar.
- `-hda disco.qcow2`: disco qcow2; alternativa `-drive file=...,if=virtio,format=qcow2`.
- `-vnc :0`: acesso gráfico em `localhost:5900` (túnel/SSH conforme o caso).
- `-nographic` + `-serial mon:stdio` quando não houver VNC.
- 9p: `-virtfs local,path=./share,mount_tag=hostshare,security_model=none`.
- ivshmem (OMNIHOT1): `-object memory-backend-file,id=omnihot1,mem-path=/tmp/omnihot1.shm,size=16M,share=on -device ivshmem-plain,memdev=omnihot1`.

Script: `scripts/qemu_vm_reality.sh --disk disco.qcow2 [--mem 4G] [--smp 2] [--vnc :0]`.

## 3. O que o guest QEMU resolve (e o que não resolve)

Resolve:
- kernel guest com headers e `CONFIG_RUST=y` para compilar/carregar `.ko`;
- `/proc/omnimind` real, eBPF com BTF/root no guest;
- validação de ABI do módulo sem tocar no kernel do host.

Não resolve:
- GPU: TCG não acelera CUDA; a L4 continua no host/VM, não no guest;
- performance: TCG é ~5–20× mais lento que KVM;
- systemd no host: o guest pode ter, mas o supervisor da VM continua script.

## 4. Camadas de verdade

| Camada | Fonte na VM | Fonte no guest/i5 |
|---|---|---|
| Processos | `/proc` nativo | `/proc/omnimind` + `/proc` |
| Memória/CPU | `/proc/stat`, `/proc/meminfo`, cgroups | idem + órgãos do kernel |
| GPU | `nvidia-smi` (L4) | sem GPU no guest TCG |
| Dodecatíade | sensores da máquina + JSON/Parquet | idem |
| Módulo `.ko` | ausente (não é falha) | presente |

Regra: **o que a VM tem é lido como real; o que ela não tem é limite de
ambiente, não “degraded” automático.**

## 5. Doctor

Com a VM saudável, o doctor deve dar `OVERALL operational` (exit 0) mesmo com
`proc_omnimind=False` e `kernel_module=False`, desde que:
- os 4 serviços estejam vivos;
- ciclos e DBs avancem;
- o frame OMNIHOT1 tenha as 12 casas + host/workspace;
- `/proc` nativo esteja disponível.

Se `/proc` nativo faltar, aí sim é falha. Se o guest/i5 estiver em uso, o
`mode=kernel_proc` aparece no relatório.
