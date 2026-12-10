"""Knowledge search/cross for Erika: public HuggingFace parquet + local archives.

Read-only. HF queries use DuckDB httpfs over https://huggingface.co/datasets/...
(range requests, no local dataset download). Local queries walk text/archived
files under configurable roots and return path/line/snippet citations.
"""

from . import hf, local, cross

__all__ = ["hf", "local", "cross"]