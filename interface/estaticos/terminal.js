// O terminal de uma máquina: o xterm.js ligado à porta serial dela, pelo
// Bunker. O nome vem depois do # no endereço, como na tela.
import { FitAddon, Terminal } from "/xterm.js";
import { colarDoNavegador, colarTexto } from "/colar.js";

const $ = (id) => document.getElementById(id);
const nome = decodeURIComponent(location.hash.slice(1));
const EM_OUTRO_LUGAR = 4001;
let ligacao = null;

const terminal = new Terminal({
  cursorBlink: true,
  fontFamily: "ui-monospace, 'Cascadia Mono', Menlo, Consolas, monospace",
  fontSize: innerWidth < 600 ? 12 : 15,
  scrollback: 5000,
  theme: { background: "#10181b", foreground: "#e6eef0" },
});
const ajuste = new FitAddon();
terminal.loadAddon(ajuste);
terminal.open($("terminal"));

function avisar(texto, podeReligar = false) {
  $("aviso").textContent = texto;
  $("aviso").hidden = !texto;
  $("religar").hidden = !podeReligar;
}

const paraBytes = new TextEncoder();
function mandar(texto) {
  if (ligacao?.readyState === WebSocket.OPEN) ligacao.send(paraBytes.encode(texto));
}
const colar = (texto) => {
  terminal.paste(texto);
  terminal.focus();
};

// Uma conexão recusada não diz o motivo; a lista de máquinas diz.
async function motivo(codigo) {
  if (codigo === EM_OUTRO_LUGAR) return ["O terminal foi aberto em outro lugar.", true];
  try {
    const r = await fetch("/api/virtuais", { cache: "no-store" });
    if (r.status === 401) return ["A sessão acabou. Entre de novo no Bunker.", true];
    const maquina = (await r.json()).maquinas.find((m) => m.nome === nome);
    if (!maquina) return ["Essa máquina não existe.", false];
    if (!maquina.teclado) return ["Essa máquina foi instalada à mão e não tem terminal. Use a tela.", false];
    if (maquina.estado === "desligada") return ["A máquina está desligada. Ligue-a no Bunker.", true];
    return ["Não consegui abrir o terminal. Se a máquina é antiga, desligue e ligue de novo.", true];
  } catch {
    return ["O Bunker não respondeu. Confira a conexão.", true];
  }
}

function conectar() {
  avisar("Conectando…");
  const protocolo = location.protocol === "https:" ? "wss" : "ws";
  const esta = new WebSocket(`${protocolo}://${location.host}/api/virtuais/${nome}/terminal`);
  esta.binaryType = "arraybuffer";
  ligacao = esta;
  esta.addEventListener("open", () => {
    avisar("");
    // O tamanho é medido agora e não muda: a máquina só o pergunta ao entrar.
    ajuste.fit();
    // O que a máquina mostrou antes não volta; só um Enter do dono a faz falar.
    terminal.write("\x1b[2mAperte Enter se nada aparecer.\x1b[0m\r\n");
    terminal.focus();
  });
  esta.addEventListener("message", (ev) => terminal.write(new Uint8Array(ev.data)));
  esta.addEventListener("close", async (ev) => {
    if (ligacao !== esta) return;
    ligacao = null;
    avisar(...(await motivo(ev.code)));
  });
}

terminal.onData(mandar);

// ---- Copiar e colar ----

function rotular() {
  $("copiar").textContent = terminal.hasSelection() ? "Copiar seleção" : "Copiar tudo";
}
terminal.onSelectionChange(rotular);

async function copiar() {
  const tudo = !terminal.hasSelection();
  if (tudo) terminal.selectAll();
  const texto = terminal.getSelection().replace(/[ \t]+$/gm, "").trim();
  terminal.clearSelection();
  try {
    await navigator.clipboard.writeText(texto);
    $("copiar").textContent = "Copiado";
  } catch {
    $("copiar").textContent = "O navegador não deixou";
  }
  setTimeout(rotular, 1500);
}
$("copiar").addEventListener("click", copiar);
$("colar").addEventListener("click", () => colarDoNavegador(colar));
// Antes do xterm, que mandaria tudo sem perguntar.
$("terminal").addEventListener("paste", (ev) => {
  ev.preventDefault();
  ev.stopPropagation();
  colarTexto(ev.clipboardData.getData("text/plain"), colar);
}, true);
// Ctrl+C copia se há algo selecionado; senão interrompe, como em todo terminal.
terminal.attachCustomKeyEventHandler((ev) => {
  const c = ev.type === "keydown" && (ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "c";
  if (c && (terminal.hasSelection() || ev.shiftKey)) {
    ev.preventDefault();
    if (terminal.hasSelection()) copiar();
    return false;
  }
  // Ctrl+V: deixa o navegador colar, e o "paste" acima cuida do resto.
  return !(ev.ctrlKey && ev.key.toLowerCase() === "v");
});

for (const b of document.querySelectorAll("[data-manda]")) {
  // Sem tirar o foco do terminal, senão o teclado do celular fecha.
  b.addEventListener("pointerdown", (ev) => ev.preventDefault());
  b.addEventListener("click", () => mandar(b.dataset.manda));
}
$("religar").addEventListener("click", conectar);

if (/^[a-z][a-z0-9-]{0,29}$/.test(nome)) {
  $("nome").textContent = nome;
  document.title = `Terminal de ${nome}`;
  conectar();
} else {
  avisar("O endereço não diz qual máquina abrir.");
}
