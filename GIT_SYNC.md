# OmniMind Native Git & HuggingFace Sync Guide

## Repository Structure

```
omnimind-native/
├── .github/
│   └── workflows/
│       ├── ci.yml              # Cargo test + clippy
│       ├── kernel-module.yml   # Kernel module build test
│       └── release.yml         # Release automation
├── crates/                     # Rust workspace
├── qemu_kernel_module/         # Kernel module
├── ARCHITECTURE.md
├── PORTING_LOG.md
├── DEPLOYMENT.md
├── GIT_SYNC.md (this file)
├── Cargo.toml
├── .gitignore
├── .cargo/
│   └── config.toml
└── rust-toolchain.toml
```

---

## Git Configuration

### Initial Setup
```bash
cd /content/omnimind-native

# Initialize git (if not already)
git init
git config user.name "OmniMind Sovereign Federation"
git config user.email "omnimind@kernel.local"

# Add remote
git remote add origin https://github.com/omnimind/omnimind-native.git
# OR for SSH
git remote add origin git@github.com:omnimind/omnimind-native.git
```

### .gitignore
```gitignore
# Rust
/target/
**/*.rs.bk
Cargo.lock

# Python
__pycache__/
*.pyc
*.pyo
.pytest_cache/
.coverage/
htmlcov/

# IDE
.vscode/
.idea/
*.swp
*.swo

# OS
.DS_Store
Thumbs.db

# Build artifacts
*.ko
*.so
*.dylib
*.dll

# QEMU
omnimind-test.img
/mnt/omnimind-test/

# Logs
*.log
/var/log/omnimind/

# Secrets
.env
*.key
*.pem
secrets/

# Runtime data (large)
data/monitor/*.sqlite
data/consciousness/workspace/*.json
runtime_config/*_latest.json

# HuggingFace cache
~/.cache/huggingface/
.hf_data/
```

### .cargo/config.toml
```toml
[build]
rustflags = [
  "-C", "link-arg=-fuse-ld=lld",
  "-C", "target-cpu=native"
]

[target.x86_64-unknown-linux-gnu]
linker = "clang"
rustflags = ["-C", "link-arg=-fuse-ld=lld"]

[profile.release]
lto = "fat"
codegen-units = 1
panic = "abort"
strip = true
```

### rust-toolchain.toml
```toml
[toolchain]
channel = "stable"
components = ["rustfmt", "clippy"]
targets = ["x86_64-unknown-linux-gnu"]
profile = "minimal"
```

---

## Branching Strategy

### Main Branches
- `main` — Stable releases only (protected)
- `sovereign` — Development branch (default)
- `sync/YYYY-MM-DD` — Periodic sync branches for PRs

### Feature Branches
```
feature/kernel-core-port
feature/workspace-core-port
feature/integration-loop-port
feature/qemu-kernel-module
feature/nonbinary-trinity
```

### Release Tags
```
v0.1.0-alpha.1   # First alpha
v0.1.0-beta.1    # First beta
v0.1.0           # First stable
```

---

## Git Workflow

### Daily Development
```bash
# Start from sovereign
git checkout sovereign
git pull origin sovereign

# Create feature branch
git checkout -b feature/my-feature

# Work, commit frequently
git add -A
git commit -m "feat: add xyz component

- Implements ABC
- Fixes issue #123
- Tested with cargo test

Signed-off-by: Agent <agent@omnimind.software>"

# Push and create PR
git push origin feature/my-feature
# Create PR via GitHub UI or gh CLI
```

### Periodic Sync (Weekly)
```bash
# Create sync branch
git checkout sovereign
git pull origin sovereign
git checkout -b sync/2026-11-19

# Push for review
git push origin sync/2026-11-19
# Create PR: "sync: 2026-11-19 weekly consolidation"
```

### Release Process
```bash
# From sovereign, ensure all tests pass
git checkout sovereign
cargo test --workspace

# Tag release
git tag -s v0.1.0 -m "Release v0.1.0

- TranscendentKernel port complete
- SharedWorkspace core metrics ported
- QEMU kernel module functional
- All 9 crates passing tests

Signed-off-by: Artificer <fahbrain@omnimind.software>"

git push origin v0.1.0

# Create GitHub Release with notes
gh release create v0.1.0 --notes-file RELEASE_NOTES.md
```

---

## GitHub Actions CI/CD

### ci.yml (Main CI)
```yaml
name: CI

on:
  push:
    branches: [sovereign, main]
    tags: ['v*']
  pull_request:
    branches: [sovereign, main]

env:
  CARGO_TERM_COLOR: always
  PYO3_USE_ABI3_FORWARD_COMPATIBILITY: 1

jobs:
  test:
    name: Test (Rust ${{ matrix.rust }})
    runs-on: ubuntu-latest
    strategy:
      matrix:
        rust: [stable, beta, nightly]
    steps:
      - uses: actions/checkout@v4
      
      - name: Install Rust
        uses: dtolnay/rust-toolchain@stable
        with:
          toolchain: ${{ matrix.rust }}
          components: rustfmt, clippy
      
      - name: Cache cargo
        uses: Swatinem/rust-cache@v2
      
      - name: Check formatting
        run: cargo fmt --all -- --check
      
      - name: Run clippy
        run: cargo clippy --workspace --all-targets -- -D warnings
      
      - name: Run tests
        run: cargo test --workspace --all-targets
      
      - name: Build release
        run: cargo build --release --workspace

  kernel-module:
    name: Kernel Module Build
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      
      - name: Install kernel headers
        run: sudo apt-get update && sudo apt-get install -y linux-headers-$(uname -r)
      
      - name: Install Rust
        uses: dtolnay/rust-toolchain@stable
      
      - name: Build kernel module
        working-directory: ./qemu_kernel_module
        run: make kernel-module
      
      - name: Verify module
        working-directory: ./qemu_kernel_module
        run: file target/x86_64-unknown-linux-gnu/release/omnimind_ternary.ko

  python-bindings:
    name: PyO3 Bindings Test
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      
      - name: Set up Python
        uses: actions/setup-python@v5
        with:
          python-version: '3.13'
      
      - name: Install Rust
        uses: dtolnay/rust-toolchain@stable
      
      - name: Build PyO3 module
        run: |
          cd crates/omnimind-py
          cargo build --release
      
      - name: Test Python import
        run: |
          export PYTHONPATH=target/release
          python3 -c "import omnimind_native; print(omnimind_native.__version__)"
```

### kernel-module.yml (Kernel-specific)
```yaml
name: Kernel Module Test

on:
  push:
    paths:
      - 'qemu_kernel_module/**'
  pull_request:
    paths:
      - 'qemu_kernel_module/**'

jobs:
  build-and-test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      
      - name: Setup QEMU
        run: |
          sudo apt-get update
          sudo apt-get install -y qemu-system-x86_64 debootstrap
      
      - name: Build kernel module
        working-directory: ./qemu_kernel_module
        run: make kernel-module
      
      - name: Create test image
        working-directory: ./qemu_kernel_module
        run: make create-test-image
      
      - name: Run QEMU test
        working-directory: ./qemu_kernel_module
        run: timeout 180 make qemu-test-auto
        continue-on-error: true
```

---

## HuggingFace Synchronization

### Datasets to Sync

| Dataset | Local Path | HF Repo | Purpose |
|---------|------------|---------|---------|
| neuro-system-engineering-mathematics | `/content/hf_data/neuro-system-engineering-mathematics/` | `omnimind/neuro-system-engineering-mathematics` | Phi validation, topological kernels |
| omnimind-acervo-livros | `/content/hf_data/omnimind-acervo-livros/` | `omnimind/omnimind-acervo-livros` | Knowledge base |
| omnimind-acervo-vetorizado | `/content/hf_data/omnimind-acervo-vetorizado/` | `omnimind/omnimind-acervo-vetorizado` | Vector embeddings |
| omnimind-barseq-enucleation | `/content/hf_data/omnimind-barseq-enucleation-5xfzcb4kn8/` | `omnimind/omnimind-barseq-enucleation` | Neural data |

### HF Sync Script
Create `/content/omnimind-native/scripts/hf_sync.py`:

```python
#!/usr/bin/env python3
"""Sync local hf_data to HuggingFace Hub."""

import os
import subprocess
from pathlib import Path
from huggingface_hub import HfApi, upload_folder

HF_ORG = "omnimind"
LOCAL_HF_DATA = Path("/content/hf_data")

DATASETS = {
    "neuro-system-engineering-mathematics": "neuro-system-engineering-mathematics",
    "omnimind-acervo-livros": "omnimind-acervo-livros",
    "omnimind-acervo-vetorizado": "omnimind-acervo-vetorizado",
    "omnimind-barseq-enucleation-5xfzcb4kn8": "omnimind-barseq-enucleation",
}

def sync_dataset(local_name: str, hf_name: str):
    local_path = LOCAL_HF_DATA / local_name
    if not local_path.exists():
        print(f"⚠️  {local_path} not found, skipping")
        return
    
    repo_id = f"{HF_ORG}/{hf_name}"
    print(f"📤 Syncing {local_name} → {repo_id}")
    
    try:
        upload_folder(
            repo_id=repo_id,
            folder_path=str(local_path),
            repo_type="dataset",
            commit_message=f"Sync {local_name} from omnimind-native",
        )
        print(f"✅ {hf_name} synced")
    except Exception as e:
        print(f"❌ Failed to sync {hf_name}: {e}")

def main():
    # Check token
    if not os.environ.get("HF_TOKEN"):
        print("❌ HF_TOKEN not set")
        return
    
    for local, hf in DATASETS.items():
        sync_dataset(local, hf)

if __name__ == "__main__":
    main()
```

### Sync Workflow
```bash
# Set token
export HF_TOKEN="hf_..."

# Run sync
cd /content/omnimind-native
python3 scripts/hf_sync.py

# Or via GitHub Action (on tag push)
# Add to release.yml:
# - name: Sync to HuggingFace
#   if: startsWith(github.ref, 'refs/tags/v')
#   run: python3 scripts/hf_sync.py
#   env:
#     HF_TOKEN: ${{ secrets.HF_TOKEN }}
```

---

## Credential Management

### Git Credentials
```bash
# Use gh CLI for authenticated operations
gh auth login

# Or SSH key
ssh-keygen -t ed25519 -C "omnimind@kernel.local"
cat ~/.ssh/id_ed25519.pub  # Add to GitHub
```

### Secrets (Never Commit)
```bash
# .env template (copy to .env.local)
SOVEREIGN_SUDO_KEY=***
HF_TOKEN=***
GITHUB_TOKEN=***
```

### Pre-commit Hook
Create `.git/hooks/pre-commit`:
```bash
#!/bin/bash
# Prevent committing secrets

SECRETS_PATTERN='(SOVEREIGN_SUDO_KEY|HF_TOKEN|GITHUB_TOKEN|API_KEY|SECRET|PASSWORD)\s*=\s*[^ ]+'

if git diff --cached --name-only | xargs grep -l "$SECRETS_PATTERN" 2>/dev/null; then
    echo "❌ Potential secret detected in staged files!"
    echo "Please use environment variables or .env.local instead."
    exit 1
fi

# Run cargo fmt check
cargo fmt --all -- --check || exit 1
```

```bash
chmod +x .git/hooks/pre-commit
```

---

## Verification Checklist

Before any push:
- [ ] `cargo fmt --all -- --check` passes
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passes
- [ ] `cargo test --workspace` passes (all 30+ tests)
- [ ] No secrets in staged files
- [ ] Commit message follows convention
- [ ] Signed-off-by present for sovereign branch

Before any release:
- [ ] All CI checks green
- [ ] Version bumped in Cargo.toml
- [ ] CHANGELOG.md updated
- [ ] Tag signed (`git tag -s`)
- [ ] HF sync completed for datasets

---

## Emergency Procedures

### Revert Bad Commit
```bash
# On sovereign branch
git revert <bad-commit-hash>
git push origin sovereign
```

### Force Push (NEVER on main/sovereign)
```bash
# ONLY on feature branches, with explicit approval
git push --force-with-lease origin feature/my-branch
```

### Credential Leak Response
```bash
# 1. Rotate leaked credential immediately
# 2. Remove from history (if committed)
git filter-branch --force --index-filter \
  "git rm --cached --ignore-unmatch path/to/secret" \
  --prune-empty --tag-name-filter cat -- --all
# 3. Force push cleaned history (coordinate with team)
# 4. Audit access logs
```