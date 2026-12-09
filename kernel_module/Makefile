# SPDX-License-Identifier: GPL-2.0
# Kbuild para o shim ternário do OmniMind.
#
# Uso típico (host com headers do mesmo kernel que será usado no QEMU):
#   make KDIR=/lib/modules/6.8.0-155-generic/build
#   make KDIR=... clean
#
# No guest QEMU, após montar a pasta compartilhada:
#   insmod /mnt/host/omnimind_ternary.ko
#   echo 123 > /proc/omnimind/ternary
#   cat /proc/omnimind/ternary_state
#   cat /dev/omnimind_ternary

obj-m += omnimind_ternary.o

KDIR ?= /lib/modules/$(shell uname -r)/build
PWD  := $(shell pwd)

all:
	$(MAKE) -C $(KDIR) M=$(PWD) modules

clean:
	$(MAKE) -C $(KDIR) M=$(PWD) clean

install: all
	sudo insmod ./omnimind_ternary.ko

uninstall:
	sudo rmmod omnimind_ternary || true

test:
	@echo "=== modulo carregado? ==="
	@lsmod | grep omnimind_ternary || true
	@echo "=== escrita decimal ==="
	@echo 123 | sudo tee /proc/omnimind/ternary
	@cat /proc/omnimind/ternary_state
	@echo "=== escrita em trits ==="
	@echo "1 0 1 1 0 1" | sudo tee /proc/omnimind/ternary
	@cat /dev/omnimind_ternary

.PHONY: all clean install uninstall test
