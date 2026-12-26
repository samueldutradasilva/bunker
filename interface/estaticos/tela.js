// A tela de uma máquina: o noVNC ligado ao Bunker por WebSocket.
// O nome vem depois do # no endereço, que o navegador não manda a ninguém.
import RFB from "/novnc.js";
import { colarDoNavegador, colarTexto } from "/colar.js";

const $ = (id) => document.getElementById(id);
const nome = decodeURIComponent(location.hash.slice(1));
let rfb = null;
let abnt2 = false;

function avisar(texto, podeReligar = false) {
  $("aviso").textContent = texto;
  $("aviso").hidden = !texto;
  $("religar").hidden = !podeReligar;
}

// Por que não abriu. Uma conexão WebSocket recusada não diz o motivo.
async function motivo() {
  try {
    const r = await fetch("/api/virtuais", { cache: "no-store" });
    if (r.status === 401) return ["A sessão acabou. Entre de novo no Bunker.", true];
    const maquina = (await r.json()).maquinas.find((m) => m.nome === nome);
    if (!maquina) return ["Essa máquina não existe.", false];
    if (maquina.estado === "desligada") return ["A máquina está desligada. Ligue-a no Bunker.", true];
    return ["A conexão com a tela caiu.", true];
  } catch {
    return ["O Bunker não respondeu. Confira a conexão.", true];
  }
}

// Com que teclado a máquina foi preparada. Sem saber, vale o americano.
async function lerTeclado() {
  try {
    const { maquinas } = await (await fetch("/api/virtuais", { cache: "no-store" })).json();
    abnt2 = maquinas.find((m) => m.nome === nome)?.teclado === "abnt2";
  } catch {
    // Sem resposta, a própria tela já avisa.
  }
}

function conectar() {
  lerTeclado();
  avisar("Conectando…");
  $("quadro").replaceChildren();
  const protocolo = location.protocol === "https:" ? "wss" : "ws";
  const esta = new RFB($("quadro"), `${protocolo}://${location.host}/api/virtuais/${nome}/tela`);
  rfb = esta;
  esta.scaleViewport = true;
  esta.background = "transparent";
  esta.addEventListener("connect", () => {
    avisar("");
    esta.focus();
  });
  esta.addEventListener("disconnect", async () => {
    rfb = null;
    $("quadro").replaceChildren();
    avisar(...(await motivo()));
  });
}

// ---- Teclado do celular ----
// Ele não manda teclas, só muda o texto do campo. O campo guarda sempre um
// recheio, para o "apagar" ter o que apagar; a diferença vira teclas.

const TECLAS = {
  Escape: 0xff1b, Tab: 0xff09, Enter: 0xff0d, Backspace: 0xff08,
  ArrowLeft: 0xff51, ArrowUp: 0xff52, ArrowRight: 0xff53, ArrowDown: 0xff54,
};
const SHIFT = 0xffe1;

// Onde cada caractere fica: a máquina vê teclas, não letras.
const AMERICANO = new Map();
for (const c of "abcdefghijklmnopqrstuvwxyz") {
  AMERICANO.set(c, [`Key${c.toUpperCase()}`, false]);
  AMERICANO.set(c.toUpperCase(), [`Key${c.toUpperCase()}`, true]);
}
const FILEIRAS = [
  ["1234567890", "!@#$%^&*()", (c) => `Digit${c}`],
  ["-=[]\\;'`,./", "_+{}|:\"~<>?", (c, i) =>
    ["Minus", "Equal", "BracketLeft", "BracketRight", "Backslash", "Semicolon",
      "Quote", "Backquote", "Comma", "Period", "Slash"][i]],
];
for (const [baixo, alto, codigo] of FILEIRAS) {
  [...baixo].forEach((c, i) => {
    AMERICANO.set(c, [codigo(c, i), false]);
    AMERICANO.set(alto[i], [codigo(c, i), true]);
  });
}
AMERICANO.set(" ", ["Space", false]);

const ABNT2 = new Map(AMERICANO);
for (const [c, codigo, comShift] of [
  ["'", "Backquote", false], ['"', "Backquote", true],
  ["[", "BracketRight", false], ["{", "BracketRight", true],
  ["]", "Backslash", false], ["}", "Backslash", true],
  ["\\", "IntlBackslash", false], ["|", "IntlBackslash", true],
  [";", "Slash", false], [":", "Slash", true],
  ["/", "IntlRo", false], ["?", "IntlRo", true],
  ["ç", "Semicolon", false], ["Ç", "Semicolon", true],
]) ABNT2.set(c, [codigo, comShift]);
// Teclas que esperam a letra seguinte. Sozinho, o acento sai com espaço.
const ACENTOS = new Map([
  ["\u0301", ["BracketLeft", false]], ["\u0300", ["BracketLeft", true]],
  ["\u0303", ["Quote", false]], ["\u0302", ["Quote", true]],
  ["\u0308", ["Digit6", true]],
]);
const SOLTOS = new Map([
  ["´", "\u0301"], ["`", "\u0300"], ["~", "\u0303"], ["^", "\u0302"], ["¨", "\u0308"],
]);

const tecla = (nome) => rfb?.sendKey(TECLAS[nome], nome);

function escrever(c) {
  if (c === "\n") return tecla("Enter");
  if (abnt2 && (SOLTOS.has(c) || !ABNT2.has(c))) {
    const [letra, acento] = SOLTOS.has(c) ? [" ", SOLTOS.get(c)] : c.normalize("NFD");
    if (ACENTOS.has(acento) && ABNT2.has(letra)) {
      apertar(acento, ...ACENTOS.get(acento));
      return apertar(letra, ...ABNT2.get(letra));
    }
  }
  apertar(c, ...((abnt2 ? ABNT2 : AMERICANO).get(c) ?? [null, false]));
}

function apertar(c, codigo, comShift) {
  const ponto = c.codePointAt(0);
  const simbolo = ponto < 0x100 ? ponto : 0x01000000 + ponto;
  if (comShift) rfb?.sendKey(SHIFT, "ShiftLeft", true);
  rfb?.sendKey(simbolo, codigo);
  if (comShift) rfb?.sendKey(SHIFT, "ShiftLeft", false);
}

const RECHEIO = "_".repeat(50);
const campo = $("texto");
let antes = "";

function encher() {
  campo.value = antes = RECHEIO;
  campo.setSelectionRange(RECHEIO.length, RECHEIO.length);
}

campo.addEventListener("input", (ev) => {
  const agora = campo.value;
  let iguais = 0;
  while (iguais < Math.min(antes.length, agora.length) && antes[iguais] === agora[iguais]) iguais++;
  for (let i = iguais; i < antes.length; i++) tecla("Backspace");
  for (const c of agora.slice(iguais)) escrever(c);
  antes = agora;
  // No meio de uma palavra sugerida, mexer no campo confunde o teclado.
  if (!ev.isComposing && (agora.length > 200 || agora.length < 10)) encher();
});

// Um caractere por vez, com pausa: a fila de teclas da máquina é curta, e o que
// não cabe nela se perde.
async function digitar(texto) {
  rfb?.focus();
  for (const c of texto) {
    escrever(c);
    await new Promise((r) => setTimeout(r, 12));
  }
}
$("colar").addEventListener("click", () => colarDoNavegador(digitar));
campo.addEventListener("paste", (ev) => {
  ev.preventDefault();
  colarTexto(ev.clipboardData.getData("text/plain"), digitar);
});

$("teclado").addEventListener("click", () => {
  const abrir = $("teclas").hidden;
  $("teclas").hidden = !abrir;
  $("teclado").setAttribute("aria-expanded", String(abrir));
  if (abrir) {
    encher();
    campo.focus();
  } else {
    rfb?.focus();
  }
});
for (const b of document.querySelectorAll("[data-tecla]")) {
  // Sem tirar o foco do campo, senão o teclado do celular fecha.
  b.addEventListener("pointerdown", (ev) => ev.preventDefault());
  b.addEventListener("click", () => tecla(b.dataset.tecla));
}
$("cad").addEventListener("click", () => rfb?.sendCtrlAltDel());
$("religar").addEventListener("click", conectar);
$("cheia").hidden = !document.fullscreenEnabled;
$("cheia").addEventListener("click", () => {
  if (document.fullscreenElement) document.exitFullscreen();
  else document.documentElement.requestFullscreen();
});

if (/^[a-z][a-z0-9-]{0,29}$/.test(nome)) {
  $("nome").textContent = nome;
  document.title = `Tela de ${nome}`;
  conectar();
} else {
  avisar("O endereço não diz qual máquina abrir.");
}
