"""A rede das máquinas com um convidado de verdade (decisões 0019 e 0021).

Precisa de root e do que scripts/preparar-maquinas.sh deixa pronto, mais o
pacote ipxe. Não precisa de KVM. Rode só num computador de teste: ele liga e
desliga a rede "bunker" e apaga a regra de isolamento para o caso de controle.

  sudo bash scripts/preparar-maquinas.sh && sudo apt-get install -y ipxe
  sudo python3 tests-maquinas/isolamento.py

O convidado (iPXE) pede uma página a cada endereço. Os servidores, em redes
separadas do Linux, anotam quem conseguiu chegar.
"""

import http.server
import os
import socket
import socketserver
import subprocess
import sys
import time
from pathlib import Path

PASTA = Path("/var/lib/libvirt/images/bunker-teste")
CHEGOU = PASTA / "chegou"
REGRA = Path("/usr/local/share/bunker/maquinas/isolamento.nft")
TABELA = ["nft", "list", "table", "inet", "bunker_maquinas"]
VIRSH = ["virsh", "-q", "-c", "qemu:///system"]
NOME = "teste-isolamento"
COM_SYSTEMD = Path("/run/systemd/system").is_dir()

# nome: (endereço do servidor de mentira, endereço deste computador nessa rede)
REDES = {
    "internet": ("203.0.113.2", "203.0.113.1"),
    "casa": ("192.168.50.2", "192.168.50.1"),
    "tailscale": ("100.99.1.2", "100.99.1.1"),
}
# O próprio servidor, pela rede das máquinas e pela da casa, e um contêiner
# de porta publicada: o Docker troca o destino antes de a regra olhar.
DESTINOS = {
    "internet": "203.0.113.2:8000",
    "casa": "192.168.50.2:8000",
    "tailscale": "100.99.1.2:8000",
    "servidor": "10.77.0.1:8000",
    "servidor-na-casa": "192.168.50.1:8000",
    "app-publicado": "203.0.113.1:8001",
}


def rodar(*comando, falha=False, **k):
    r = subprocess.run(comando, capture_output=True, text=True, **k)
    if not falha and r.returncode:
        sys.exit(f"{' '.join(comando)}\n{r.stdout}{r.stderr}")
    return r


def servir(ip):
    """Roda dentro da rede separada: anota o caminho pedido."""

    class Anota(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            with CHEGOU.open("a") as f:
                f.write(self.path.strip("/") + "\n")
            self.send_response(200)
            self.send_header("Content-Length", "2")
            self.end_headers()
            self.wfile.write(b"ok")

        def log_message(self, *_):
            pass

    # O HTTPServer pergunta o nome do endereço ao DNS, que ali não existe.
    socketserver.ThreadingTCPServer.allow_reuse_address = True
    socketserver.ThreadingTCPServer((ip, 8000), Anota).serve_forever()


def montar(processos):
    PASTA.mkdir(parents=True, exist_ok=True)
    PASTA.chmod(0o755)
    (PASTA / "ipxe.lkrn").write_bytes(Path("/usr/lib/ipxe/ipxe.lkrn").read_bytes())
    eu = [sys.executable, os.path.abspath(__file__), "servir"]
    for nome, (la, aqui) in REDES.items():
        ns, fio = f"bt-{nome}", f"bt-{nome}"[:12]
        rodar("ip", "netns", "add", ns)
        rodar("ip", "link", "add", fio, "type", "veth", "peer", "name", "eth0", "netns", ns)
        rodar("ip", "addr", "add", f"{aqui}/24", "dev", fio)
        rodar("ip", "link", "set", fio, "up")
        rodar("ip", "-n", ns, "addr", "add", f"{la}/24", "dev", "eth0")
        rodar("ip", "-n", ns, "link", "set", "eth0", "up")
        rodar("ip", "-n", ns, "route", "add", "default", "via", aqui)
        processos.append(subprocess.Popen(["ip", "netns", "exec", ns, *eu, la]))
    processos.append(subprocess.Popen([*eu, "0.0.0.0"]))
    rodar(
        "nft", "-f", "-",
        input="table ip bunker_teste {\nchain p {\ntype nat hook prerouting priority dstnat;\n"
        "tcp dport 8001 dnat to 192.168.50.2:8000\n}\n}\n",
    )


    # Sem isto, "não alcançou" podia ser só um servidor que não subiu.
    for nome, (la, _) in REDES.items():
        for _ in range(50):
            with socket.socket() as s:
                s.settimeout(1)
                if s.connect_ex((la, 8000)) == 0:
                    break
            time.sleep(0.1)
        else:
            sys.exit(f"o servidor de mentira da rede {nome} não subiu")


def desmontar(processos):
    rodar(*VIRSH, "destroy", NOME, falha=True)
    for p in processos:
        p.kill()
    for nome in REDES:
        rodar("ip", "netns", "del", f"bt-{nome}", falha=True)
    rodar("nft", "delete", "table", "ip", "bunker_teste", falha=True)
    for f in PASTA.glob("*"):
        f.unlink()
    PASTA.rmdir()


def alcanca():
    """Liga o convidado e devolve os destinos a que ele chegou."""
    pedidos = "".join(f"imgfetch --timeout 4000 http://{e}/{n} ||\n" for n, e in DESTINOS.items())
    (PASTA / "roteiro.ipxe").write_text(
        f"#!ipxe\ndhcp\n{pedidos}imgfetch --timeout 9000 http://203.0.113.2:8000/fim ||\nsleep 600\n"
    )
    xml = PASTA / "convidado.xml"
    xml.write_text(f"""<domain type='qemu'><name>{NOME}</name><memory unit='MiB'>256</memory><vcpu>1</vcpu>
<os><type arch='x86_64' machine='q35'>hvm</type><kernel>{PASTA}/ipxe.lkrn</kernel><initrd>{PASTA}/roteiro.ipxe</initrd></os>
<features><acpi/></features><devices>
<interface type='network'><source network='bunker'/><model type='virtio'/></interface>
</devices></domain>""")
    CHEGOU.write_text("")
    rodar(*VIRSH, "create", str(xml))
    try:
        for _ in range(180):
            chegou = set(CHEGOU.read_text().split())
            if "fim" in chegou:
                return chegou - {"fim"}
            time.sleep(1)
        sys.exit(f"o convidado não terminou; chegou a {chegou}")
    finally:
        rodar(*VIRSH, "destroy", NOME, falha=True)


def tem_regra():
    return rodar(*TABELA, falha=True).returncode == 0


def conferir(o_que, viu, esperado):
    print(f"{'ok ' if viu == esperado else 'ERRO'} {o_que}: {viu}", flush=True)
    if viu != esperado:
        sys.exit(f"esperado: {esperado}")


def main():
    processos = []
    original = REGRA.read_text()
    try:
        montar(processos)
        if COM_SYSTEMD:
            rodar("systemctl", "stop", "bunker-isolamento.timer")

        rodar("nft", "delete", "table", "inet", "bunker_maquinas", falha=True)
        conferir("controle, sem a regra", alcanca(), set(DESTINOS))

        rodar(*VIRSH, "net-destroy", "bunker")
        rodar(*VIRSH, "net-start", "bunker")
        conferir("ligar a rede repõe a regra", tem_regra(), True)
        conferir("com a regra", alcanca(), {"internet"})

        # Como o Docker deixa o servidor.
        rodar("iptables", "-P", "FORWARD", "DROP")
        conferir("com o encaminhamento fechado pelo Docker", alcanca(), {"internet"})
        rodar("iptables", "-P", "FORWARD", "ACCEPT")

        rodar(*VIRSH, "net-destroy", "bunker")
        REGRA.write_text("regra estragada")
        ligou = rodar(*VIRSH, "net-start", "bunker", falha=True).returncode == 0
        conferir("sem conseguir pôr a regra, a rede liga", ligou, False)
        REGRA.write_text(original)
        rodar(*VIRSH, "net-start", "bunker")

        if COM_SYSTEMD:
            rodar("systemctl", "start", "bunker-isolamento.timer")
            time.sleep(3)
            rodar("nft", "delete", "table", "inet", "bunker_maquinas")
            fim = time.time() + 75
            while not tem_regra() and time.time() < fim:
                time.sleep(1)
            conferir("regra apagada por fora volta em até 1 minuto", tem_regra(), True)
            idade = time.time() - Path("/run/bunker-isolamento/em-dia").stat().st_mtime
            conferir("e o arquivo que o bunkerd lê está em dia", idade < 75, True)
        else:
            print("--  sem systemd aqui: não conferi o timer")
    finally:
        REGRA.write_text(original)
        rodar("nft", "-f", str(REGRA), falha=True)
        if COM_SYSTEMD:
            rodar("systemctl", "start", "bunker-isolamento.timer", falha=True)
        rodar("iptables", "-P", "FORWARD", "ACCEPT", falha=True)
        desmontar(processos)
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:2] == ["servir"]:
        servir(sys.argv[2])
    else:
        main()
