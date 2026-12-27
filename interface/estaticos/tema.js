// Aplica o modo claro ou escuro escolhido neste aparelho. Roda antes de a
// página aparecer, para ela não piscar na cor errada; quem grava a escolha é
// Ajustes (interface/src/tema.rs).
(() => {
  const aplicar = () => {
    let tema = null;
    try {
      tema = localStorage.getItem("tema");
    } catch {
      // Navegador que não guarda nada: segue o aparelho.
    }
    if (tema === "claro" || tema === "escuro") document.documentElement.dataset.tema = tema;
    else delete document.documentElement.dataset.tema;
  };
  aplicar();
  // A tela e o terminal de uma máquina ficam em outras abas.
  addEventListener("storage", aplicar);
})();
