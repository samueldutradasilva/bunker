#!/usr/bin/env python3
"""Confere catalogo/sistemas.toml contra as listas assinadas das distribuições.

  sudo apt-get install -y gpgv debian-keyring ubuntu-keyring
  python3 scripts/conferir-sistemas.py

Falha se o SHA-256 ou o tamanho não bate, ou se nenhum endereço responde.
Avisa quando há versão mais nova. O Debian não assina a lista das imagens
prontas: ali vale a lista do site oficial, e a imagem é baixada e somada aqui.
"""

import hashlib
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


def datas(pagina, padrao):
    return sorted(set(re.findall(padrao, buscar(pagina).read().decode())))


def conferir_pronto(s):
    pasta, arquivo = s["enderecos"][0].rsplit("/", 1)
    raiz = pasta.rsplit("/", 1)[0] + "/"
    if s["id"] == "ubuntu-pronto":
        soma = somas_assinadas(pasta + "/", f"{CHAVES}/ubuntu-cloudimage-keyring.gpg", ".gpg").get(arquivo)
        tamanho = int(buscar(s["enderecos"][0], "HEAD").headers["Content-Length"])
        novas = datas(raiz, r'href="release-(\d{8})/')
    else:
        oficiais = dict(reversed(l.split()) for l in buscar(f"{pasta}/SHA512SUMS").read().decode().splitlines())
        somas, tamanho = (hashlib.sha256(), hashlib.sha512()), 0
        with buscar(s["enderecos"][0]) as r:
            while pedaco := r.read(1 << 20):
                tamanho += len(pedaco)
                for soma in somas:
                    soma.update(pedaco)
        if oficiais.get(arquivo) != somas[1].hexdigest():
            sys.exit(f"não bate com a lista do Debian: {arquivo}")
        soma = somas[0].hexdigest()
        novas = [d.replace("-", ".") for d in datas(raiz, r'href="(\d{8}-\d+)/')]
    if soma != s["sha256"] or tamanho != s["tamanho"]:
        sys.exit(f"não bate: {s['enderecos'][0]}\noficial: {soma}, {tamanho} bytes")
    print(f"ok  {s['enderecos'][0]}")
    print(f"    no site: {novas[0]} a {novas[-1]}")
    if novas[-1] > s["versao"]:
        print(f"::warning::há imagem nova de {s['id']}: {novas[-1]}")


def conferir(s):
    if s.get("pronto"):
        return conferir_pronto(s)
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
    antes, depois = (re.escape(p) for p in arquivo.split(s["versao"]))
    achados = (re.fullmatch(rf"{antes}([\d.]+){depois}", n) for n in somas_assinadas(atual, chaves, fim))
    numeros = lambda versao: [int(p) for p in versao.split(".")]
    nova = max((m[1] for m in achados if m), key=numeros, default=s["versao"])
    if numeros(nova) > numeros(s["versao"]):
        print(f"::warning::há versão nova de {s['id']}: {nova}")


for sistema in tomllib.loads((RAIZ / "catalogo/sistemas.toml").read_text())["sistema"]:
    conferir(sistema)
