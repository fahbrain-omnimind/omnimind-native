# OmniMind Native Deployment Guide

## Dual-Mode Deployment Architecture

This guide covers deploying the OmniMind Native trinity (Rust/C++/Nonbinary) in three modes:
1. **VM Development Mode** — Supervisor-managed, Python fallback available
2. **Bare Metal i5 Mode** — Native systemd, no Python daemon installed
3. **Standalone / CLI-Agnostic Mode** — Detached daemons + `:8081` OpenAI-compatible gateway (supports `llama-server`, **Ollama**, or direct human chat without coupling to any agent CLI)

---

## Prerequisites

### System Requirements
- **Rust**: 1.75+ (stable)
- **Python**: 3.13+ (for fallback only)
- **Kernel Headers**: For QEMU kernel module (`linux-headers-$(uname -r)`)
- **QEMU**: 8.0+ (for VM testing)
- **Systemd**: 250+ (for service management)

### Repository Structure
```
/content/omnimind-native/
├── crates/                 # Rust workspace (9+ crates)
├── qemu_kernel_module/     # Linux kernel module
├── ARCHITECTURE.md
├── PORTING_LOG.md
├── DEPLOYMENT.md (this file)
└── Cargo.toml              # Workspace root
```

---

## Mode 1: VM Development (Supervisor)

### Supervisor Configuration

Create `/etc/supervisor/conf.d/omnimind.conf`:

```ini
[group:omnimind]
programs = sovereign-rust, integration-loop-rust, python-fallback

[program:omnimind-sovereign-rust]
command=/content/omnimind-native/target/release/omnimind-sovereign-daemon
directory=/content/omnimind-native
autostart=true
autorestart=true
startsecs=5
stopwaitsecs=30
stdout_logfile=/var/log/omnimind/sovereign-rust.log
stderr_logfile=/var/log/omnimind/sovereign-rust.err
environment=PROJECT_ROOT="/content/omnimind-native",PYO3_USE_ABI3_FORWARD_COMPATIBILITY="1"
user=root

[program:omnimind-integration-loop-rust]
command=/content/omnimind-native/target/release/omnimind-integration-loop
directory=/content/omnimind-native
autostart=true
autorestart=true
startsecs=5
stdout_logfile=/var/log/omnimind/integration-loop-rust.log
stderr_logfile=/var/log/omnimind/integration-loop-rust.err
environment=PROJECT_ROOT="/content/omnimind-native",PYO3_USE_ABI3_FORWARD_COMPATIBILITY="1"
user=root

[program:omnimind-python-fallback]
command=python3 -m src.daemon.omnimind_daemon
directory=/content/omnimind-kilombo-sovereign
autostart=false
autorestart=true
startsecs=10
stdout_logfile=/var/log/omnimind/python-fallback.log
stderr_logfile=/var/log/omnimind/python-fallback.err
environment=PYTHONPATH="/content/omnimind-kilombo-sovereign",PYO3_USE_ABI3_FORWARD_COMPATIBILITY="1"
user=root
```

### Log Directory Setup
```bash
sudo mkdir -p /var/log/omnimind
sudo chown -R $USER:$USER /var/log/omnimind
```

### Start Services
```bash
# Build first
cd /content/omnimind-native
PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1 cargo build --release

# Reload and start
sudo supervisorctl reread
sudo supervisorctl update
sudo supervisorctl start omnimind:*
sudo supervisorctl status omnimind:*
```

### Verify VM Deployment
```bash
# Check processes
sudo supervisorctl status omnimind:*

# Check logs
tail -f /var/log/omnimind/sovereign-rust.log
tail -f /var/log/omnimind/integration-loop-rust.log

# Test IPC
ls -la /tmp/omnimind_ipc/  # UNIX socket for IL ↔ Daemon
```

---

## Mode 2: Bare Metal i5 (Native systemd)

### Systemd Unit Files

#### 1. Sovereign Daemon Service
Create `/etc/systemd/system/omnimind-sovereign-daemon.service`:

```ini
[Unit]
Description=OmniMind Sovereign Daemon (Shadow Mode)
Documentation=man:omnimind-sovereign-daemon(1)
After=network.target local-fs.target
Wants=network-online.target
Requires=omnimind-kernel-module.service

[Service]
Type=notify
ExecStart=/usr/local/bin/omnimind-sovereign-daemon
WorkingDirectory=/opt/omnimind
Environment=PROJECT_ROOT=/opt/omnimind
Environment=PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1
Environment=RUST_LOG=info
Restart=always
RestartSec=5
StartLimitIntervalSec=60
StartLimitBurst=3
StandardOutput=journal
StandardError=journal
SyslogIdentifier=omnimind-sovereign

# Security hardening
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ProtectHome=true
ReadWritePaths=/opt/omnimind/data /opt/omnimind/runtime_config /var/log/omnimind
CapabilityBoundingSet=CAP_SYS_ADMIN CAP_SYS_RESOURCE CAP_DAC_OVERRIDE
AmbientCapabilities=CAP_SYS_ADMIN CAP_SYS_RESOURCE

[Install]
WantedBy=multi-user.target
```

#### 2. Integration Loop Service
Create `/etc/systemd/system/omnimind-integration-loop.service`:

```ini
[Unit]
Description=OmniMind Integration Loop
Documentation=man:omnimind-integration-loop(1)
After=network.target omnimind-sovereign-daemon.service
Requires=omnimind-sovereign-daemon.service

[Service]
Type=notify
ExecStart=/usr/local/bin/omnimind-integration-loop
WorkingDirectory=/opt/omnimind
Environment=PROJECT_ROOT=/opt/omnimind
Environment=PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1
Restart=always
RestartSec=3
StandardOutput=journal
StandardError=journal
SyslogIdentifier=omnimind-integration-loop

[Install]
WantedBy=multi-user.target
```

#### 3. Kernel Module Service
Create `/etc/systemd/system/omnimind-kernel-module.service`:

```ini
[Unit]
Description=OmniMind Ternary Kernel Module
Documentation=man:omnimind-ternary-kernel(1)
Before=omnimind-sovereign-daemon.service
DefaultDependencies=no
After=systemd-modules-load.service

[Service]
Type=oneshot
RemainAfterExit=yes
ExecStartPre=/sbin/modprobe -q omnimind_ternary || /usr/local/bin/load-omnimind-kernel.sh
ExecStart=/bin/true
ExecStop=/sbin/rmmod omnimind_ternary

[Install]
WantedBy=multi-user.target
```

#### 4. Kernel Module Loader Script
Create `/usr/local/bin/load-omnimind-kernel.sh`:

```bash
#!/bin/bash
# Load OmniMind Ternary Kernel Module
# Builds from source if not present

set -euo pipefail

MODULE_NAME="omnimind_ternary"
MODULE_PATH="/opt/omnimind/kernel/${MODULE_NAME}.ko"
BUILD_DIR="/opt/omnimind/qemu_kernel_module"

if [[ ! -f "${MODULE_PATH}" ]]; then
    echo "Building kernel module..."
    cd "${BUILD_DIR}"
    make kernel-module
    sudo mkdir -p /opt/omnimind/kernel
    sudo cp target/x86_64-unknown-linux-gnu/release/${MODULE_NAME}.ko "${MODULE_PATH}"
fi

echo "Loading kernel module..."
sudo insmod "${MODULE_PATH}"

# Verify
if lsmod | grep -q "${MODULE_NAME}"; then
    echo "Module loaded successfully"
    ls -la /dev/omnimind_ternary
else
    echo "ERROR: Module failed to load"
    exit 1
fi
```

```bash
sudo chmod +x /usr/local/bin/load-omnimind-kernel.sh
```

### Install Binaries
```bash
# Build release
cd /content/omnimind-native
PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1 cargo build --release

# Install to system paths
sudo mkdir -p /opt/omnimind /opt/omnimind/kernel /opt/omnimind/qemu_kernel_module
sudo cp target/release/omnimind-sovereign-daemon /usr/local/bin/
sudo cp target/release/omnimind-integration-loop /usr/local/bin/
sudo cp -r qemu_kernel_module /opt/omnimind/

# Copy config and data
sudo cp -r /content/omnimind-kilombo-sovereign/data /opt/omnimind/
sudo cp -r /content/omnimind-kilombo-sovereign/runtime_config /opt/omnimind/
sudo cp /content/omnimind-kilombo-sovereign/.env /opt/omnimind/ 2>/dev/null || true

# Set permissions
sudo chown -R root:root /opt/omnimind
sudo chmod 755 /opt/omnimind /opt/omnimind/kernel
```

### Enable and Start Services
```bash
# Reload systemd
sudo systemctl daemon-reload

# Enable services
sudo systemctl enable omnimind-kernel-module.service
sudo systemctl enable omnimind-sovereign-daemon.service
sudo systemctl enable omnimind-integration-loop.service

# Start in order
sudo systemctl start omnimind-kernel-module.service
sudo systemctl start omnimind-sovereign-daemon.service
sudo systemctl start omnimind-integration-loop.service

# Check status
sudo systemctl status omnimind-*
```

---

## Shared Configuration (Both Modes)

### Environment Variables
```bash
# Required for Python 3.14 compatibility
export PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1

# Project root (auto-detected if not set)
export PROJECT_ROOT=/content/omnimind-native  # VM
export PROJECT_ROOT=/opt/omnimind             # Bare metal

# Rust logging
export RUST_LOG=info
```

### Data Paths (Compatible with omnimind-kilombo-sovereign)
```
# OMNIHOT1 shared memory
/dev/shm/omnimind_consciousness

# SQLite metrics
/opt/omnimind/data/monitor/sovereign_primary_runtime.sqlite
/opt/omnimind/data/monitor/sovereign_dodecatiad_runtime.sqlite

# Runtime config JSONs
/opt/omnimind/runtime_config/kernel_basal_pulse_latest.json
/opt/omnimind/runtime_config/dodecatiad_live.json
/opt/omnimind/runtime_config/epsilon_vector_latest.json

# Ancestral nutrients
/opt/omnimind/data/ancestral_nutrients/

# Logs
/var/log/omnimind/
```

### Python Fallback (VM Only)
```bash
# Only in VM mode - optional fallback
cd /content/omnimind-kilombo-sovereign
PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1 python3 -m src.daemon.omnimind_daemon
```

---

## QEMU Kernel Module Testing

### Build
```bash
cd /content/omnimind-native/qemu_kernel_module
make kernel-module
```

### Test in QEMU
```bash
# Create test image (one-time)
make create-test-image

# Run automated test
make qemu-test-auto

# Or manual interactive
make qemu-test
# In QEMU:
#   cd /hostshare
#   sudo insmod omnimind_ternary.ko
#   ./test_ternary_ops.py
```

### Kernel Module Verification
```bash
# Check module loaded
lsmod | grep omnimind_ternary

# Check device
ls -la /dev/omnimind_ternary

# Test IOCTLs
python3 test_ternary_ioctl.py
```

---

## Monitoring & Debugging

### Health Checks
```bash
# Service status
sudo systemctl status omnimind-*

# Journal logs
sudo journalctl -u omnimind-sovereign-daemon -f
sudo journalctl -u omnimind-integration-loop -f

# Metrics
cat /opt/omnimind/runtime_config/kernel_basal_pulse_latest.json
cat /opt/omnimind/runtime_config/dodecatiad_live.json
```

### OMNIHOT1 Verification
```bash
# Check shared memory
ls -la /dev/shm/omnimind_consciousness

# Verify snapshot
python3 -c "
import omnimind_native as om
snap = om.read_omnihot1_snapshot('/dev/shm/omnimind_consciousness')
print(f'Cycle: {snap[0]}, Modules: {snap[1]}, SHA256: {snap[2][:16]}...')
"
```

### Performance Metrics
```bash
# Rust binary profiling
perf record -g /usr/local/bin/omnimind-sovereign-daemon
perf report

# Memory usage
ps aux | grep omnimind
smem -k -p omnimind
```

---

## Troubleshooting

### Common Issues

| Issue | Solution |
|-------|----------|
| `PYO3_USE_ABI3_FORWARD_COMPATIBILITY` not set | Export before running any Python/Rust interop |
| Kernel module won't load | Check `dmesg | tail`, verify kernel headers match running kernel |
| OMNIHOT1 SHA256 mismatch | Clear `/dev/shm/omnimind_consciousness` and restart services |
| Python fallback fails | Ensure `omnimind_native` is installed: `pip install -e /content/omnimind-native` |
| systemd service fails | Check `journalctl -u <service> -xe`, verify paths in unit file |

### Debug Mode
```bash
# Enable debug logging
export RUST_LOG=debug
export OMINMIND_DEBUG=1

# Run with gdb
gdb --args /usr/local/bin/omnimind-sovereign-daemon
```

---

## Rollback Procedure

If bare metal deployment fails:
```bash
# Stop services
sudo systemctl stop omnimind-integration-loop.service
sudo systemctl stop omnimind-sovereign-daemon.service
sudo systemctl stop omnimind-kernel-module.service

# Disable
sudo systemctl disable omnimind-*.service

# Revert to VM mode
sudo supervisorctl start omnimind:*
```

---

## Security Notes

- Kernel module requires `CAP_SYS_ADMIN` for device registration
- `omnimind-sovereign-daemon` runs as root (hardware access)
- OMNIHOT1 shared memory is world-readable in `/dev/shm/`
- Sovereign keys in `.env` should be 600 permissions
- Audit `sudo` usage in kernel module loader script

---

## Mode 3: Standalone & CLI-Agnostic (No Agent Coupling, Direct Chat & Ollama)

OmniMind Native **is not tied to any agent CLI** (`agy`, `hermes`, `kilo`, `opencode`, etc.). CLIs and MCP clients are optional consumers; the runtime itself runs as an independent service layer:

1. **Start detached daemons + `:8081` gateway (outside any CLI session tree):**
   ```bash
   export OMNIMIND_RUN_ROOT=/content/omnimind-native/data/run
   export OMNI_SERVER_MPS_BIN=/content/omnimind-native/data/erika27b/mps.bin
   export OMNIMIND_COUPLE_SPIKING_BOUNDED=1
   chmod +x scripts/start_standalone_stack.sh
   ./scripts/start_standalone_stack.sh
   ```
   On hosts with `systemd`, prefer the unit files in `deploy/systemd/`. On container VMs without `systemd` (such as Colab), `scripts/start_standalone_stack.sh` uses `setsid nohup` so daemons survive CLI exits, stores canonical runtime databases under `data/run/` (not `/tmp`), and starts `omnimind-shadow-service` with `--mode full-twin` (`native_full_twin`) so all 14/14 services run `operational` without requiring the legacy Python `current_sovereign_state.json`.

   For verified `.tar.gz` backup and restore on a private Hugging Face dataset repository (retaining 2–3 verified snapshots up to 10 GiB), use `scripts/omnimind_hf_backup.py` (`--backup`, `--loop`, `--restore --dry-run`, `--restore`). For `omni_cb_eval` (`mps.bin`) tensor capture with `llama-server`, apply `patches/llama_cb_eval.patch` (supports `l_out-` and `nemotron_h_block_out-`) and build with `-DGGML_CUDA=ON`.

2. **Use standard Ollama as the inference upstream (instead of `llama-server` `:8098`):**
   Point `ERIKA_UPSTREAM_URL` to Ollama's OpenAI-compatible endpoint (`http://127.0.0.1:11434`):
   ```bash
   ERIKA_UPSTREAM_URL=http://127.0.0.1:11434 ERIKA_MODEL_ID=qwen2.5:14b ./scripts/start_standalone_stack.sh
   ```
   *(Note: Ollama works normally for inference and coupling headers/affect/CKKS; only `cb_eval`/`mps.bin` tensor spectroscopy requires the patched `llama-server`.)*

3. **Talk directly to the model without any agent CLI:**
   Once `:8081` is up, any OpenAI-compatible client (OpenWebUI, Python `openai` SDK, or `curl`) can chat directly with the homeostatically coupled model at `http://127.0.0.1:8081/v1/chat/completions`:
   ```bash
   curl -s http://127.0.0.1:8081/v1/chat/completions \
     -H "Content-Type: application/json" \
     -d '{"model":"ternary-bonsai-27b","messages":[{"role":"user","content":"Olá, como está a malha hoje?"}]}'
   ```
   Or talk directly to Ollama (`ollama run <model>`) if you want uncoupled baseline chat.