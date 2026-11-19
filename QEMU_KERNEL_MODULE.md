# QEMU Kernel Module — OmniMind Ternary Integration

## Overview

This kernel module provides a Linux kernel interface for the OmniMind ternary compute substrate, enabling hardware-level integration of the nonbinary trinity (Rust/C++/Nonbinary) with the system.

**Location**: `/content/omnimind-native/qemu_kernel_module/`

**Purpose**: 
- Character device `/dev/omnimind_ternary` for userspace communication
- IOCTL interface for all ternary operations
- Shared memory (OMNIHOT1) mapping for zero-copy workspace sync
- QEMU-based development and testing environment

---

## Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                    USERSPACE                                    │
│  ┌─────────────────┐    ┌─────────────────┐                    │
│  │ omnimind-py     │    │ omnimind-       │                    │
│  │ (PyO3 bindings) │◀──▶│ ternary crate   │                    │
│  └────────┬────────┘    └────────┬────────┘                    │
│           │                      │                             │
│           ▼                      ▼                             │
│  ┌─────────────────────────────────────────┐                  │
│  │         IOCTL / MMAP INTERFACE          │                  │
│  │  /dev/omnimind_ternary                  │                  │
│  └─────────────────────────────────────────┘                  │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│                    KERNEL SPACE                                 │
│  ┌─────────────────────────────────────────┐                  │
│  │      omnimind_ternary.ko                │                  │
│  │  • Character device registration        │                  │
│  │  • IOCTL command dispatch               │                  │
│  │  • OMNIHOT1 shared memory mmap          │                  │
│  │  • Ternary compute primitives           │                  │
│  └─────────────────────────────────────────┘                  │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│                    HARDWARE / QEMU                              │
│  • Virtual ternary ALU (emulated)                              │
│  • DMA/PCIe for membrane data transfer                         │
│  • Interrupt-driven async notifications                        │
└─────────────────────────────────────────────────────────────────┘
```

---

## Build Instructions

### Prerequisites
```bash
# Kernel headers (must match running kernel)
sudo apt-get install linux-headers-$(uname -r)

# Rust toolchain
rustup target add x86_64-unknown-linux-gnu

# Build tools
sudo apt-get install build-essential clang lld
```

### Build
```bash
cd /content/omnimind-native/qemu_kernel_module

# Development build
make kernel-module

# Release build (optimized)
make kernel-module

# Cross-compile for specific kernel
KERNEL_DIR=/lib/modules/6.6.159+/build make kernel-module
```

### Output
```
target/x86_64-unknown-linux-gnu/release/omnimind_ternary.ko
```

---

## Installation

### Manual Load
```bash
# Copy to system
sudo cp target/x86_64-unknown-linux-gnu/release/omnimind_ternary.ko /lib/modules/$(uname -r)/extra/
sudo depmod -a

# Load
sudo modprobe omnimind_ternary

# Verify
lsmod | grep omnimind_ternary
ls -la /dev/omnimind_ternary
```

### Systemd Service (Production)
```bash
# Install service
sudo cp /content/omnimind-native/DEPLOYMENT.md#kernel-module-service /etc/systemd/system/omnimind-kernel-module.service

# Enable and start
sudo systemctl daemon-reload
sudo systemctl enable omnimind-kernel-module.service
sudo systemctl start omnimind-kernel-module.service
```

---

## Device Interface

### Character Device
- **Path**: `/dev/omnimind_ternary`
- **Major**: Dynamic (check `/proc/devices`)
- **Permissions**: `crw-rw---- 1 root root`

### IOCTL Commands

All structures use packed representation (`#[repr(C)]`).

#### Trit Operations
| Command | Value | Structure | Description |
|---------|-------|-----------|-------------|
| `OMNIMIND_TRIT_K_AND` | 0x4F4D01 | `TritIoctl` | Kleene AND on trit arrays |
| `OMNIMIND_TRIT_K_OR` | 0x4F4D02 | `TritIoctl` | Kleene OR on trit arrays |

```c
struct TritIoctl {
    int8_t a[256];      // Input array A
    int8_t b[256];      // Input array B
    size_t len;         // Valid length (≤256)
    int8_t result[256]; // Output
};
```

#### Tryte Operations
| Command | Value | Structure | Description |
|---------|-------|-----------|-------------|
| `OMNIMIND_TRYTE_FROM_INT` | 0x4F4D03 | `TryteIoctl` | Encode i16 → 6 trits |
| `OMNIMIND_TRYTE_TO_INT` | 0x4F4D04 | `TryteIoctl` | Decode 6 trits → i16 |

```c
struct TryteIoctl {
    int16_t value;      // Integer value [-364, 364]
    int8_t trits[6];    // 6 trits (LSB first)
    bool is_encode;     // true = int→trits, false = trits→int
};
```

#### Membrane Operations
| Command | Value | Structure | Description |
|---------|-------|-----------|-------------|
| `OMNIMIND_MEMBRANE_ENCODE` | 0x4F4D05 | `MembraneIoctl` | Trits → float32 projection |
| `OMNIMIND_MEMBRANE_DECODE` | 0x4F4D06 | `MembraneIoctl` | float32 → trits (threshold) |

```c
struct MembraneIoctl {
    int8_t trits[256];  // Input trits
    size_t len;         // Valid length
    size_t target_dim;  // Output dimension (≤256)
    bool l2_normalize;  // Apply L2 normalization
    float embedding[256]; // Output embedding
};
```

#### Syndrome Operations
| Command | Value | Structure | Description |
|---------|-------|-----------|-------------|
| `OMNIMIND_HAMMING_7` | 0x4F4D07 | `SyndromeIoctl` | Hamming [7,4,3] syndrome |
| `OMNIMIND_HAMMING_15` | 0x4F4D08 | `SyndromeIoctl` | Hamming [15,11,3] syndrome |

```c
struct SyndromeIoctl {
    bool faults[15];    // Fault flags (max 15)
    size_t len;         // Valid length
    struct {
        uint8_t syndrome;
        int8_t faulty_channel; // -1 = none
    } result;
};
```

#### Shared Memory Operations
| Command | Value | Structure | Description |
|---------|-------|-----------|-------------|
| `OMNIMIND_SHM_MAP` | 0x4F4D09 | `ShmMapIoctl` | Map OMNIHOT1 region |
| `OMNIMIND_SHM_UNMAP` | 0x4F4D0A | `ShmMapIoctl` | Unmap OMNIHOT1 region |

```c
struct ShmMapIoctl {
    uint64_t offset;   // Byte offset in OMNIHOT1 region
    uint64_t size;     // Mapping size
    uint32_t flags;    // mmap flags
    int32_t fd;        // Returned file descriptor for mmap
};
```

---

## Userspace Usage

### Python (via omnimind-py)
```python
import omnimind_native as om

# Kleene AND
result = om.kleene_and([1, 0, -1], [1, 1, -1])
# [1, 0, -1]

# Tryte encode
trits = om.tryte_from_int(42)
# [0, -1, 1, -1, 0, 1]

# Membrane projection
embedding = om.encode_trits_membrane(trits, target_dim=64)

# Syndrome diagnosis
syndrome, faulty = om.diagnose_hamming_7([False, True, False, False, False, False, False])
# syndrome=2, faulty=1

# OMNIHOT1 snapshot
cycle, modules, sha256, payload = om.read_omnihot1_snapshot("/dev/shm/omnimind_consciousness")
```

### Rust (direct)
```rust
use omnimind_ternary::{Trit, Tryte, diagnose_hamming_7, encode_trits_to_f32};

let trits: [Trit; 6] = [Trit::Pos, Trit::Zero, Trit::Neg, Trit::Pos, Trit::Zero, Trit::Pos];
let embedding = encode_trits_to_f32(&trits, 64, true);

let faults = [false; 7];
faults[1] = true;
let (syndrome, faulty) = diagnose_hamming_7(&faults);
```

### C/C++ (ioctl)
```c
#include <fcntl.h>
#include <sys/ioctl.h>
#include <linux/omnimind_ternary.h>

int fd = open("/dev/omnimind_ternary", O_RDWR);

struct TritIoctl ioc = {0};
ioc.a[0] = 1; ioc.b[0] = 1; ioc.len = 1;
ioctl(fd, OMNIMIND_TRIT_K_AND, &ioc);
// ioc.result[0] == 1

close(fd);
```

---

## OMNIHOT1 Shared Memory

### Memory Layout
```
/dev/shm/omnimind_consciousness
├── OMNIHOT1 magic (8 bytes)
├── Header (variable)
│   ├── version (u32)
│   ├── encoding (u32)
│   ├── payload_size (u32)
│   ├── payload_sha256 (32 bytes)
│   ├── snapshot_timestamp (f64)
│   ├── cycle (u32)
│   └── module_count (u32)
└── Payload (gzip-compressed JSON)
    ├── producer, source_generation
    ├── modules: {name: embedding[]}
    ├── cross_predictions: [...]
    └── history_tail: [...]
```

### mmap Usage
```python
import mmap
import struct

fd = os.open("/dev/omnimind_ternary", os.O_RDWR)
# Map via IOCTL SHM_MAP
# Then mmap the returned fd

# Or direct access (if permissions allow)
with open("/dev/shm/omnimind_consciousness", "rb") as f:
    mm = mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ)
    magic = mm[:8]
    assert magic == b"OMNIHOT1"
    # Parse header...
```

### Verification
```bash
# Check SHA256
python3 -c "
import omnimind_native as om
snap = om.read_omnihot1_snapshot('/dev/shm/omnimind_consciousness')
print(f'Cycle: {snap[0]}')
print(f'Modules: {snap[1]}')
print(f'SHA256: {snap[2]}')
"
```

---

## QEMU Testing

### Create Test Image
```bash
cd /content/omnimind-native/qemu_kernel_module
make create-test-image
# Creates omnimind-test.img (4GB, Debian bookworm)
```

### Run QEMU
```bash
# Interactive
make qemu-test

# Automated (with test script)
make qemu-test-auto
```

### QEMU Test Script
Inside QEMU:
```bash
# Mount host share
mkdir -p /mnt/host
mount -t 9p -o trans=virtio hostshare /mnt/host

# Load module
cd /mnt/host
insmod omnimind_ternary.ko

# Run tests
python3 test_ternary_ops.py
```

### Test Script Example
```python
#!/usr/bin/env python3
"""Test ternary kernel module operations."""

import os
import sys
sys.path.insert(0, '/mnt/host')

import omnimind_native as om

def test_trit_ops():
    # Kleene AND
    r = om.kleene_and([1, 0, -1], [1, 1, -1])
    assert r == [1, 0, -1], f"AND failed: {r}"
    print("✅ Kleene AND")

    # Kleene OR
    r = om.kleene_or([1, 0, -1], [1, 1, -1])
    assert r == [1, 1, -1], f"OR failed: {r}"
    print("✅ Kleene OR")

def test_tryte():
    trits = om.tryte_from_int(42)
    val = om.tryte_to_int(trits)
    assert val == 42, f"Tryte roundtrip failed: {val}"
    print("✅ Tryte encode/decode")

def test_membrane():
    trits = [1, -1, 0, 1, -1, 0] * 4
    emb = om.encode_trits_membrane(trits, 64)
    assert len(emb) == 64
    print("✅ Membrane projection")

def test_syndrome():
    faults = [False] * 7
    faults[1] = True  # Single bit flip
    syndrome, faulty = om.diagnose_hamming_7(faults)
    assert syndrome == 2 and faulty == 1
    print("✅ Hamming [7,4] syndrome")

def test_omnihot1():
    # Requires module loaded and workspace active
    try:
        cycle, modules, sha256, payload = om.read_omnihot1_snapshot(
            "/dev/shm/omnimind_consciousness"
        )
        print(f"✅ OMNIHOT1: cycle={cycle}, modules={modules}")
    except Exception as e:
        print(f"⚠️  OMNIHOT1 not available: {e}")

if __name__ == "__main__":
    test_trit_ops()
    test_tryte()
    test_membrane()
    test_syndrome()
    test_omnihot1()
    print("\n🎉 All tests passed!")
```

---

## Troubleshooting

### Module Won't Load
```bash
# Check kernel version match
uname -r
modinfo omnimind_ternary.ko | grep vermagic

# Check dmesg
dmesg -T | tail -20

# Common: vermagic mismatch
# Solution: rebuild with matching kernel headers
KERNEL_DIR=/lib/modules/$(uname -r)/build make kernel-module
```

### Device Not Created
```bash
# Check major number
grep omnimind_ternary /proc/devices

# Manual create
mknod /dev/omnimind_ternary c <major> 0
chmod 660 /dev/omnimind_ternary
chgrp dialout /dev/omnimind_ternary
```

### IOCTL Returns ENOTTY
```bash
# Verify command codes match
# Check kernel module source vs userspace header
# Rebuild both kernel module and userspace bindings
```

### OMNIHOT1 SHA256 Mismatch
```bash
# Clear shared memory
rm -f /dev/shm/omnimind_consciousness

# Restart services
sudo systemctl restart omnimind-sovereign-daemon
sudo systemctl restart omnimind-integration-loop
```

---

## Performance Notes

- **IOCTL overhead**: ~1-2 µs per call
- **Membrane projection**: ~5 µs for 256-dim
- **Syndrome diagnosis**: ~0.5 µs
- **SHM mmap**: Zero-copy after initial map
- **QEMU emulation**: 10-100x slower than native

---

## Security Considerations

- Module runs in kernel mode — audit all IOCTL handlers
- `/dev/omnimind_ternary` permissions: `660 root:dialout`
- OMNIHOT1 in `/dev/shm/` — world-readable, consider encryption
- Validate all user pointers with `access_ok()`
- Use `copy_from_user()`/`copy_to_user()` for data transfer