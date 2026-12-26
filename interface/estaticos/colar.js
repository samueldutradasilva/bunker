// Colar numa máquina. Uma linha vai direto; mais de uma aparece antes numa
// caixa, porque cada quebra de linha pode rodar um comando.

const caixa = document.createElement("dialog");
caixa.className = "folha colar";
caixa.setAttribute("aria-labelledby", "colar-titulo");
caixa.innerHTML = `
  <form method="dialog">
    <h2 id="colar-titulo">Colar na máquina</h2>
    <p class="suave" id="colar-porque"></p>
    <textarea aria-label="Texto para colar" rows="8" autocapitalize="none" autocorrect="off" autocomplete="off" spellcheck="false"></textarea>
    <div class="botoes">
      <button value="mandar">Mandar para a máquina</button>
      <button class="leve" value="">Cancelar</button>
    </div>
  </form>`;
document.body.append(caixa);
const campo = caixa.querySelector("textarea");
const porque = caixa.querySelector("#colar-porque");

// A quebra do fim sai: quem aperta Enter é o dono.
const arrumar = (t) => t.replace(/\r\n?/g, "\n").replace(/\n+$/, "");

export function colarTexto(texto, mandar) {
  const pronto = arrumar(texto);
  if (pronto && !pronto.includes("\n")) return mandar(pronto);
  perguntar(pronto, "São várias linhas. Confira: cada quebra de linha pode rodar um comando.", mandar);
}

// O botão Colar. O navegador pode negar a leitura do que foi copiado; aí a
// caixa abre vazia, para colar nela.
export async function colarDoNavegador(mandar) {
  let texto = "";
  try {
    texto = await navigator.clipboard.readText();
  } catch {
    // Negado ou sem suporte.
  }
  if (texto.trim()) return colarTexto(texto, mandar);
  perguntar("", "O navegador não entregou nada copiado. Cole ou escreva aqui.", mandar);
}

function perguntar(texto, motivo, mandar) {
  campo.value = texto;
  porque.textContent = motivo;
  caixa.returnValue = "";
  caixa.onclose = () => {
    const final = arrumar(campo.value);
    campo.value = "";
    if (caixa.returnValue === "mandar" && final) mandar(final);
  };
  caixa.showModal();
  campo.focus();
}
