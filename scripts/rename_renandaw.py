#!/usr/bin/env python3
# Copyright (C) 2026 The Suhina contributors
# SPDX-License-Identifier: GPL-3.0-or-later

"""Renomeia a Suhina para renanDAW na árvore de trabalho: texto, base64 e caminhos.

    python scripts/rename_renandaw.py <pasta>

Serve para trazer melhorias da Suhina: rode numa cópia limpa dela e mescle o resultado.
Ficam como estão, por exigência da licença e por serem verdade: os avisos de autoria
("The Suhina contributors") e os links para issues e pull requests do projeto original.
"""

import base64
import re
import subprocess
import sys
from pathlib import Path

REPO = "renanrmsantos14/renanDAW"
SKIP = {"LICENSE", "scripts/rename_renandaw.py"}
KEEP = re.compile(
    r"(?i:the suhina contributors)"
    r"|github\.com/suhina-daw/suhina-daw/(?:issues|pull)/\d+"
)
RULES = [
    (re.compile(r"suhina-daw/suhina-daw"), REPO),
    (re.compile(r"https://suhina\.org[^\s\"')>\]]*"), f"https://github.com/{REPO}"),
    (re.compile(r"io\.github\.suhina_daw\.Suhina"), "io.github.renanrmsantos14.renanDAW"),
    (re.compile(r"SUHINA"), "RENANDAW"),
    # Dentro de um identificador, a forma CamelCase que o Rust pede.
    (re.compile(r"Suhina(?=[A-Z][a-z])|(?<=[A-Za-z])Suhina"), "RenanDaw"),
    (re.compile(r"Suhina"), "renanDAW"),
    (re.compile(r"suhina-daw"), "renandaw"),
    (re.compile(r"suhina"), "renandaw"),
]
B64 = re.compile(r'(?<=")[A-Za-z0-9+/]{16,}={0,2}(?=")')


def plain(text):
    for pattern, new in RULES:
        text = pattern.sub(new, text)
    return text


def rename(text):
    out, last = [], 0
    for m in KEEP.finditer(text):
        out += [plain(text[last:m.start()]), m[0]]
        last = m.end()
    return "".join(out) + plain(text[last:])


def rename_base64(match):
    try:
        raw = base64.b64decode(match[0], validate=True)
    except ValueError:
        return match[0]
    if b"suhina" not in raw.lower():
        return match[0]
    return base64.b64encode(rename(raw.decode("latin-1")).encode("latin-1")).decode()


def main():
    root = Path(sys.argv[1]).resolve()
    names = subprocess.run(
        ["git", "ls-files", "-z", "-co", "--exclude-standard"], cwd=root, check=True, capture_output=True, text=True
    ).stdout
    for name in filter(None, names.split("\0")):
        path = root / name
        if name in SKIP or path.is_symlink() or not path.is_file():
            continue
        try:
            text = path.read_bytes().decode("utf-8")
        except UnicodeDecodeError:
            text = None
        if text is not None:
            new = rename(B64.sub(rename_base64, text))
            if new != text:
                path.write_bytes(new.encode("utf-8"))
        moved = root / plain(name)
        if moved != path:
            moved.parent.mkdir(parents=True, exist_ok=True)
            path.rename(moved)
    for folder in sorted((p for p in root.rglob("*suhina*") if p.is_dir() and ".git" not in p.parts), reverse=True):
        if not any(folder.iterdir()):
            folder.rmdir()


if __name__ == "__main__":
    main()
