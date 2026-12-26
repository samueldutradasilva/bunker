"""Um sistema pronto, do download ao uso, com KVM e internet de verdade.

  sudo python3 tests-maquinas/pronto.py debian-pronto [janelas]

Pede o download e a máquina pela porta da interface, como a página. Depois
entra nela pelo teclado, com o usuário e a senha escolhidos, e a desliga com
sudo: só desliga se a conta, a senha e o teclado estiverem certos. Precisa do
mesmo preparo de ciclo.py. As fotos da tela ficam em /tmp/telas.
"""

import io
import re
import subprocess
import sys
import time
from pathlib import Path

from PIL import Image

from ciclo import DADOS, SENHA, Interface, conferir, pegou_endereco, rodar, virsh

USUARIO = "maria"
# A "/" fica numa tecla que só o teclado ABNT2 tem.
SENHA_DA_MAQUINA = "senha/boa1"
TECLAS = {"/": "KEY_RO", " ": "KEY_SPACE", "\n": "KEY_ENTER"}
TELAS = Path("/tmp/telas")


def digitar(dominio, texto):
    for c in texto:
        virsh("send-key", dominio, "--codeset", "linux", TECLAS.get(c, f"KEY_{c.upper()}"))
        time.sleep(0.05)


def foto(dominio, nome):
    TELAS.mkdir(exist_ok=True)
    bruta = TELAS / "bruta"
    virsh("screenshot", dominio, str(bruta))
    imagem = Image.open(io.BytesIO(bruta.read_bytes())).convert("RGB")
    imagem.save(TELAS / f"{nome}.png")
    return imagem


def entrar_e_desligar(i, nome, minutos):
    """Tenta até a máquina aceitar: antes de ela estar pronta, nada acontece."""
    dominio = f"bunker-{nome}"
    fim = time.time() + minutos * 60
    while time.time() < fim:
        # Volta ao começo, esteja pedindo usuário, senha ou comando.
        subprocess.run(["virsh", "-q", "send-key", dominio, "KEY_LEFTCTRL", "KEY_C"], capture_output=True)
        time.sleep(4)
        for texto, espera in [
            (f"{USUARIO}\n", 3),
            (f"{SENHA_DA_MAQUINA}\n", 6),
            ("sudo poweroff\n", 3),
            (f"{SENHA_DA_MAQUINA}\n", 15),
        ]:
            if i.maquina(nome)["estado"] == "desligada":
                return True
            foto(dominio, "texto")
            try:
                digitar(dominio, texto)
            except SystemExit:
                pass  # desligou no meio
            time.sleep(espera)
    return i.maquina(nome)["estado"] == "desligada"


class Terminal:
    """O que a página faz: manda o que o dono digita e responde que a janela
    tem 30 linhas e 100 colunas quando a máquina pergunta."""

    def __init__(self, i, nome):
        status, _ = i.tela(nome, canal="terminal")
        conferir("o terminal abre", status, 101)
        self.s = i.soquete
        self.s.settimeout(1)
        self.visto = b""
        self.cauda = b""

    def mandar(self, texto):
        dados = texto.encode() if isinstance(texto, str) else texto
        assert len(dados) < 126
        # Máscara de zeros: o protocolo a exige do navegador, qualquer que seja.
        self.s.sendall(bytes([0x82, 0x80 | len(dados), 0, 0, 0, 0]) + dados)

    def ler(self):
        s = self.s

        def exato(n):
            b = b""
            while len(b) < n:
                novo = s.recv(n - len(b))
                if not novo:
                    sys.exit("o terminal caiu")
                b += novo
            return b
        try:
            _, n = exato(2)
        except TimeoutError:
            return
        s.settimeout(10)
        n = int.from_bytes(exato(2)) if n == 126 else int.from_bytes(exato(8)) if n == 127 else n
        novo = exato(n)
        s.settimeout(1)
        self.visto += novo
        # A pergunta pode chegar partida em dois pedaços.
        self.cauda += novo
        while b"\x1b[6n" in self.cauda:
            self.cauda = self.cauda.split(b"\x1b[6n", 1)[1]
            self.mandar(b"\x1b[30;100R")
        self.cauda = self.cauda[-3:]

    def esperar(self, trecho, segundos=60, insistir=None):
        fim = time.time() + segundos
        trechos = trecho if isinstance(trecho, tuple) else (trecho,)
        while not any(t in self.visto for t in trechos):
            if time.time() > fim:
                print(self.visto[-3000:].decode(errors="replace"))
                sys.exit(f"o terminal não mostrou {trecho!r}")
            self.ler()
            if insistir and not any(t in self.visto for t in trechos) and time.time() % 5 < 1:
                self.mandar(insistir)
        self.visto = b""


def usar_o_terminal(i, nome):
    t = Terminal(i, nome)
    for vez in range(5):
        t.esperar(b"login: ", 180, insistir="\r")
        t.mandar(f"{USUARIO}\r")
        t.esperar((b"assword: ", b"Senha: "))
        t.mandar(f"{SENHA_DA_MAQUINA}\r")
        # O sinal de que o bash está pronto para ouvir.
        t.esperar(b"\x1b[?2004h")
        t.mandar("echo tamanho $(stty size) ação $((6*7)) $TERM\r")
        t.esperar("tamanho 30 100 ação 42 xterm-256color".encode())
        if vez == 0:
            t.mandar("cat /proc/sys/kernel/printk\r")
            t.esperar(b"3\t4\t1\t3")
        t.mandar("exit\r")
    print("ok  terminal: cinco vezes entra, sabe o tamanho e mostra acento", flush=True)


def tirar_a_serial(nome):
    """Deixa a máquina como as criadas antes de o terminal existir."""
    xml = re.sub(r"<serial .*?</serial>|<console .*?</console>", "", virsh("dumpxml", "--inactive", f"bunker-{nome}"), flags=re.S)
    Path("/tmp/antiga.xml").write_text(xml)
    virsh("define", "/tmp/antiga.xml")
    conferir("sem a serial", "serie.sock" in virsh("dumpxml", f"bunker-{nome}"), False)


def olhar_o_disco(nome):
    pasta = Path("/tmp/disco-da-maquina")
    pasta.mkdir(exist_ok=True)
    rodar("modprobe", "nbd", "max_part=16")
    rodar("qemu-nbd", "-r", "-c", "/dev/nbd0", str(DADOS / f"maquinas/{nome}/disco.qcow2"))
    try:
        time.sleep(2)
        rodar("mount", "-o", "ro,noload", "/dev/nbd0p1", str(pasta))
        ler = lambda c: (pasta / c).read_text()
        avisos = [l for l in ler("var/log/cloud-init.log").splitlines() if "WARNING" in l or "ERROR" in l]
        print(*avisos[-10:], sep="\n", flush=True)
        conferir("nome da máquina", ler("etc/hostname").strip(), nome)
        locale = pasta / "etc/locale.conf"
        texto = locale.read_text() if locale.exists() else ler("etc/default/locale")
        conferir("idioma", "pt_BR.UTF-8" in texto, True)
        conferir("idioma instalado", "pt_BR" in rodar("localedef", "--list-archive", str(pasta / "usr/lib/locale/locale-archive")), True)
        conferir("fuso", str((pasta / "etc/localtime").readlink()).endswith("America/Sao_Paulo"), True)
        conferir("teclado", 'XKBLAYOUT="br"' in ler("etc/default/keyboard"), True)
        conferir("preparo terminado", (pasta / "var/lib/bunker-preparada").exists(), True)
        conferir("cloud-init desligado", (pasta / "etc/cloud/cloud-init.disabled").exists(), True)
        conferir("só a conta do dono", [l.split(":")[0] for l in ler("etc/passwd").splitlines() if 1000 <= int(l.split(":")[2]) < 60000], [USUARIO])
        gigas = int(rodar("df", "--output=size", "-BG", str(pasta)).split()[-1].rstrip("G"))
        conferir("o sistema usa o disco todo", gigas >= 13, True)
    finally:
        subprocess.run(["umount", str(pasta)])
        rodar("qemu-nbd", "-d", "/dev/nbd0")


def entrar_no_meio(dominio):
    """Um dono apressado entra no console com a instalação em andamento. A
    sessão dele nasce antes das peças da área de trabalho."""
    for _ in range(4):
        subprocess.run(["virsh", "-q", "send-key", dominio, "KEY_LEFTCTRL", "KEY_C"], capture_output=True)
        time.sleep(4)
        digitar(dominio, f"{USUARIO}\n")
        time.sleep(3)
        digitar(dominio, f"{SENHA_DA_MAQUINA}\n")
        time.sleep(4)
    foto(dominio, "no-meio")


def ver_as_janelas(dominio):
    """O console tem poucas cores; a área de trabalho, centenas."""
    inicio = time.time()
    while time.time() - inicio < 40 * 60:
        time.sleep(20)
        cores = foto(dominio, "entrada").getcolors(1 << 20)
        if len(cores) > 300:
            print(f"ok  área de trabalho em {(time.time() - inicio) / 60:.0f} min", flush=True)
            break
    else:
        sys.exit("a área de trabalho não apareceu")
    time.sleep(10)
    foto(dominio, "entrada")
    digitar(dominio, f"{SENHA_DA_MAQUINA}\n")
    time.sleep(45)
    foto(dominio, "area-de-trabalho")


def main():
    sistema, janelas = sys.argv[1], "janelas" in sys.argv[2:]
    i = Interface()
    i.pedir("POST", "/entrar", {"senha": SENHA})
    i.pedir("POST", f"/sistemas/{sistema}/baixar", espera=(202,))
    while (s := next(s for s in i.pedir("GET", "/sistemas") if s["id"] == sistema)["situacao"]) == "conferindo" or "baixando" in s:
        time.sleep(2)
    conferir("baixado e conferido", s, "pronto")

    inicio = time.time()
    preparo = {"usuario": USUARIO, "senha": SENHA_DA_MAQUINA, "teclado": "abnt2", "janelas": janelas}
    i.pedir(
        "POST",
        "/virtuais",
        {"nome": "casa", "sistema": sistema, "memoria_gb": 2, "processadores": 2, "disco_gb": 15, "preparo": preparo},
    )
    conferir("ligou", i.maquina("casa")["estado"], "ligada")
    print(f"    criada em {time.time() - inicio:.0f} s")
    conferir("a tela sabe o teclado", i.maquina("casa")["teclado"], "abnt2")
    conferir("chegou à rede", pegou_endereco("casa"), True)
    if janelas:
        time.sleep(25)
        entrar_no_meio("bunker-casa")
        ver_as_janelas("bunker-casa")
        # Com a área de trabalho aberta, que tentaria perguntar antes.
        i.agir("casa", "desligar")
        conferir("avisa que está desligando", i.maquina("casa")["estado"] in ("desligando", "desligada"), True)
        fim = time.time() + 60
        while i.maquina("casa")["estado"] != "desligada" and time.time() < fim:
            time.sleep(2)
        conferir("desliga com as janelas abertas", i.maquina("casa")["estado"], "desligada")
        return olhar_o_disco("casa")

    entrou = entrar_e_desligar(i, "casa", 5)
    if not entrou:
        i.agir("casa", "forcar")
        olhar_o_disco("casa")
    conferir("entrou com a senha escolhida e desligou com sudo", entrou, True)
    print(f"    usada em {time.time() - inicio:.0f} s")
    olhar_o_disco("casa")
    tirar_a_serial("casa")
    i.agir("casa", "ligar")
    usar_o_terminal(i, "casa")
    conferir("na segunda vez também entra", entrar_e_desligar(i, "casa", 5), True)
    i.pedir("POST", "/virtuais/casa/remover", {"apagar_disco_de": "casa"})
    conferir("nada sobrou", list((DADOS / "maquinas").iterdir()), [])


main()
