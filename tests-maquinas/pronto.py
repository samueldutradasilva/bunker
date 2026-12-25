"""Um sistema pronto, do download ao uso, com KVM e internet de verdade.

  sudo python3 tests-maquinas/pronto.py debian-pronto [janelas]

Pede o download e a máquina pela porta da interface, como a página. Depois
entra nela pelo teclado, com o usuário e a senha escolhidos, e a desliga com
sudo: só desliga se a conta, a senha e o teclado estiverem certos. Precisa do
mesmo preparo de ciclo.py. As fotos da tela ficam em /tmp/telas.
"""

import io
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


def olhar_o_disco(nome):
    pasta = Path("/tmp/disco-da-maquina")
    pasta.mkdir(exist_ok=True)
    rodar("modprobe", "nbd", "max_part=16")
    rodar("qemu-nbd", "-r", "-c", "/dev/nbd0", str(DADOS / f"maquinas/{nome}/disco.qcow2"))
    try:
        time.sleep(2)
        rodar("mount", "-o", "ro,noload", "/dev/nbd0p1", str(pasta))
        ler = lambda c: (pasta / c).read_text()
        for c in ("etc/default/keyboard", "etc/default/locale", "etc/locale.conf", "etc/vconsole.conf", "etc/locale.gen", "var/log/cloud-init-output.log"):
            print(f"--- {c}", *[l for l in (ler(c).splitlines() if (pasta / c).exists() else ["(não há)"]) if not l.startswith("#")][-40:], sep="\n")
        print(subprocess.run(f"grep -E 'WARN|ERROR|Traceback|keyboard|locale' {pasta}/var/log/cloud-init.log | tail -30; ls {pasta}/var/lib/dpkg/info | grep -E '^(console-setup|keyboard-conf|locales|kbd)[^/]*list'", shell=True, capture_output=True, text=True).stdout, flush=True)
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
        ver_as_janelas("bunker-casa")
        i.agir("casa", "forcar")
        return olhar_o_disco("casa")

    entrou = entrar_e_desligar(i, "casa", 5)
    if not entrou:
        i.agir("casa", "forcar")
        olhar_o_disco("casa")
    conferir("entrou com a senha escolhida e desligou com sudo", entrou, True)
    print(f"    usada em {time.time() - inicio:.0f} s")
    olhar_o_disco("casa")
    i.agir("casa", "ligar")
    conferir("na segunda vez também entra", entrar_e_desligar(i, "casa", 5), True)
    i.pedir("POST", "/virtuais/casa/remover", {"apagar_disco_de": "casa"})
    conferir("nada sobrou", list((DADOS / "maquinas").iterdir()), [])


main()
