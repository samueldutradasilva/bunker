"""A interface num navegador de verdade, contra um Docker de mentira.

  pip install playwright==1.* && playwright install chromium
  scripts/compilar-interface.sh && cargo build -p bunkerd --example interface_de_mentira
  python3 tests-navegador/interface.py
"""

import os
import socket
import subprocess
import time
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

RAIZ = Path(__file__).resolve().parent.parent
ALVO = Path(os.environ.get("CARGO_TARGET_DIR", RAIZ / "target"))
SAIDA = Path(os.environ.get("SAIDA", RAIZ / "target/navegador"))
SENHA = "senha sintética de teste"

# A página busca o estado a cada 5 s.
expect.set_options(timeout=12_000)


def subir():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        porta = s.getsockname()[1]
    p = subprocess.Popen([ALVO / "debug/examples/interface_de_mentira", str(porta)])
    for _ in range(100):
        with socket.socket() as s:
            if s.connect_ex(("127.0.0.1", porta)) == 0:
                return p, f"http://localhost:{porta}"
        time.sleep(0.1)
    p.kill()
    raise SystemExit("a interface não subiu")


def main():
    SAIDA.mkdir(parents=True, exist_ok=True)
    servidor, url = subir()
    try:
        with sync_playwright() as pw:
            navegador = pw.chromium.launch(executable_path=os.environ.get("CHROME"))
            pagina = navegador.new_context(viewport={"width": 390, "height": 844}, locale="pt-BR").new_page()
            erros = []
            pagina.on("pageerror", lambda e: erros.append(str(e)))
            pagina.on("console", lambda m: "Content Security Policy" in m.text and erros.append(m.text))

            pagina.goto(url)
            senha = pagina.get_by_label("Senha")
            senha.fill("senha errada qualquer")
            pagina.get_by_role("button", name="Entrar").click()
            expect(pagina.get_by_text("Senha errada.")).to_be_visible()
            pagina.screenshot(path=SAIDA / "entrar.png")
            senha.fill(SENHA)
            senha.press("Enter")

            expect(pagina.get_by_role("heading", name="Apps instalados")).to_be_visible()
            expect(pagina.get_by_role("alert").filter(has_text="Com problema: home-assistant")).to_be_visible()
            # O texto que o app escreve no log aparece como texto, nunca como HTML.
            expect(pagina.get_by_text("<b>texto do app</b>")).to_be_visible()
            assert pagina.locator("pre b").count() == 0
            assert pagina.evaluate("document.cookie") == "", "o script não enxerga a sessão"
            assert pagina.evaluate("document.documentElement.scrollWidth <= innerWidth"), "sobra na largura"
            pagina.screenshot(path=SAIDA / "celular.png", full_page=True)

            cofre = pagina.locator("[data-app=vaultwarden]")
            expect(cofre).to_contain_text("Rodando")
            cofre.get_by_role("button", name="Parar").click()
            expect(cofre).to_contain_text("Parado")
            cofre.get_by_role("button", name="Iniciar").click()
            expect(cofre).to_contain_text("Rodando")

            # Recarregar mantém a sessão; sair vale também para a outra aba.
            outra = pagina.context.new_page()
            outra.set_viewport_size({"width": 1200, "height": 800})
            outra.goto(url)
            expect(outra.get_by_role("heading", name="Apps instalados")).to_be_visible()
            outra.screenshot(path=SAIDA / "computador.png")
            outra.get_by_role("button", name="Sair").click()
            expect(outra.get_by_label("Senha")).to_be_visible()
            expect(pagina.get_by_label("Senha")).to_be_visible()

            # Servidor caiu com a página aberta: avisa, e volta sozinha ao login.
            senha = outra.get_by_label("Senha")
            senha.fill(SENHA)
            servidor.terminate()
            servidor.wait()
            outra.get_by_role("button", name="Entrar").click()
            expect(outra.get_by_text("O Bunker não respondeu")).to_be_visible()

            assert not erros, erros
            navegador.close()
        print("ok")
    finally:
        servidor.kill()


if __name__ == "__main__":
    main()
