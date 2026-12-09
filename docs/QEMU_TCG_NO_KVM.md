# QEMU sem KVM (TCG) — receita verificada na VM (2026-12-09)

**Motivo:** esta VM não expõe `/dev/kvm` (confirmado: *No such file or directory*). Sem
KVM, o QEMU usa **TCG** (emulação por software) — é o acelerador padrão quando nenhum
outro está disponível (documentação oficial de invocação do QEMU). A comunidade usa
`-accel tcg` explícito com as opções abaixo para reduzir a perda de desempenho.

## Flags recomendadas (comunidade / docs QEMU)

```bash
qemu-system-x86_64 \
  -M q35 \
  -accel tcg,thread=multi,tb-size=256 \
  -cpu max \
  -smp 2 -m 512 \
  -nographic -no-reboot \
  -kernel vmlinuz-lts -initrd initramfs.gz \
  -append "console=ttyS0 quiet panic=-1"
```

- `-accel tcg,thread=multi`: uma thread TCG por vCPU (usa mais núcleos do host).
- `tb-size=NN`: cache de tradução (MiB) — 128–512 é o usual; ajuda em cargas longas.
- `-cpu max`: expõe o superconjunto de features do alvo (necessário para kernels modernos).
- Evite `icount` junto com `thread=multi` (incompatíveis em TCG).
- Alternativa de máquina: `-M pc` (i440fx) se `q35` não bootar; `-M q35` é o default moderno.
- Disco: `-drive file=disco.qcow2,if=virtio,format=qcow2` (virtio é o mais rápido em TCG).
- Rede: `-netdev user,id=n0 -device virtio-net-pci,netdev=n0`.
- 9p (host share): `-virtfs local,path=./share,mount_tag=hostshare,security_model=none`.
- ivshmem (OMNIHOT1): `-object memory-backend-file,id=omnihot1,mem-path=/tmp/omnihot1.shm,size=16M,share=on -device ivshmem-plain,memdev=omnihot1`.

## Prova de boot executada nesta VM (TCG, sem KVM)

```
QEMU emulator version 8.2.2 (Debian 1:8.2.2+ds-0ubuntu1.20)
OMNIMIND_QEMU_TCG_BOOT_OK
kernel: 6.6.134-0-lts
cpus: 2
mem_kb: 481064
```

Receita mínima usada:
1. Kernel: Alpine netboot `vmlinuz-lts` (6.6.134, ~11 MB).
2. Initramfs: `busybox-static` + `/init` que monta proc/sys/dev, imprime o marcador e
   desliga (`poweroff -f`); empacotado com `cpio -o -H newc | gzip`.
3. Comando exatamente como acima (`-accel tcg,thread=multi,tb-size=256 -cpu max`).
4. Log completo em `/tmp/kilo/qemu_tcg/boot.log` (não versionado).

## Notas do livro e do repo (auditoria existente)

- `MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:53` registra auditoria conjunta
  kernel/QEMU/FFI/SHM em 19/11: **zero interseção ABI** entre o DKMS real
  (`sovereign_module.c`, procfs `/proc/omnimind/*`, s64×1000) e o `qemu_kernel_module`
  (chrdev `/dev/omnimind*`). Ou seja: testar o chrdev no QEMU **não valida** o módulo DKMS real.
- O livro (`livro_vfinal.md:12779,13082,15056`) registra divergência de versão do módulo
  (`dkms.conf 0.3.0` vs `sovereign_module.c 0.2.0`) — reconciliar antes de instalar.
- O arquivo `research/omnimind_native_audit_20261119/DEVIN_QEMU_DKMS_NATIVE_AUDIT.md`
  (20,7 KB) é **citado** pelo manual, mas **não está presente** neste snapshot do repo
  (verificado). Recuperar do i5 se for usar como evidência formal.

## Segurança / i5

- O QEMU/TCG é o ambiente seguro para validar o módulo e o protocolo OMNIHOT1 **sem tocar**
  no kernel real. No i5, não rode `make install/load`, `insmod`/`rmmod`, cgroup/renice ou
  `systemctl` sem backup e janela de manutenção: um erro de módulo derruba o host.
- TCG é ~5–20× mais lento que KVM; use-o para correção funcional e de ABI, não para
  benchmarks de desempenho.
