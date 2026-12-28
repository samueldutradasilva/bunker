"""A interface num navegador de verdade, contra um Docker de mentira.

  pip install playwright==1.* && playwright install chromium
  scripts/compilar-interface.sh && cargo build -p bunkerd --example interface_de_mentira
  python3 tests-navegador/interface.py
"""

import base64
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


SEM_SOBRA = "document.documentElement.scrollWidth <= innerWidth"


# O pior contraste entre o texto solto na página e o que pode ficar atrás dele.
CONTRASTE = """() => {
  const luz = (cor) => {
    const [r, g, b] = cor.match(/[\\d.]+/g).map((v) => v / 255)
      .map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const atras = document.querySelector("body > .desenho");
  const cores = [...atras.querySelectorAll("path")].map((p) => getComputedStyle(p).fill);
  cores.push(getComputedStyle(atras).backgroundColor);
  const texto = luz(getComputedStyle(document.body).color);
  return Math.min(...cores.map(luz).map((c) =>
    (Math.max(c, texto) + 0.05) / (Math.min(c, texto) + 0.05)));
}"""


# Cada texto à vista, com a cor dele e o retângulo onde está. O que outra peça
# cobre fica de fora.
TEXTOS = """() => {
  const achados = [];
  const andar = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  while (andar.nextNode()) {
    const no = andar.currentNode, e = no.parentElement;
    if (!no.data.trim()) continue;
    const faixa = document.createRange();
    faixa.selectNodeContents(no);
    for (const r of faixa.getClientRects()) {
      if (r.width < 2 || r.top < 0 || r.left < 0 || r.bottom > innerHeight || r.right > innerWidth) continue;
      const livre = [1, r.width / 2, r.width - 1].every((x) => {
        const dono = document.elementFromPoint(r.x + x, r.y + r.height / 2);
        return dono && (e.contains(dono) || dono.contains(e));
      });
      if (!livre) continue;
      achados.push({ texto: no.data.trim(), cor: getComputedStyle(e).color, x: r.x, y: r.y, l: r.width, a: r.height });
    }
  }
  return achados;
}"""

# Some com as letras e os desenhos, para fotografar só o que está atrás deles.
SEM_LETRAS = """() => {
  const folha = new CSSStyleSheet();
  folha.replaceSync("* { color: transparent !important; transition: none !important; } .casca svg, .barra svg { visibility: hidden; }");
  document.adoptedStyleSheets = [folha];
}"""

# O pior contraste, ponto a ponto, entre cada texto e a foto sem letras.
PIOR_TEXTO = """async ([foto, textos]) => {
  const bytes = Uint8Array.from(atob(foto), (c) => c.charCodeAt(0));
  const imagem = await createImageBitmap(new Blob([bytes]));
  const tela = new OffscreenCanvas(imagem.width, imagem.height).getContext("2d");
  tela.drawImage(imagem, 0, 0);
  const luz = (cor) => {
    const [r, g, b] = cor.map((v) => v / 255)
      .map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  let pior = [99, ""];
  for (const t of textos) {
    const a = luz(t.cor.match(/[\\d.]+/g).slice(0, 3).map(Number));
    const p = tela.getImageData(Math.ceil(t.x), Math.ceil(t.y), Math.max(1, Math.floor(t.l) - 1), Math.max(1, Math.floor(t.a) - 1)).data;
    for (let i = 0; i < p.length; i += 4) {
      const b = luz([p[i], p[i + 1], p[i + 2]]);
      const c = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
      if (c < pior[0]) pior = [c, t.texto];
    }
  }
  return pior;
}"""


def pior_texto(pagina):
    """O contraste como sai na tela: conta transparência, borrão e foto."""
    textos = pagina.evaluate(TEXTOS)
    assert textos, "nenhum texto à vista"
    pagina.evaluate(SEM_LETRAS)
    foto = base64.b64encode(pagina.screenshot(animations="disabled")).decode()
    pagina.evaluate("document.adoptedStyleSheets = []")
    limpa = pagina.context.new_page()
    try:
        return limpa.evaluate(PIOR_TEXTO, [foto, textos])
    finally:
        limpa.close()


def ir(pagina, secao):
    pagina.get_by_role("navigation", name="Principal").get_by_role("link", name=secao).click()


def opcoes(pagina, nome):
    """Abre a folha de um app ou máquina e devolve o que há nela."""
    pagina.get_by_role("button", name=f"Opções de {nome}").click()
    folha = pagina.get_by_role("dialog", name=f"Opções de {nome}")
    expect(folha).to_be_visible()
    return folha


def fechar(pagina):
    pagina.get_by_role("button", name="Fechar", exact=True).click()
    expect(pagina.get_by_role("dialog")).to_have_count(0)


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

            problema = pagina.get_by_role("alert").filter(has_text="Com problema: Home Assistant")
            atalhos = pagina.get_by_role("list", name="Atalhos")
            expect(pagina.get_by_role("heading", name="Seus apps e máquinas")).to_be_visible()
            expect(problema).to_be_visible()
            assert pagina.evaluate("document.cookie") == "", "o script não enxerga a sessão"
            assert pagina.evaluate(SEM_SOBRA), "sobra na largura"
            pagina.evaluate("document.fonts.ready")
            assert pagina.evaluate("document.fonts.check('16px Figtree')"), "a fonte não carregou"
            pagina.screenshot(path=SAIDA / "celular.png")
            pagina.emulate_media(color_scheme="dark")
            pagina.screenshot(path=SAIDA / "celular-escuro.png")

            # Medidas do servidor de verdade.
            for nome in ["Processador", "Memória", "Disco"]:
                expect(pagina.get_by_role("region", name=nome).locator(".numero")).to_contain_text("%")

            # O atalho abre o app; os três pontos, as opções. Esc e o fundo fecham.
            link = pagina.locator("[data-atalho=vaultwarden] a")
            expect(link).to_have_attribute("href", "https://vaultwarden.exemplo.ts.net")
            expect(link).to_contain_text("Rodando")
            casa = opcoes(pagina, "Home Assistant")
            # O texto que o app escreve no log aparece como texto, nunca como HTML.
            expect(casa.get_by_text("<b>texto do app</b>")).to_be_visible()
            assert casa.locator("pre b").count() == 0
            pagina.screenshot(path=SAIDA / "opcoes-escuro.png")
            pagina.emulate_media(color_scheme="light")
            pagina.wait_for_timeout(6_000)  # a busca de cada 5 s não pode fechar a folha
            expect(casa).to_be_visible()
            pagina.keyboard.press("Escape")
            expect(casa).to_have_count(0)
            opcoes(pagina, "Vaultwarden")
            pagina.mouse.click(195, 20)
            expect(pagina.get_by_role("dialog")).to_have_count(0)

            # Busca.
            busca = pagina.get_by_role("searchbox", name="Buscar")
            busca.fill("Home A")
            expect(atalhos.get_by_role("listitem")).to_have_count(1)
            busca.fill("xyz")
            expect(pagina.get_by_text("Nada com esse nome.")).to_be_visible()
            busca.fill("")
            expect(atalhos.get_by_role("listitem")).to_have_count(2)

            # Máquinas: diz o que falta e, depois de arrumado, que está pronto.
            ir(pagina, "Máquinas")
            maquinas = pagina.locator(".pagina")
            expect(maquinas).to_contain_text("A rede isolada das máquinas não está de pé")
            assert maquinas.locator("li").count() == 1
            maquinas.scroll_into_view_if_needed()
            pagina.screenshot(path=SAIDA / "maquinas.png", full_page=True)
            maquinas.get_by_role("button", name="Conferir de novo").click()
            expect(maquinas).to_contain_text("baixe primeiro um sistema")
            expect(maquinas.get_by_role("button", name="Criar máquina")).to_have_count(0)
            expect(maquinas.get_by_role("button", name="Conferir de novo")).to_have_count(0)

            # Sistemas: baixa com progresso; o que caiu diz por quê e continua.
            ubuntu = maquinas.locator("[data-sistema=ubuntu-pronto]")
            debian = maquinas.locator("[data-sistema=debian-pronto]")
            ubuntu.get_by_role("button", name="Baixar Ubuntu 26.04").click()
            expect(ubuntu.get_by_role("progressbar")).to_be_visible()
            pagina.screenshot(path=SAIDA / "sistemas.png", full_page=True)
            debian.get_by_role("button", name="Baixar Debian").click()
            expect(maquinas.get_by_role("alert").filter(has_text="espere ele terminar")).to_be_visible()
            expect(ubuntu).to_contain_text("Pronto para usar", timeout=60_000)
            debian.get_by_role("button", name="Baixar Debian").click()
            expect(debian).to_contain_text("O download falhou.")
            expect(debian).to_contain_text("<b>exemplo</b>")
            assert debian.locator("pre b").count() == 0
            assert pagina.evaluate(SEM_SOBRA), "sobra na largura"
            pagina.screenshot(path=SAIDA / "sistemas-falhou.png", full_page=True)
            debian.get_by_role("button", name="Tentar de novo Debian").click()
            debian.get_by_role("button", name="Cancelar Debian").click()
            expect(debian.get_by_role("button", name="Baixar Debian")).to_be_visible()

            # Criar: o servidor recusa o que não cabe e diz por quê; depois cria.
            maquinas.get_by_role("button", name="Criar máquina").click()
            ficha = maquinas.get_by_role("form", name="Criar máquina")
            nome = ficha.get_by_label("Nome")
            expect(nome).to_have_value("ubuntu")
            nome.press("End")
            nome.press_sequentially(" 2 da São")
            nome.press("Tab")
            expect(nome).to_have_value("ubuntu-2-da-sao")
            nome.fill("")
            ficha.get_by_role("button", name="Criar e ligar").click()
            aviso = ficha.get_by_role("alert")
            expect(aviso).to_contain_text("letras minúsculas")
            assert aviso.bounding_box()["y"] < ficha.get_by_label("Sistema").bounding_box()["y"]
            nome.fill("teste")
            ficha.get_by_label("Seu usuário na máquina").fill("samuel")
            ficha.get_by_label("Senha (").fill("curta")
            ficha.get_by_role("button", name="Criar e ligar").click()
            expect(ficha.get_by_role("alert")).to_contain_text("de 8 a 72")
            ficha.get_by_label("Senha (").fill("senha sintetica")
            ficha.get_by_label("Mostrar a senha").check()
            expect(ficha.get_by_label("Senha (")).to_have_attribute("type", "text")
            expect(ficha.get_by_label("Só texto")).to_be_checked()
            ficha.get_by_label("Com janelas e mouse").check()
            expect(ficha).to_contain_text("uns 10 minutos")
            ficha.get_by_label("Memória").fill("99")
            ficha.get_by_role("button", name="Criar e ligar").click()
            expect(ficha.get_by_role("alert")).to_contain_text("a memória pode ir de 1 a 4 GB")
            expect(ficha.get_by_label("Disco")).to_have_value("20")
            assert pagina.evaluate(SEM_SOBRA), "sobra na largura"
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
            ir(pagina, "Início")
            expect(pagina.locator("[data-atalho=teste] a")).to_have_attribute("href", "/tela.html#teste")
            folha = opcoes(pagina, "teste")
            expect(folha.get_by_role("button", name="Desligar teste", exact=True)).to_be_visible()
            pagina.screenshot(path=SAIDA / "maquina-opcoes.png")
            fechar(pagina)
            ir(pagina, "Máquinas")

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
            assert tela.evaluate(SEM_SOBRA), "sobra na largura"
            tela.screenshot(path=SAIDA / "tela.png")

            # Colar: uma linha vai direto; várias, só depois de conferir.
            tela.get_by_role("button", name="Colar", exact=True).click()
            caixa = tela.get_by_role("dialog", name="Colar na máquina")
            caixa.get_by_label("Texto para colar").fill("bA\n")
            caixa.get_by_role("button", name="Mandar").click()
            espera_cor([200, 0, 0])

            # O terminal: texto de verdade, que dá para copiar.
            with pagina.context.expect_page() as nova:
                teste.get_by_role("link", name="Abrir o terminal de teste").click()
            terminal = nova.value
            terminal.on("pageerror", lambda e: erros.append(str(e)))
            terminal.on("console", lambda m: "Content Security Policy" in m.text and erros.append(m.text))
            linhas = terminal.locator(".xterm-rows")
            expect(linhas).to_contain_text("maria@casa")
            terminal.keyboard.type("oi")
            expect(linhas).to_contain_text("oi")
            colou = "t => { const d = new DataTransfer(); d.setData('text/plain', t);" \
                "document.querySelector('.xterm-helper-textarea').dispatchEvent(" \
                "new ClipboardEvent('paste', {clipboardData: d, bubbles: true, cancelable: true})) }"
            terminal.evaluate(colou, "uma linha\n")
            expect(linhas).to_contain_text("oiuma linha")
            terminal.evaluate(colou, "primeira\nsegunda\n")
            caixa = terminal.get_by_role("dialog", name="Colar na máquina")
            expect(caixa.get_by_label("Texto para colar")).to_have_value("primeira\nsegunda")
            assert "primeira" not in linhas.inner_text()
            terminal.screenshot(path=SAIDA / "terminal-colar.png")
            caixa.get_by_role("button", name="Cancelar").click()
            assert "primeira" not in linhas.inner_text()
            terminal.evaluate("navigator.clipboard.writeText = async (t) => { window.copiado = t }")
            terminal.get_by_role("button", name="Copiar tudo").click()
            terminal.wait_for_function("window.copiado?.includes('oiuma linha')")
            assert terminal.evaluate(SEM_SOBRA), "sobra na largura"
            terminal.screenshot(path=SAIDA / "terminal.png")
            terminal.close()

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
            # Desligar é um pedido: o cartão conta que está esperando.
            teste.get_by_role("button", name="Desligar teste", exact=True).click()
            expect(teste).to_contain_text("Desligando")
            expect(teste.get_by_role("status")).to_contain_text("Pedi para a máquina desligar")
            pagina.screenshot(path=SAIDA / "desligando.png", full_page=True)
            teste.get_by_role("button", name="Forçar desligamento teste").click()
            expect(teste).to_contain_text("Desligada")
            expect(teste.get_by_role("status")).to_have_count(0)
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

            ubuntu.get_by_role("button", name="Apagar Ubuntu 26.04").click()
            expect(ubuntu.get_by_role("button", name="Baixar Ubuntu 26.04")).to_be_visible()

            # O que aparece no início: tirar, subir, desfazer. O aviso de
            # problema não sai nunca. O endereço da seção vale ao recarregar.
            medidas = lambda: pagina.locator(".medida h2").all_inner_texts()
            ir(pagina, "Ajustes")
            pagina.reload()
            for nome in ["Processador", "Memória", "Disco", "Apps instalados", "Máquinas virtuais"]:
                caixa = pagina.get_by_role("checkbox", name=nome)
                expect(caixa).to_be_checked()
                caixa.click()
                expect(caixa).not_to_be_checked()
            alturas = [li.bounding_box()["height"] for li in pagina.locator(".arrumar li").all()]
            assert max(alturas) < 70, "os botões de um bloco quebraram de linha"
            pagina.screenshot(path=SAIDA / "ajustes.png")
            ir(pagina, "Início")
            expect(problema).to_be_visible()
            expect(pagina.get_by_text("Nada por aqui ainda")).to_be_visible()
            assert medidas() == []
            pagina.go_back()
            pagina.get_by_role("button", name="Voltar ao padrão").click()
            pagina.get_by_role("button", name="Subir Disco").click()
            expect(pagina.locator(".arrumar li").nth(1)).to_contain_text("Disco")
            ir(pagina, "Início")
            expect(pagina.locator(".medida h2")).to_have_text(["Processador", "Disco", "Memória"])
            ir(pagina, "Ajustes")
            pagina.get_by_role("button", name="Desfazer").click()
            expect(pagina.locator(".arrumar li").nth(1)).to_contain_text("Memória")

            # Fundo: vale na hora e ao recarregar, e o texto continua legível.
            for esquema in ["light", "dark"]:
                pagina.emulate_media(color_scheme=esquema)
                for nome in ["Mar", "Montanhas", "Dunas", "Liso", "Morros"]:
                    pagina.get_by_role("radio", name=nome, exact=True).check(force=True)
                    atras = pagina.locator(f"body > .fundo-{nome.lower()}")
                    expect(atras).to_have_count(1)
                    contraste = pagina.evaluate(CONTRASTE)
                    assert contraste >= 4.5, f"{nome}, {esquema}: contraste {contraste:.2f}"
                    pagina.wait_for_timeout(100)
                    contraste, texto = pior_texto(pagina)
                    assert contraste >= 4.5, f"{nome}, {esquema}, {texto}: {contraste:.2f}"
                    pagina.screenshot(path=SAIDA / f"fundo-{nome.lower()}-{esquema}.png")
            # As fotos: a do dia e a da noite, e o texto solto com placa atrás.
            for esquema, fim in [("light", ""), ("dark", "-noite")]:
                pagina.emulate_media(color_scheme=esquema)
                for nome in ["Morros", "Mar", "Montanhas", "Dunas"]:
                    ir(pagina, "Ajustes")
                    pagina.get_by_role("radio", name=f"{nome} (foto)").check(force=True)
                    foto = pagina.locator(f"body > .fundo-{nome.lower()}-foto img")
                    expect(foto).to_have_js_property("complete", True)
                    assert foto.evaluate("f => [new URL(f.currentSrc).pathname, f.naturalWidth]") == [
                        f"/fundo-{nome.lower()}{fim}.webp", 1600]
                    if nome == "Mar":
                        pagina.screenshot(path=SAIDA / f"ajustes-fotos-{esquema}.png")
                    ir(pagina, "Início")
                    expect(pagina.get_by_role("heading", name="Seus apps e máquinas")).to_be_visible()
                    # O vidro deixa a foto passar: a medida é nos pontos da tela.
                    assert pagina.locator(".atalho").first.evaluate(
                        "e => getComputedStyle(e).backdropFilter").startswith("blur"), "o vidro sumiu"
                    for largura, altura in [(1280, 800), (390, 844)]:
                        pagina.set_viewport_size({"width": largura, "height": altura})
                        pagina.wait_for_timeout(200)
                        contraste, texto = pior_texto(pagina)
                        assert contraste >= 4.5, f"{nome} (foto), {esquema}, {largura}, {texto}: {contraste:.2f}"
                    pagina.screenshot(path=SAIDA / f"foto-{nome.lower()}-{esquema}.png")
            # Em Ajustes, o pé escuro da foto fica atrás do texto.
            pagina.emulate_media(color_scheme="light")
            pagina.set_viewport_size({"width": 1280, "height": 800})
            ir(pagina, "Ajustes")
            for nome in ["Morros", "Montanhas"]:
                pagina.get_by_role("radio", name=f"{nome} (foto)").check(force=True)
                pagina.wait_for_timeout(300)
                contraste, texto = pior_texto(pagina)
                assert contraste >= 4.5, f"Ajustes, {nome} (foto), {texto}: {contraste:.2f}"
            pagina.get_by_role("radio", name="Dunas (foto)").check(force=True)
            ir(pagina, "Início")
            pagina.screenshot(path=SAIDA / "foto-computador.png")
            pagina.emulate_media(color_scheme="dark")
            pagina.screenshot(path=SAIDA / "foto-computador-escuro.png")
            pagina.set_viewport_size({"width": 390, "height": 844})
            ir(pagina, "Ajustes")
            pagina.get_by_role("radio", name="Morros", exact=True).check(force=True)
            expect(pagina.locator("body > .fundo-morros")).to_have_count(1)

            pagina.emulate_media(color_scheme="light")
            pagina.get_by_role("radio", name="Mar", exact=True).check(force=True)
            expect(pagina.locator("body > .fundo-mar")).to_have_count(1)
            pagina.reload()
            expect(pagina.get_by_role("radio", name="Mar", exact=True)).to_be_checked()
            pagina.get_by_role("button", name="Desfazer").click()
            expect(pagina.locator("body > .fundo-morros")).to_have_count(1)
            ir(pagina, "Início")
            expect(pagina.locator(".medida h2")).to_have_text(["Processador", "Memória", "Disco"])

            cofre = opcoes(pagina, "Vaultwarden")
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
            assert pagina.evaluate(SEM_SOBRA), "sobra na largura"
            cofre.get_by_role("button", name="Parar").click()
            expect(cofre).to_contain_text("Parado")
            expect(log).to_be_visible()
            cofre.get_by_role("button", name="Iniciar").click()
            expect(cofre).to_contain_text("Rodando")
            cofre.get_by_role("button", name="Log de vaultwarden").click()
            expect(log).to_have_count(0)
            fechar(pagina)
            # O que o app escreve aparece como texto também aqui.
            casa = opcoes(pagina, "Home Assistant")
            casa.get_by_role("button", name="Log de home-assistant").click()
            expect(casa.locator("pre.log")).to_contain_text("<b>texto do app</b>")
            assert casa.locator("pre b").count() == 0
            casa.get_by_role("button", name="Log de home-assistant").click()

            # Atualizar: a versão nova pede algo que o dono nunca confirmou.
            casa.get_by_role("button", name="Atualizar home-assistant").click()
            expect(casa.get_by_text("usa a rede do servidor diretamente")).to_be_visible()
            pagina.screenshot(path=SAIDA / "permissao.png", full_page=True)
            casa.get_by_role("button", name="Cancelar").click()
            expect(casa).not_to_contain_text("usa a rede")
            expect(casa).to_contain_text("Versão 2026.1.0")
            fechar(pagina)

            # Instalar: a primeira tentativa falha e diz por quê; a segunda vai,
            # mesmo com a página fechada no meio.
            ir(pagina, "Instalar")
            oferta = pagina.locator("[data-oferta]")
            expect(oferta).to_have_count(1)
            assert oferta.get_attribute("data-oferta") == "escuta"
            app = pagina.locator("[data-app=escuta]")
            for tentativa in range(2):
                ir(pagina, "Instalar")
                oferta.get_by_role("button", name="Instalar Escuta").click()
                if tentativa == 0:
                    pagina.screenshot(path=SAIDA / "instalar.png")
                    assert pagina.evaluate(SEM_SOBRA), "sobra na largura"
                oferta.get_by_role("button", name="Instalar", exact=True).click()
                # Quem mandou instalar vai para onde o andamento aparece.
                expect(app).to_contain_text("Instalando…")
                if tentativa == 0:
                    expect(app).to_contain_text("A instalação falhou.")
                    pagina.screenshot(path=SAIDA / "falhou.png")
                    app.get_by_role("button", name="Dispensar aviso").click()
                    expect(app).to_have_count(0)
            pagina.goto("about:blank")
            time.sleep(1)
            pagina.goto(url)
            expect(pagina.locator("[data-atalho=escuta]")).to_contain_text("Rodando")
            ir(pagina, "Instalar")
            expect(pagina.get_by_text("Todos os apps do catálogo já estão aqui.")).to_be_visible()
            ir(pagina, "Início")

            casa = opcoes(pagina, "Home Assistant")
            casa.get_by_role("button", name="Atualizar home-assistant").click()
            casa.get_by_role("button", name="Permitir e atualizar").click()
            expect(casa).to_contain_text("Atualizando…")
            expect(casa).not_to_contain_text("2026.1.0")
            expect(casa.get_by_role("button", name="Atualizar home-assistant")).to_have_count(0)
            fechar(pagina)

            # Remover: os dados ficam, a menos que o dono escreva o nome.
            app = opcoes(pagina, "Escuta")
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
            assert pagina.evaluate(SEM_SOBRA), "sobra na largura"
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
            expect(pagina.locator("[data-atalho=escuta]")).to_have_count(0)
            expect(pagina.locator("[data-atalho=vaultwarden]")).to_contain_text("Rodando")
            ir(pagina, "Instalar")
            expect(pagina.locator("[data-oferta=escuta]")).to_be_visible()

            # Recarregar mantém a sessão; sair vale também para a outra aba.
            outra = pagina.context.new_page()
            outra.set_viewport_size({"width": 1200, "height": 800})
            outra.goto(url)
            expect(outra.get_by_role("heading", name="Seus apps e máquinas")).to_be_visible()
            expect(outra.locator(".numero").first).to_contain_text("%")
            outra.screenshot(path=SAIDA / "computador.png")
            outra.emulate_media(color_scheme="dark")
            outra.screenshot(path=SAIDA / "computador-escuro.png")
            # A barra cresce sob o mouse, menos nos vizinhos, e volta ao tamanho.
            # Quem pediu menos movimento ao sistema não a vê crescer.
            outra.emulate_media(color_scheme="light")
            larguras = lambda: outra.locator(".barra .traco").evaluate_all(
                "todos => todos.map(t => Math.round(t.getBoundingClientRect().width))")
            altura = lambda: outra.locator(".barra").bounding_box()["height"]
            parada, alta = larguras(), altura()
            alvo = outra.locator(".barra a").nth(1).bounding_box()
            meio = (alvo["x"] + alvo["width"] / 2, alvo["y"] + alvo["height"] / 2)
            outra.mouse.move(*meio)
            outra.wait_for_timeout(300)
            crescida = larguras()
            assert crescida[1] > crescida[2] > parada[2], crescida
            assert crescida[0] == crescida[2] and crescida[3] == parada[3], crescida
            assert abs(altura() - alta) < 1, "a barra mudou de altura"
            outra.screenshot(path=SAIDA / "barra.png")
            outra.mouse.move(600, 300)
            outra.wait_for_timeout(300)
            assert larguras() == parada
            outra.emulate_media(reduced_motion="reduce")
            outra.mouse.move(*meio)
            assert larguras() == parada
            outra.emulate_media(reduced_motion="no-preference")

            # A aparência escolhida vence a do aparelho, sobrevive a recarregar e
            # chega à outra aba; Automático volta a seguir o aparelho.
            ir(outra, "Ajustes")
            esquema = lambda p: p.evaluate("getComputedStyle(document.documentElement).colorScheme")
            papel = lambda p: p.evaluate("getComputedStyle(document.querySelector('.pagina')).backgroundColor")
            foto = lambda p: p.evaluate("document.querySelector('.miniatura img').currentSrc")
            expect(outra.get_by_role("radio", name="Automático")).to_be_checked()
            def esperar(condicao, oque):
                # Sem `wait_for_function`: a política da página não a deixa rodar.
                for _ in range(50):
                    if condicao():
                        return
                    outra.wait_for_timeout(100)
                raise AssertionError(oque)
            aparelho_claro = papel(outra)
            assert "-noite" not in foto(outra)
            outra.get_by_role("radio", name="Escuro", exact=True).check()
            assert esquema(outra) == "dark" and papel(outra) != aparelho_claro
            esperar(lambda: "-noite" in foto(outra), "a foto não anoiteceu")
            expect(pagina.locator("html[data-tema=escuro]")).to_have_count(1)
            outra.reload()
            expect(outra.get_by_role("radio", name="Escuro", exact=True)).to_be_checked()
            assert esquema(outra) == "dark"
            esperar(lambda: "-noite" in foto(outra), "a foto da noite não voltou")
            outra.set_viewport_size({"width": 360, "height": 740})
            outra.screenshot(path=SAIDA / "aparencia-escura.png")
            outra.emulate_media(color_scheme="dark")
            outra.get_by_role("radio", name="Claro", exact=True).check()
            assert esquema(outra) == "light" and papel(outra) == aparelho_claro
            esperar(lambda: "-noite" not in foto(outra), "a foto não amanheceu")
            outra.screenshot(path=SAIDA / "aparencia-clara.png")
            outra.get_by_role("radio", name="Automático").check()
            assert papel(outra) != aparelho_claro
            outra.emulate_media(color_scheme="light")
            assert papel(outra) == aparelho_claro
            outra.set_viewport_size({"width": 1200, "height": 800})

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
