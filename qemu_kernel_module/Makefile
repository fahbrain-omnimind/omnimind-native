# Makefile for OmniMind Ternary QEMU Kernel Module
# Builds the kernel module for testing in QEMU VM

KERNEL_DIR ?= /lib/modules/$(shell uname -r)/build
CARGO = cargo
TARGET = x86_64-unknown-linux-gnu
MODULE_NAME = omnimind_ternary

# Default: build for current kernel
all: kernel-module

# Build the Rust kernel module
kernel-module:
	$(CARGO) build --release --manifest-path=Cargo.toml --target=$(TARGET)
	@echo "Kernel module built at target/$(TARGET)/release/$(MODULE_NAME).ko"

# Build for specific kernel (cross-compile)
kernel-module-kernel:
	KERNEL_DIR=$(KERNEL_DIR) $(CARGO) build --release --manifest-path=Cargo.toml --target=$(TARGET)

# Install module to system (requires root)
install: kernel-module
	sudo cp target/$(TARGET)/release/$(MODULE_NAME).ko /lib/modules/$(shell uname -r)/extra/
	sudo depmod -a

# Load module into kernel
load:
	sudo insmod target/$(TARGET)/release/$(MODULE_NAME).ko
	@echo "Module loaded. Check dmesg for output."

# Unload module
unload:
	sudo rmmod $(MODULE_NAME)
	@echo "Module unloaded."

# Test in QEMU VM (with shared /dev/shm/omnimind_consciousness via ivshmem-plain)
SHM_PATH ?= /dev/shm/omnimind_consciousness
qemu-test: kernel-module
	@echo "Starting QEMU VM for kernel module + OMNIHOT1 ivshmem testing..."
	@truncate -s 16M $(SHM_PATH)
	qemu-system-x86_64 \
		-kernel /boot/vmlinuz-$(shell uname -r) \
		-initrd /boot/initrd.img-$(shell uname -r) \
		-append "console=ttyS0 root=/dev/sda1" \
		-nographic \
		-m 2G \
		-smp 2 \
		-drive file=omnimind-test.img,format=raw \
		-netdev user,id=net0 -device virtio-net-pci,netdev=net0 \
		-virtfs local,path=./target/$(TARGET)/release,mount_tag=hostshare,security_model=none \
		-object memory-backend-file,id=omnihot1_shm,mem-path=$(SHM_PATH),size=16M,share=on \
		-device ivshmem-plain,memdev=omnihot1_shm \
		-monitor stdio

# Create test disk image
create-test-image:
	qemu-img create -f raw omnimind-test.img 4G
	mkfs.ext4 omnimind-test.img
	mkdir -p /mnt/omnimind-test
	sudo mount -o loop omnimind-test.img /mnt/omnimind-test
	sudo debootstrap --arch=amd64 bookworm /mnt/omnimind-test http://deb.debian.org/debian
	sudo umount /mnt/omnimind-test

# Run tests in QEMU (automated)
qemu-test-auto: kernel-module create-test-image
	@echo "Running automated QEMU test..."
	timeout 120 qemu-system-x86_64 \
		-kernel /boot/vmlinuz-$(shell uname -r) \
		-initrd /boot/initrd.img-$(shell uname -r) \
		-append "console=ttyS0 root=/dev/sda1 init=/test-script.sh" \
		-nographic \
		-m 2G \
		-smp 2 \
		-drive file=omnimind-test.img,format=raw \
		-virtfs local,path=./target/$(TARGET)/release,mount_tag=hostshare,security_model=none \
		-chardev stdio,id=char0,mux=on,signal=off \
		-serial chardev:char0 \
		-monitor none

# Clean build artifacts
clean:
	$(CARGO) clean
	rm -f omnimind-test.img

# Lint
lint:
	$(CARGO) clippy --manifest-path=Cargo.toml --target=$(TARGET) -- -D warnings

# Format
fmt:
	$(CARGO) fmt --manifest-path=Cargo.toml

.PHONY: all kernel-module kernel-module-kernel install load unload qemu-test create-test-image qemu-test-auto clean lint fmt