"""O ciclo de vida das máquinas, pela porta da interface, com libvirt e KVM de
verdade e o bunkerd rodando como serviço.

Precisa de root, KVM e do que o job "maquinas" do CI prepara. No lugar do ISO
do Debian vai o do iPXE: ele pede um endereço à rede, e isso prova que a
máquina leu o ISO e ligou. Rode só num computador de teste.
"""

import base64
import http.client
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import time
import tomllib
from pathlib import Path

DADOS = Path("/var/lib/bunker")
SENHA = "senha sintética de teste"
RAIZ = Path(__file__).resolve().parent.parent


def rodar(*comando, **k):
    r = subprocess.run(comando, capture_output=True, text=True, **k)
    if r.returncode:
        sys.exit(f"{' '.join(comando)}\n{r.stdout}{r.stderr}")
    return r.stdout


def virsh(*args):
    return rodar("virsh", "-q", "-c", "qemu:///system", *args)


class Interface:
    cookie = ""

    def pedir(self, metodo, caminho, corpo=None, espera=(200, 204)):
        c = http.client.HTTPConnection("127.0.0.1", 7172, timeout=90)
        cabecalhos = {"Origin": "http://127.0.0.1:7172", "Cookie": self.cookie, "Content-Type": "application/json"}
        c.request(metodo, "/api" + caminho, json.dumps(corpo) if corpo is not None else None, cabecalhos)
        r = c.getresponse()
        texto = r.read().decode()
        if r.status not in espera:
            sys.exit(f"{metodo} {caminho}: {r.status} {texto}")
        if caminho == "/entrar":
            self.cookie = r.getheader("Set-Cookie").split(";")[0]
        return json.loads(texto) if texto else None

    def maquina(self, nome):
        return next(m for m in self.pedir("GET", "/virtuais")["maquinas"] if m["nome"] == nome)

    def agir(self, nome, acao):
        self.pedir("POST", f"/virtuais/{nome}/{acao}")


    def tela(self, nome, origem="http://127.0.0.1:7172", cookie=None, canal="tela"):
        """Abre o WebSocket à mão. Devolve o status e a conexão."""
        s = socket.create_connection(("127.0.0.1", 7172), timeout=20)
        chave = base64.b64encode(os.urandom(16)).decode()
        s.sendall(
            f"GET /api/virtuais/{nome}/{canal} HTTP/1.1\r\nHost: 127.0.0.1:7172\r\nOrigin: {origem}\r\n"
            f"Cookie: {self.cookie if cookie is None else cookie}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n"
            f"Sec-WebSocket-Version: 13\r\nSec-WebSocket-Key: {chave}\r\n\r\n".encode()
        )
        # O terminal lê direto do socket: nada pode ficar guardado em `f`.
        self.soquete = s
        f = s.makefile("rb", buffering=0 if canal == "terminal" else -1)
        status = int(f.readline().split()[1])
        while f.readline().strip():
            pass
        return status, f


def quadro(f):
    """Um quadro curto do WebSocket, ou vazio se a conexão acabou."""
    cabeca = f.read(2)
    return f.read(cabeca[1]) if len(cabeca) == 2 and cabeca[0] == 0x82 else b""


def conferir(o_que, viu, esperado):
    print(f"{'ok ' if viu == esperado else 'ERRO'} {o_que}: {viu}", flush=True)
    if viu != esperado:
        sys.exit(f"esperado: {esperado}")


def pegou_endereco(nome):
    mac = re.search(r"([0-9a-f]{2}:){5}[0-9a-f]{2}", virsh("domiflist", f"bunker-{nome}"))[0]
    for _ in range(60):
        if mac in virsh("net-dhcp-leases", "bunker"):
            return True
        time.sleep(1)
    return False


def main():
    lista = tomllib.loads((RAIZ / "catalogo/sistemas.toml").read_text())["sistema"]
    versao = next(s["versao"] for s in lista if s["id"] == "debian")
    pasta = DADOS / "sistemas/debian"
    rodar("install", "-d", "-o", "bunker", "-g", "bunker", "-m", "0750", str(pasta.parent), str(pasta))
    iso = pasta / f"{versao}.iso"
    rodar("install", "-o", "bunker", "-g", "bunker", "-m", "0640", "/usr/lib/ipxe/ipxe.iso", str(iso))

    i = Interface()
    i.pedir("POST", "/entrar", {"senha": SENHA})
    nova = {"sistema": "debian", "memoria_gb": 1, "processadores": 1, "disco_gb": 5}
    for nome in ("um", "dois"):
        i.pedir("POST", "/virtuais", {"nome": nome, **nova})
        conferir(f"{nome} criada", i.maquina(nome)["estado"], "ligada")
        conferir(f"{nome} leu o ISO e pediu endereço", pegou_endereco(nome), True)

    m = i.maquina("um")
    conferir("lida de volta", (m["memoria_gb"], m["processadores"], m["disco_gb"]), (1, 1, 5))
    portas = [l for l in rodar("bridge", "-d", "link", "show").splitlines() if "isolated on" in l]
    conferir("portas isoladas uma da outra", len(portas), 2)
    conferir("nenhuma porta de tela aberta", "qemu" in rodar("ss", "-ltunp"), False)
    donos = set(rodar("ps", "-C", "qemu-system-x86_64", "-o", "user:20=").split())
    conferir("o QEMU não roda como root nem como o Bunker", donos, {"libvirt-qemu"})
    outro = subprocess.run(["sudo", "-u", "nobody", "ls", str(DADOS / "maquinas")], capture_output=True)
    conferir("outro usuário não entra na pasta", outro.returncode != 0, True)
    qemu = subprocess.run(["sudo", "-u", "libvirt-qemu", "ls", str(DADOS)], capture_output=True)
    conferir("o QEMU atravessa, mas não lista os apps", qemu.returncode != 0, True)

    conferir("AppArmor cerca a máquina", "apparmor" in virsh("dominfo", "bunker-um"), True)

    status, tela = i.tela("um")
    conferir("a tela abre", (status, quadro(tela)), (101, b"RFB 003.008\n"))
    conferir("sem sessão não abre", i.tela("um", cookie="")[0], 401)
    conferir("de outra página não abre", i.tela("um", origem="https://outro.exemplo")[0], 403)

    i.agir("um", "reiniciar")
    i.agir("um", "ligar-com-servidor")
    conferir("liga com o servidor", i.maquina("um")["liga_com_servidor"], True)
    i.pedir("POST", "/virtuais/um/remover", {}, espera=(409,))
    i.agir("um", "forcar")
    conferir("forçada", i.maquina("um")["estado"], "desligada")
    conferir("a tela aberta caiu com ela", quadro(tela), b"")
    conferir("desligada não tem tela", i.tela("um")[0], 409)

    i.pedir("POST", "/virtuais/um/remover", {})
    conferir("removida, disco guardado", [s["nome"] for s in i.pedir("GET", "/virtuais")["sobras"]], ["um"])
    i.pedir("POST", "/sobras/um/trazer-de-volta")
    i.agir("um", "ligar")
    conferir("voltou e ligou", i.maquina("um")["estado"], "ligada")

    # Sem o ISO, uma máquina já criada ainda liga, pelo disco.
    i.agir("um", "forcar")
    i.pedir("POST", "/sistemas/debian/apagar")
    conferir("o Bunker apaga o ISO que o QEMU usou", iso.exists(), False)
    i.agir("um", "ligar")

    for nome in ("um", "dois"):
        i.agir(nome, "forcar")
        i.pedir("POST", f"/virtuais/{nome}/remover", {"apagar_disco_de": nome})
    fim = i.pedir("GET", "/virtuais")
    conferir("nada sobrou", (fim["maquinas"], fim["sobras"]), ([], []))
    conferir("nem no disco", list((DADOS / "maquinas").iterdir()), [])
    shutil.rmtree(pasta, ignore_errors=True)
    print("ok")


if __name__ == "__main__":
    main()
