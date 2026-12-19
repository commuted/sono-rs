"""Run the Python code in GUIDE.md, in order.

    python -m pytest tests/python          # with sonor installed

The Rust code in GUIDE.md is run by `cargo test --doc`.
"""

import re
from pathlib import Path


def test_guide(tmp_path, monkeypatch, capsys):
    monkeypatch.chdir(tmp_path)
    text = (Path(__file__).parents[2] / "GUIDE.md").read_text(encoding="utf-8")
    blocks = list(re.finditer(r"```python\n(.*?)```", text, re.S))
    assert len(blocks) >= 8
    namespace = {}
    for block in blocks:
        # Line numbers as in the document
        line = text[: block.start()].count("\n") + 1
        exec(compile("\n" * line + block.group(1), "GUIDE.md", "exec"), namespace)
    assert "0.5 s: twinkle\n1.0 s: little" in capsys.readouterr().out
