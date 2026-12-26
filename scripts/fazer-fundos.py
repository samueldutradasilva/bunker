"""Faz as duas versões de cada fundo: a do dia só muda de formato; a da noite
escurece, puxa para o azul e deixa o sol virar uma lua clara.

  python3 scripts/fazer-fundos.py PASTA-COM-OS-PNG interface/estaticos
"""
import sys
from pathlib import Path
import numpy as np
from PIL import Image
origem, destino = map(Path, sys.argv[1:])
# Centro e raio do sol de cada foto, em pixels.
SOL = {"morros": (1462, 363, 21), "mar": (1272, 476, 21), "montanhas": (1388, 388, 24), "dunas": (1351, 337, 33)}
for nome, (cx, cy, raio) in SOL.items():
    img = Image.open(origem / f"{nome}.png").convert("RGB")
    img.save(destino / f"fundo-{nome}.webp", quality=90, method=6)
    a = np.asarray(img, np.float32) / 255
    luz = (a @ np.float32([.2126, .7152, .0722]))[..., None]
    frio = luz * np.float32([.62, .80, 1.08])
    n = (0.72 * frio + 0.28 * a) ** 1.4 * 0.52
    ys, xs = np.mgrid[:a.shape[0], :a.shape[1]]
    d = np.hypot(xs - cx, ys - cy)
    lua = np.clip(raio + 1 - d, 0, 1)[..., None]
    halo = np.exp(-np.maximum(d - raio, 0) / 70)[..., None] * .22
    n = n + halo * np.float32([.55, .68, .85])
    n = n * (1 - lua) + lua * np.float32([.90, .93, .94])
    n += np.random.default_rng(1).normal(0, .004, a.shape[:2])[..., None]  # sem faixas no céu
    Image.fromarray((np.clip(n, 0, 1) * 255).round().astype("uint8")).save(destino / f"fundo-{nome}-noite.webp", quality=90, method=6)
