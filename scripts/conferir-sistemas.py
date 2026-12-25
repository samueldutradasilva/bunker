#!/usr/bin/env python3
"""Confere catalogo/sistemas.toml contra as listas assinadas das distribuições.

  sudo apt-get install -y gpgv debian-keyring ubuntu-keyring
  python3 scripts/conferir-sistemas.py

Falha se o SHA-256 ou o tamanho não bate, ou se nenhum endereço responde.
Avisa quando há versão mais nova.
"""

import re
import subprocess
import sys
import tempfile
import tomllib
import urllib.error
import urllib.request
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
CHAVES = "/usr/share/keyrings"
# id: (chaves da distribuição, fim do nome do arquivo de assinatura, onde ver a versão atual)
DISTRIBUICOES = {
    "ubuntu": (f"{CHAVES}/ubuntu-archive-keyring.gpg", ".gpg", "https://releases.ubuntu.com/26.04/"),
    "debian": (
        f"{CHAVES}/debian-role-keys.gpg",
        ".sign",
        "https://cdimage.debian.org/debian-cd/current/amd64/iso-cd/",
    ),
}


def buscar(url, metodo="GET"):
    return urllib.request.urlopen(urllib.request.Request(url, method=metodo), timeout=30)


def somas_assinadas(pasta, chaves, fim):
    with tempfile.TemporaryDirectory() as t:
        lista, assinatura = Path(t, "somas"), Path(t, "assinatura")
        lista.write_bytes(buscar(f"{pasta}SHA256SUMS").read())
        assinatura.write_bytes(buscar(f"{pasta}SHA256SUMS{fim}").read())
        r = subprocess.run(["gpgv", "--keyring", chaves, assinatura, lista], capture_output=True, text=True)
        if r.returncode:
            sys.exit(f"assinatura inválida em {pasta}\n{r.stderr}")
        linhas = (l.split(maxsplit=1) for l in lista.read_text().splitlines())
        return {nome.lstrip("*"): soma for soma, nome in linhas}


def conferir(s):
    chaves, fim, atual = DISTRIBUICOES[s["id"]]
    achou = False
    for endereco in s["enderecos"]:
        pasta, arquivo = endereco.rsplit("/", 1)
        try:
            somas = somas_assinadas(pasta + "/", chaves, fim)
            tamanho = int(buscar(endereco, "HEAD").headers["Content-Length"])
        except urllib.error.HTTPError as e:
            print(f"--  {endereco}: {e.code}")
            continue
        if somas.get(arquivo) != s["sha256"] or tamanho != s["tamanho"]:
            sys.exit(f"não bate: {endereco}\noficial: {somas.get(arquivo)}, {tamanho} bytes")
        print(f"ok  {endereco}")
        achou = True
    if not achou:
        sys.exit(f"nenhum endereço de {s['id']} responde")
    arquivo = s["enderecos"][0].rsplit("/", 1)[1]
    modelo = re.escape(arquivo).replace(re.escape(s["versao"]), r"[\d.]+")
    nomes = [n for n in somas_assinadas(atual, chaves, fim) if re.fullmatch(modelo, n)]
    numeros = lambda n: [int(p) for p in re.findall(r"\d+", n)]
    if nomes and numeros(max(nomes, key=numeros)) > numeros(arquivo):
        print(f"::warning::há versão nova de {s['id']}: {max(nomes, key=numeros)}")


for sistema in tomllib.loads((RAIZ / "catalogo/sistemas.toml").read_text())["sistema"]:
    conferir(sistema)
