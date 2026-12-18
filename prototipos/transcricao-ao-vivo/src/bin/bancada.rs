//! PROTÓTIPO DESCARTÁVEL. Compara dois motores de transcrição ao vivo no mesmo áudio:
//!   nemotron: Nemotron 3.5 ASR Streaming 0.6B int8 (streaming nativo, 560 ms)
//!   whisper:  Whisper small int8 + VAD Silero (streaming simulado, como o Escuta faz hoje)
//! O áudio chega em blocos de 560 ms num relógio simulado de tempo real: se o motor demora mais
//! que o áudio, o texto atrasa. Mede: RTF, atraso da 1ª palavra e do texto final por frase,
//! WER contra a referência, acerto de termos médicos e palavras inventadas em áudio só de ruído.
//!
//! Uso: bancada <nemotron|whisper> <dir-modelos> <ditado.wav> <ditado.json> <so-ruido.wav> [threads] [idioma]

use sherpa_onnx::*;
use std::time::Instant;

const SR: i32 = 16000;
const BLOCO: usize = 8960; // 560 ms

#[derive(Clone)]
struct Evento { t: f64, final_: bool, texto: String }

trait Motor {
    fn bloco(&mut self, amostras: &[f32]) -> Vec<(bool, String)>;
    fn fim(&mut self) -> Vec<(bool, String)>;
}

// ---------- Nemotron ----------
struct Nemotron { rec: OnlineRecognizer, st: OnlineStream, ultimo: String, idioma: String }
impl Nemotron {
    fn novo(dir: &str, threads: i32, idioma: &str) -> Self {
        let m = format!("{dir}/sherpa-onnx-nemotron-3.5-asr-streaming-0.6b-560ms-int8-2026-06-11");
        let mut c = OnlineRecognizerConfig::default();
        c.model_config.transducer.encoder = Some(format!("{m}/encoder.int8.onnx"));
        c.model_config.transducer.decoder = Some(format!("{m}/decoder.int8.onnx"));
        c.model_config.transducer.joiner = Some(format!("{m}/joiner.int8.onnx"));
        c.model_config.tokens = Some(format!("{m}/tokens.txt"));
        c.model_config.num_threads = threads;
        c.model_config.provider = Some("cpu".into());
        c.decoding_method = Some("greedy_search".into());
        // FIM_DE_FALA=0 desliga a detecção de fim de fala (sem reset do fluxo)
        c.enable_endpoint = std::env::var("FIM_DE_FALA").map(|v| v != "0").unwrap_or(true);
        c.rule1_min_trailing_silence = 2.4;
        c.rule2_min_trailing_silence = 0.8;
        c.rule3_min_utterance_length = 20.0;
        let rec = OnlineRecognizer::create(&c).expect("nemotron");
        let st = rec.create_stream();
        if !idioma.is_empty() { st.set_option("language", idioma); }
        Nemotron { rec, st, ultimo: String::new(), idioma: idioma.into() }
    }
    fn drenar(&mut self) -> Vec<(bool, String)> {
        let mut out = vec![];
        while self.rec.is_ready(&self.st) {
            self.rec.decode(&self.st);
        }
        let txt = self.rec.get_result(&self.st).map(|r| r.text).unwrap_or_default();
        if txt != self.ultimo && !txt.trim().is_empty() { out.push((false, txt.clone())); }
        self.ultimo = txt.clone();
        if self.rec.is_endpoint(&self.st) {
            if !txt.trim().is_empty() { out.push((true, txt)); }
            self.rec.reset(&self.st);
            if !self.idioma.is_empty() { self.st.set_option("language", &self.idioma); }
            self.ultimo.clear();
        }
        out
    }
}
impl Motor for Nemotron {
    fn bloco(&mut self, a: &[f32]) -> Vec<(bool, String)> { self.st.accept_waveform(SR, a); self.drenar() }
    fn fim(&mut self) -> Vec<(bool, String)> {
        self.st.accept_waveform(SR, &vec![0.0; (SR as f32 * 0.8) as usize]);
        self.st.input_finished();
        let mut o = self.drenar();
        if !self.ultimo.trim().is_empty() { o.push((true, self.ultimo.clone())); }
        o
    }
}

// ---------- Whisper + VAD ----------
struct Whisper {
    rec: OfflineRecognizer, vad: VoiceActivityDetector,
    pendente: Vec<f32>, fala: Vec<f32>, falando: bool, desde_parcial: usize, historico: Vec<f32>,
}
impl Whisper {
    fn novo(dir: &str, threads: i32, idioma: &str) -> Self {
        let m = format!("{dir}/sherpa-onnx-whisper-small");
        let mut c = OfflineRecognizerConfig::default();
        c.model_config.whisper = OfflineWhisperModelConfig {
            encoder: Some(format!("{m}/small-encoder.int8.onnx")),
            decoder: Some(format!("{m}/small-decoder.int8.onnx")),
            language: Some(if idioma.is_empty() { "pt".into() } else { idioma.into() }),
            task: Some("transcribe".into()),
            tail_paddings: 0, enable_token_timestamps: false, enable_segment_timestamps: false,
        };
        c.model_config.tokens = Some(format!("{m}/small-tokens.txt"));
        c.model_config.num_threads = threads;
        c.model_config.provider = Some("cpu".into());
        let rec = OfflineRecognizer::create(&c).expect("whisper");
        let mut v = VadModelConfig::default();
        v.silero_vad.model = Some(format!("{dir}/silero_vad.onnx"));
        v.silero_vad.threshold = 0.5;
        v.silero_vad.min_silence_duration = 0.5;
        v.silero_vad.min_speech_duration = 0.25;
        v.silero_vad.max_speech_duration = 20.0;
        v.silero_vad.window_size = 512;
        v.sample_rate = SR;
        let vad = VoiceActivityDetector::create(&v, 60.0).expect("vad");
        Whisper { rec, vad, pendente: vec![], fala: vec![], falando: false, desde_parcial: 0, historico: vec![] }
    }
    fn decodificar(&self, a: &[f32]) -> String {
        let s = self.rec.create_stream();
        s.set_option("max_tokens_per_second", "20");
        s.accept_waveform(SR, a);
        self.rec.decode(&s);
        s.get_result().map(|r| r.text).unwrap_or_default().trim().to_string()
    }
    fn segmentos(&mut self, out: &mut Vec<(bool, String)>) {
        while let Some(seg) = self.vad.front() {
            let t = self.decodificar(seg.samples());
            if !t.is_empty() { out.push((true, t)); }
            self.vad.pop();
            self.falando = false; self.fala.clear(); self.desde_parcial = 0;
        }
    }
}
impl Motor for Whisper {
    fn bloco(&mut self, a: &[f32]) -> Vec<(bool, String)> {
        let mut out = vec![];
        self.pendente.extend_from_slice(a);
        self.historico.extend_from_slice(a);
        if self.historico.len() > SR as usize { let n = self.historico.len() - SR as usize; self.historico.drain(..n); }
        let mut i = 0;
        while i + 512 <= self.pendente.len() {
            self.vad.accept_waveform(&self.pendente[i..i + 512]);
            i += 512;
        }
        self.pendente.drain(..i);
        if !self.falando && self.vad.detected() {
            self.falando = true;
            self.fala = self.historico.clone(); // ~1 s antes, para não cortar o começo
        } else if self.falando { self.fala.extend_from_slice(a); }
        self.segmentos(&mut out);
        // parcial a cada ~1,1 s de fala, como uma interface ao vivo faria (PARCIAIS=0 desliga)
        if self.falando && std::env::var("PARCIAIS").map(|v| v != "0").unwrap_or(true) {
            self.desde_parcial += a.len();
            if self.desde_parcial >= 2 * BLOCO {
                self.desde_parcial = 0;
                let t = self.decodificar(&self.fala);
                if !t.is_empty() { out.push((false, t)); }
            }
        }
        out
    }
    fn fim(&mut self) -> Vec<(bool, String)> {
        let mut out = vec![];
        self.vad.flush();
        self.segmentos(&mut out);
        out
    }
}

// ---------- execução em relógio simulado ----------
fn rodar(m: &mut dyn Motor, audio: &[f32]) -> (Vec<Evento>, f64) {
    let mut relogio = 0.0f64;
    let mut gasto = 0.0f64;
    let mut ev = vec![];
    for (k, b) in audio.chunks(BLOCO).enumerate() {
        let chegada = ((k * BLOCO + b.len()) as f64) / SR as f64;
        relogio = relogio.max(chegada);
        let t0 = Instant::now();
        let r = m.bloco(b);
        let dt = t0.elapsed().as_secs_f64();
        gasto += dt; relogio += dt;
        for (f, t) in r { ev.push(Evento { t: relogio, final_: f, texto: t }); }
    }
    let t0 = Instant::now();
    let r = m.fim();
    let dt = t0.elapsed().as_secs_f64();
    gasto += dt; relogio += dt;
    for (f, t) in r { ev.push(Evento { t: relogio, final_: f, texto: t }); }
    (ev, gasto)
}

// ---------- texto ----------
fn sem_acento(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a', 'é' | 'ê' | 'è' => 'e', 'í' | 'î' => 'i',
        'ó' | 'ô' | 'õ' | 'ò' => 'o', 'ú' | 'ü' | 'û' => 'u', 'ç' => 'c', x => x,
    }
}
fn extenso(n: u64) -> String {
    const U: [&str; 20] = ["zero","um","dois","tres","quatro","cinco","seis","sete","oito","nove","dez","onze","doze","treze","quatorze","quinze","dezesseis","dezessete","dezoito","dezenove"];
    const D: [&str; 10] = ["","","vinte","trinta","quarenta","cinquenta","sessenta","setenta","oitenta","noventa"];
    const C: [&str; 10] = ["","cento","duzentos","trezentos","quatrocentos","quinhentos","seiscentos","setecentos","oitocentos","novecentos"];
    if n < 20 { return U[n as usize].into(); }
    if n < 100 { let r = n % 10; return if r == 0 { D[(n/10) as usize].into() } else { format!("{} e {}", D[(n/10) as usize], U[r as usize]) }; }
    if n == 100 { return "cem".into(); }
    if n < 1000 { let r = n % 100; return if r == 0 { C[(n/100) as usize].into() } else { format!("{} e {}", C[(n/100) as usize], extenso(r)) }; }
    if n < 1_000_000 {
        let (m, r) = (n / 1000, n % 1000);
        let mil = if m == 1 { "mil".to_string() } else { format!("{} mil", extenso(m)) };
        return if r == 0 { mil } else { format!("{} e {}", mil, extenso(r)) };
    }
    n.to_string()
}
fn normalizar(s: &str) -> Vec<String> {
    let s = s.to_lowercase().replace('%', " por cento ");
    // números: "4,2" -> quatro virgula dois; "88" -> oitenta e oito
    let mut out = String::new();
    let cs: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        if cs[i].is_ascii_digit() {
            let mut j = i; let mut num = String::new();
            while j < cs.len() && (cs[j].is_ascii_digit() || ((cs[j] == '.' ) && j + 1 < cs.len() && cs[j+1].is_ascii_digit() && j + 3 < cs.len() + 1)) {
                if cs[j] != '.' { num.push(cs[j]); } j += 1;
            }
            out.push(' '); out.push_str(&extenso(num.parse().unwrap_or(0))); out.push(' ');
            if j + 1 < cs.len() && cs[j] == ',' && cs[j+1].is_ascii_digit() { out.push_str(" virgula "); j += 1; }
            i = j; continue;
        }
        out.push(cs[i]); i += 1;
    }
    out.chars().map(sem_acento).map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>().split_whitespace().map(String::from).collect()
}
fn wer(r: &[String], h: &[String]) -> (usize, usize) {
    let mut d: Vec<usize> = (0..=h.len()).collect();
    for i in 1..=r.len() {
        let mut ant = d[0]; d[0] = i;
        for j in 1..=h.len() {
            let t = d[j];
            d[j] = if r[i-1] == h[j-1] { ant } else { 1 + ant.min(d[j]).min(d[j-1]) };
            ant = t;
        }
    }
    (d[h.len()], r.len())
}

const TERMOS: &[&str] = &["dispneia","taquicardico","taquipneico","estertores","crepitantes","noradrenalina","lactato","piperacilina","tazobactam","hemocultura","peep","gasometria","anion","creatinina","enoxaparina","plaquetopenia","ecocardiograma","pericardico","sistolica","procalcitonina","dipirona","propofol","fentanil","rass","septico","endovenosa"];

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (qual, dir, wav, json, ruido) = (&a[1], &a[2], &a[3], &a[4], &a[5]);
    let threads: i32 = a.get(6).map(|x| x.parse().unwrap()).unwrap_or(2);
    let idioma = a.get(7).cloned().unwrap_or_default();
    let t0 = Instant::now();
    let mut m: Box<dyn Motor> = match qual.as_str() {
        "nemotron" => Box::new(Nemotron::novo(dir, threads, &idioma)),
        _ => Box::new(Whisper::novo(dir, threads, &idioma)),
    };
    let carga = t0.elapsed().as_secs_f64();
    let w = Wave::read(wav).expect("wav");
    assert_eq!(w.sample_rate(), SR);
    let dur = w.num_samples() as f64 / SR as f64;
    let man: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(json).unwrap()).unwrap();
    let frases = man["frases"].as_array().unwrap();

    let (ev, gasto) = rodar(m.as_mut(), w.samples());
    let finais: Vec<&Evento> = ev.iter().filter(|e| e.final_).collect();
    let hip: String = finais.iter().map(|e| e.texto.clone()).collect::<Vec<_>>().join(" ");
    let refe: String = frases.iter().map(|f| f["texto"].as_str().unwrap().to_string()).collect::<Vec<_>>().join(" ");
    let (hn, rn) = (normalizar(&hip), normalizar(&refe));
    let (erros, total) = wer(&rn, &hn);
    let achados = TERMOS.iter().filter(|t| hn.iter().any(|w| w == *t)).count();

    // atrasos por frase
    let mut a1 = vec![]; let mut af = vec![];
    for (i, f) in frases.iter().enumerate() {
        let (ini, fim) = (f["inicio"].as_f64().unwrap(), f["fim"].as_f64().unwrap());
        let prox = frases.get(i + 1).map(|g| g["inicio"].as_f64().unwrap()).unwrap_or(f64::MAX);
        if let Some(e) = ev.iter().find(|e| e.t >= ini + 0.05 && e.t < prox + 5.0) { a1.push(e.t - ini); }
        if let Some(e) = finais.iter().find(|e| e.t >= fim) { af.push(e.t - fim); }
    }
    let med = |v: &mut Vec<f64>| { if v.is_empty() { return f64::NAN; } v.sort_by(|x, y| x.partial_cmp(y).unwrap()); v[v.len() / 2] };
    let p90 = |v: &Vec<f64>| { if v.is_empty() { return f64::NAN; } v[((v.len() as f64 * 0.9) as usize).min(v.len() - 1)] };

    // ruído puro: o que o motor inventa
    let mut m2: Box<dyn Motor> = match qual.as_str() {
        "nemotron" => Box::new(Nemotron::novo(dir, threads, &idioma)),
        _ => Box::new(Whisper::novo(dir, threads, &idioma)),
    };
    let wr = Wave::read(ruido).expect("ruido");
    let (evr, _) = rodar(m2.as_mut(), wr.samples());
    let inventado: Vec<String> = evr.iter().filter(|e| e.final_).map(|e| e.texto.clone()).collect();
    let n_inv: usize = inventado.iter().map(|t| normalizar(t).len()).sum();

    let (mut a1s, mut afs) = (a1.clone(), af.clone());
    let r = serde_json::json!({
        "motor": qual, "threads": threads, "idioma": idioma,
        "carga_s": carga, "audio_s": dur, "processamento_s": gasto, "rtf": gasto / dur,
        "wer": erros as f64 / total as f64, "erros": erros, "palavras_ref": total,
        "termos_medicos": format!("{}/{}", achados, TERMOS.len()),
        "atraso_1a_palavra_mediana_s": med(&mut a1s), "atraso_1a_palavra_p90_s": p90(&a1s),
        "atraso_final_mediana_s": med(&mut afs), "atraso_final_p90_s": p90(&afs),
        "frases_sem_final": frases.len() - af.len(),
        "palavras_inventadas_em_60s_de_ruido": n_inv, "inventado": inventado,
        "transcricao": finais.iter().map(|e| format!("[{:.1}s] {}", e.t, e.texto)).collect::<Vec<_>>(),
    });
    println!("{}", serde_json::to_string_pretty(&r).unwrap());
}
