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

            # Medidas do servidor de verdade.
            for nome in ["Processador", "Memória", "Disco"]:
                expect(pagina.get_by_role("region", name=nome).locator(".numero")).to_contain_text("%")

            # Máquinas: diz o que falta e, depois de arrumado, que está pronto.
            maquinas = pagina.get_by_role("region", name="Máquinas virtuais")
            expect(maquinas).to_contain_text("A rede isolada das máquinas não está de pé")
            assert maquinas.locator("li").count() == 1
            maquinas.scroll_into_view_if_needed()
            pagina.screenshot(path=SAIDA / "maquinas.png", full_page=True)
            maquinas.get_by_role("button", name="Conferir de novo").click()
            expect(maquinas).to_contain_text("baixe primeiro um sistema")
            expect(maquinas.get_by_role("button", name="Criar máquina")).to_have_count(0)
            expect(maquinas.get_by_role("button", name="Conferir de novo")).to_have_count(0)

            # Sistemas: baixa com progresso; o que caiu diz por quê e continua.
            ubuntu = maquinas.locator("[data-sistema=ubuntu]")
            debian = maquinas.locator("[data-sistema=debian]")
            ubuntu.get_by_role("button", name="Baixar Ubuntu Server").click()
            expect(ubuntu.get_by_role("progressbar")).to_be_visible()
            pagina.screenshot(path=SAIDA / "sistemas.png", full_page=True)
            debian.get_by_role("button", name="Baixar Debian").click()
            expect(maquinas.get_by_role("alert").filter(has_text="espere ele terminar")).to_be_visible()
            expect(ubuntu).to_contain_text("Pronto para usar", timeout=60_000)
            debian.get_by_role("button", name="Baixar Debian").click()
            expect(debian).to_contain_text("O download falhou.")
            expect(debian).to_contain_text("<b>exemplo</b>")
            assert debian.locator("pre b").count() == 0
            assert pagina.evaluate("document.documentElement.scrollWidth <= innerWidth"), "sobra na largura"
            pagina.screenshot(path=SAIDA / "sistemas-falhou.png", full_page=True)
            debian.get_by_role("button", name="Tentar de novo Debian").click()
            debian.get_by_role("button", name="Cancelar Debian").click()
            expect(debian.get_by_role("button", name="Baixar Debian")).to_be_visible()

            # Criar: o servidor recusa o que não cabe e diz por quê; depois cria.
            maquinas.get_by_role("button", name="Criar máquina").click()
            ficha = maquinas.get_by_role("form", name="Criar máquina")
            nome = ficha.get_by_label("Nome")
            expect(nome).to_have_value("ubuntu")
            nome.fill("Minha Casa")
            ficha.get_by_role("button", name="Criar e ligar").click()
            expect(maquinas.get_by_role("alert").first).to_contain_text("letras minúsculas")
            nome.fill("teste")
            ficha.get_by_label("Memória").fill("99")
            ficha.get_by_role("button", name="Criar e ligar").click()
            expect(maquinas.get_by_role("alert").first).to_contain_text("a memória pode ir de 1 a 4 GB")
            expect(ficha.get_by_label("Disco")).to_have_value("20")
            assert pagina.evaluate("document.documentElement.scrollWidth <= innerWidth"), "sobra na largura"
            pagina.screenshot(path=SAIDA / "criar-maquina.png", full_page=True)
            ficha.get_by_label("Memória").fill("3")
            ficha.get_by_role("button", name="Criar e ligar").click()
            teste = maquinas.locator("[data-maquina=teste]")
            expect(teste).to_contain_text("Ligada")
            expect(teste).to_contain_text("3 GB de memória")
            expect(ficha).to_have_count(0)
            expect(teste.get_by_role("button", name="Remover teste")).to_have_count(0)
            teste.get_by_role("checkbox", name="Ligar junto com o servidor").click()
            expect(teste.get_by_role("checkbox")).to_be_checked()
            pagina.screenshot(path=SAIDA / "maquina.png", full_page=True)

            # A tela: abre em outra página, mostra a máquina e leva as teclas,
            # também as do teclado do celular.
            with pagina.context.expect_page() as nova:
                teste.get_by_role("link", name="Abrir a tela de teste").click()
            tela = nova.value
            tela.on("pageerror", lambda e: erros.append(str(e)))
            tela.on("console", lambda m: "Content Security Policy" in m.text and erros.append(m.text))
            expect(tela.get_by_role("heading", name="teste")).to_be_visible()
            quadro = tela.locator("#quadro canvas")
            cor = "c => [...c.getContext('2d').getImageData(9, 9, 1, 1).data].slice(0, 3)"

            def espera_cor(esperada):
                for _ in range(60):
                    if quadro.count() and quadro.evaluate(cor) == esperada:
                        return
                    tela.wait_for_timeout(100)
                raise AssertionError(f"a tela não ficou {esperada}")

            espera_cor([0, 200, 0])
            expect(tela.locator("#aviso")).to_be_hidden()
            quadro.press("Tab")
            espera_cor([0, 0, 200])
            tela.get_by_role("button", name="Teclado").click()
            texto = tela.get_by_label("Texto para a máquina")
            expect(texto).to_be_focused()
            tela.keyboard.insert_text("A")
            espera_cor([200, 0, 0])
            tela.get_by_role("button", name="Tab", exact=True).click()
            espera_cor([0, 0, 200])
            expect(texto).to_be_focused()
            assert tela.evaluate("document.documentElement.scrollWidth <= innerWidth"), "sobra na largura"
            tela.screenshot(path=SAIDA / "tela.png")

            # Desligou: diz por quê, e religa quando o dono pedir.
            teste.get_by_role("button", name="Forçar desligamento teste").click()
            expect(teste).to_contain_text("Desligada")
            # O VNC de mentira não cai com a máquina; a página é aberta de novo.
            tela.reload()
            expect(tela.get_by_text("A máquina está desligada")).to_be_visible()
            teste.get_by_role("button", name="Ligar teste").click()
            expect(teste).to_contain_text("Ligada")
            tela.get_by_role("button", name="Conectar de novo").click()
            espera_cor([0, 200, 0])
            tela.close()

            # Remover guarda o disco; ela volta; apagar exige o nome.
            teste.get_by_role("button", name="Desligar teste", exact=True).click()
            expect(teste).to_contain_text("Desligada")
            teste.get_by_role("button", name="Remover teste").click()
            caixa = teste.get_by_role("form", name="Remover teste?")
            pagina.wait_for_timeout(4_000)  # a busca de 3 s não fecha a pergunta
            caixa.get_by_role("button", name="Remover", exact=True).click()
            guardado = maquinas.locator("[data-sobra=teste]")
            expect(guardado).to_contain_text("O disco guardado ocupa")
            expect(teste).to_have_count(0)
            guardado.get_by_role("button", name="Trazer teste de volta").click()
            expect(teste).to_contain_text("Desligada")
            teste.get_by_role("button", name="Remover teste").click()
            caixa.get_by_role("checkbox", name="Apagar também o disco").check()
            apagar = caixa.get_by_role("button", name="Remover e apagar o disco")
            expect(apagar).to_be_disabled()
            caixa.get_by_label("Para confirmar, escreva teste").fill("teste")
            pagina.screenshot(path=SAIDA / "remover-maquina.png", full_page=True)
            apagar.click()
            expect(teste).to_have_count(0)
            expect(guardado).to_have_count(0)

            ubuntu.get_by_role("button", name="Apagar Ubuntu Server").click()
            expect(ubuntu.get_by_role("button", name="Baixar Ubuntu Server")).to_be_visible()

            # Arrumar: tirar, subir, desfazer. O aviso de problema não sai nunca.
            blocos = lambda: pagina.locator(".bloco h2").all_inner_texts()
            assert blocos() == ["Processador", "Memória", "Disco", "Apps instalados", "Máquinas virtuais"]
            pagina.get_by_role("button", name="Arrumar painel").click()
            # A busca de cada 5 s não pode fechar o que o dono abriu.
            pagina.wait_for_timeout(6_000)
            expect(pagina.get_by_role("region", name="Arrumar painel")).to_be_visible()
            for nome in ["Processador", "Memória", "Disco", "Apps instalados", "Máquinas virtuais"]:
                pagina.get_by_role("checkbox", name=nome).click()
                expect(pagina.get_by_role("region", name=nome)).to_have_count(0)
            expect(pagina.get_by_role("alert").filter(has_text="Com problema: home-assistant")).to_be_visible()
            expect(pagina.get_by_text("O painel está vazio")).to_be_visible()
            pagina.get_by_role("button", name="Voltar ao padrão").click()
            expect(pagina.locator(".bloco")).to_have_count(5)
            pagina.get_by_role("button", name="Subir Apps instalados").click()
            expect(pagina.locator(".bloco h2").nth(2)).to_have_text("Apps instalados")
            pagina.get_by_role("button", name="Largura de Disco").click()
            expect(pagina.get_by_role("region", name="Disco")).to_have_class("bloco largo")
            assert pagina.evaluate("document.documentElement.scrollWidth <= innerWidth"), "sobra na largura"
            alturas = [li.bounding_box()["height"] for li in pagina.locator(".arrumar li").all()]
            assert max(alturas) < 70, "os botões de um bloco quebraram de linha"
            pagina.screenshot(path=SAIDA / "arrumar.png", full_page=True)
            pagina.get_by_role("button", name="Desfazer").click()
            expect(pagina.get_by_role("region", name="Disco")).to_have_class("bloco")
            pagina.reload()
            expect(pagina.locator(".bloco h2").nth(2)).to_have_text("Apps instalados")

            cofre = pagina.locator("[data-app=vaultwarden]")
            expect(cofre).to_contain_text("Rodando")
            cofre.get_by_role("button", name="Parar").click()
            expect(cofre).to_contain_text("Parado")
            cofre.get_by_role("button", name="Iniciar").click()
            expect(cofre).to_contain_text("Rodando")

            # Log: acompanha o fim sozinho, para de rolar quando o dono sobe,
            # e continua aberto quando o app reinicia.
            cofre.get_by_role("button", name="Log de vaultwarden").click()
            log = cofre.get_by_role("region", name="Log de vaultwarden")
            expect(log).to_contain_text("linha 60")
            falta = "e => e.scrollHeight - e.scrollTop - e.clientHeight"
            pagina.wait_for_timeout(5_000)
            assert log.evaluate(falta) < 24, "não acompanhou o fim"
            pagina.screenshot(path=SAIDA / "log.png", full_page=True)
            antes = log.inner_text()
            log.evaluate("e => { e.scrollTop = 0 }")
            pagina.wait_for_timeout(5_000)
            assert log.inner_text() != antes, "o log parou"
            assert log.evaluate("e => e.scrollTop") == 0, "tirou o dono de onde ele lia"
            assert pagina.evaluate("document.documentElement.scrollWidth <= innerWidth"), "sobra na largura"
            cofre.get_by_role("button", name="Parar").click()
            expect(cofre).to_contain_text("Parado")
            expect(log).to_be_visible()
            cofre.get_by_role("button", name="Iniciar").click()
            expect(cofre).to_contain_text("Rodando")
            cofre.get_by_role("button", name="Log de vaultwarden").click()
            expect(log).to_have_count(0)
            # O que o app escreve aparece como texto também aqui.
            casa = pagina.locator("[data-app=home-assistant]")
            casa.get_by_role("button", name="Log de home-assistant").click()
            expect(casa.locator("pre.log")).to_contain_text("<b>texto do app</b>")
            assert casa.locator("pre b").count() == 0
            casa.get_by_role("button", name="Log de home-assistant").click()

            # Atualizar: a versão nova pede algo que o dono nunca confirmou.
            casa = pagina.locator("[data-app=home-assistant]")
            casa.get_by_role("button", name="Atualizar home-assistant").click()
            expect(casa.get_by_text("usa a rede do servidor diretamente")).to_be_visible()
            pagina.screenshot(path=SAIDA / "permissao.png", full_page=True)
            casa.get_by_role("button", name="Cancelar").click()
            expect(casa).not_to_contain_text("usa a rede")
            expect(casa).to_contain_text("Versão 2026.1.0")

            # Instalar: a primeira tentativa falha e diz por quê; a segunda vai,
            # mesmo com a página fechada no meio.
            pagina.get_by_role("button", name="Instalar um app").click()
            oferta = pagina.locator("[data-oferta]")
            expect(oferta).to_have_count(1)
            assert oferta.get_attribute("data-oferta") == "escuta"
            app = pagina.locator("[data-app=escuta]")
            for tentativa in range(2):
                oferta.get_by_role("button", name="Instalar Escuta").click()
                if tentativa == 0:
                    pagina.screenshot(path=SAIDA / "instalar.png", full_page=True)
                    assert pagina.evaluate("document.documentElement.scrollWidth <= innerWidth"), "sobra na largura"
                oferta.get_by_role("button", name="Instalar", exact=True).click()
                expect(app).to_contain_text("Instalando…")
                if tentativa == 0:
                    expect(app).to_contain_text("A instalação falhou.")
                    pagina.screenshot(path=SAIDA / "falhou.png", full_page=True)
                    app.get_by_role("button", name="Dispensar aviso").click()
                    expect(app).to_have_count(0)
            pagina.goto("about:blank")
            time.sleep(1)
            pagina.goto(url)
            expect(app).to_contain_text("Rodando")
            pagina.get_by_role("button", name="Instalar um app").click()
            expect(pagina.get_by_text("Todos os apps do catálogo já estão aqui.")).to_be_visible()

            casa.get_by_role("button", name="Atualizar home-assistant").click()
            casa.get_by_role("button", name="Permitir e atualizar").click()
            expect(casa).to_contain_text("Atualizando…")
            expect(casa).not_to_contain_text("2026.1.0")
            expect(casa.get_by_role("button", name="Atualizar home-assistant")).to_have_count(0)

            # Remover: os dados ficam, a menos que o dono escreva o nome.
            app.get_by_role("button", name="Remover escuta").click()
            caixa = app.get_by_role("form", name="Remover escuta?")
            caixa.get_by_role("checkbox", name="Apagar também os dados").check()
            apagar = caixa.get_by_role("button", name="Remover e apagar os dados")
            expect(apagar).to_be_disabled()
            nome = caixa.get_by_label("Para confirmar, escreva escuta")
            nome.fill("vaultwarden")
            expect(apagar).to_be_disabled()
            nome.press("Enter")
            expect(app).to_contain_text("Rodando")
            nome.fill("escuta")
            expect(apagar).to_be_enabled()
            assert pagina.evaluate("document.documentElement.scrollWidth <= innerWidth"), "sobra na largura"
            pagina.screenshot(path=SAIDA / "remover.png", full_page=True)
            caixa.get_by_role("checkbox").uncheck()
            # Com o Docker de mentira é rápido: anota se o aviso passou pela tela.
            pagina.evaluate(
                """() => new MutationObserver(() => {
                    if (document.body.innerText.includes("Removendo…")) window.viuRemovendo = true
                }).observe(document.body, {subtree: true, childList: true, characterData: true})"""
            )
            caixa.get_by_role("button", name="Remover", exact=True).click()
            expect(app).to_have_count(0)
            assert pagina.evaluate("window.viuRemovendo") is True, "não avisou que estava removendo"
            # O catálogo, aberto antes, volta a oferecer o app.
            expect(pagina.locator("[data-oferta=escuta]")).to_be_visible()
            expect(cofre).to_contain_text("Rodando")

            # Recarregar mantém a sessão; sair vale também para a outra aba.
            outra = pagina.context.new_page()
            outra.set_viewport_size({"width": 1200, "height": 800})
            outra.goto(url)
            expect(outra.get_by_role("heading", name="Apps instalados")).to_be_visible()
            expect(outra.locator(".numero").first).to_contain_text("%")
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
