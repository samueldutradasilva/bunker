//! PROTÓTIPO DESCARTÁVEL. Gera um ditado clínico sintético em PT-BR com duas vozes piper,
//! pausas variadas, um trecho longo só de ruído e ruído de fundo constante.
//! Saída: <dir>/ditado.wav, <dir>/ditado.json (frases com início/fim), <dir>/so-ruido.wav (60 s).
//! Uso: gerar_audio <dir-modelos> <dir-saida>

use sherpa_onnx::{
    GenerationConfig, LinearResampler, OfflineTts, OfflineTtsConfig, OfflineTtsModelConfig,
    OfflineTtsVitsModelConfig,
};

const SR: i32 = 16000;

const FRASES: &[&str] = &[
    "Paciente do sexo masculino, sessenta e oito anos, internado no centro de terapia intensiva por choque séptico de foco pulmonar.",
    "Evolui com piora da dispneia e saturação de oxigênio de oitenta e oito por cento em ar ambiente.",
    "Ao exame, regular estado geral, taquicárdico, taquipneico, com estertores crepitantes em base direita.",
    "Pressão arterial de noventa por cinquenta milímetros de mercúrio, em uso de noradrenalina.",
    "Lactato arterial de quatro vírgula dois, com clearance inferior a dez por cento em seis horas.",
    "Iniciado piperacilina com tazobactam após coleta de duas amostras de hemocultura.",
    "Mantida ventilação mecânica em modo pressão controlada, com PEEP de dez e fração inspirada de quarenta por cento.",
    "Gasometria mostra acidose metabólica com ânion gap aumentado.",
    "Creatinina subiu de um vírgula um para dois vírgula quatro, configurando lesão renal aguda.",
    "Débito urinário de zero vírgula três mililitros por quilo por hora nas últimas doze horas.",
    "Suspensa a enoxaparina profilática pela plaquetopenia de quarenta e cinco mil.",
    "Ecocardiograma à beira do leito sem derrame pericárdico, com função sistólica preservada.",
    "Solicito tomografia de tórax e nova dosagem de procalcitonina amanhã cedo.",
    "Família orientada sobre a gravidade do quadro e o prognóstico reservado.",
    "Prescrevo dipirona um grama endovenosa de seis em seis horas se dor ou febre.",
    "Manter cabeceira elevada a trinta graus e sedação com propofol e fentanil, alvo RASS menos dois.",
];

fn tts(dir: &str, voz: &str) -> OfflineTts {
    let cfg = OfflineTtsConfig {
        model: OfflineTtsModelConfig {
            vits: OfflineTtsVitsModelConfig {
                model: Some(format!("{dir}/vits-piper-{voz}/{voz}.onnx")),
                tokens: Some(format!("{dir}/vits-piper-{voz}/tokens.txt")),
                noise_scale: 0.667,
                noise_scale_w: 0.8,
                length_scale: 1.0,
                ..Default::default()
            },
            num_threads: 2,
            ..Default::default()
        },
        ..Default::default()
    };
    OfflineTts::create(&cfg).expect("tts")
}

fn falar(t: &OfflineTts, texto: &str) -> Vec<f32> {
    let lang = { let l = t.lang(); if l.is_empty() { "pt-br".to_string() } else { l } };
    let ph = piper_phonemize::phonemize(texto, &lang).expect("phonemize");
    let mut cps = Vec::new();
    for i in 0..ph.num_sentences() {
        cps.push(ph.get_phonemes(i).unwrap_or_default().into_iter().map(|c| c as i32).collect::<Vec<i32>>());
    }
    let g = GenerationConfig { sid: 0, speed: 1.0, phoneme_codepoints: Some(cps), ..Default::default() };
    let audio = t.generate_with_config("", &g, None::<fn(&[f32], f32) -> bool>).expect("gerar");
    let r = LinearResampler::create(audio.sample_rate(), SR).expect("resampler");
    r.resample(audio.samples(), true)
}

// ruído pseudoaleatório simples (xorshift), filtrado para soar como ar-condicionado
struct Ruido { s: u64, y: f32 }
impl Ruido {
    fn prox(&mut self, amp: f32) -> f32 {
        self.s ^= self.s << 13; self.s ^= self.s >> 7; self.s ^= self.s << 17;
        let x = (self.s as f64 / u64::MAX as f64) as f32 * 2.0 - 1.0;
        self.y = 0.97 * self.y + 0.03 * x;
        (self.y * 6.0 + x * 0.15) * amp
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (dir, saida) = (&a[1], &a[2]);
    std::fs::create_dir_all(saida).unwrap();
    let vozes = [tts(dir, "pt_BR-faber-medium"), tts(dir, "pt_BR-edresson-low")];

    let mut audio: Vec<f32> = vec![0.0; SR as usize]; // 1 s inicial
    let mut frases = Vec::new();
    let pausas = [0.8f32, 1.5, 0.6, 2.0, 1.0];
    for (i, f) in FRASES.iter().enumerate() {
        let fala = falar(&vozes[i % 2], f);
        let ini = audio.len() as f64 / SR as f64;
        audio.extend(fala.iter().map(|x| x * 0.8));
        let fim = audio.len() as f64 / SR as f64;
        frases.push(serde_json::json!({"inicio": ini, "fim": fim, "texto": f, "voz": i % 2}));
        // depois da 8ª frase, 20 s de silêncio (pausa longa de quem dita)
        let p = if i == 7 { 20.0 } else { pausas[i % pausas.len()] };
        audio.extend(std::iter::repeat(0.0).take((p * SR as f32) as usize));
    }
    let mut r = Ruido { s: 0x9E3779B97F4A7C15, y: 0.0 };
    for x in audio.iter_mut() { *x += r.prox(0.004); }
    sherpa_onnx::write(&format!("{saida}/ditado.wav"), &audio, SR);
    let dur = audio.len() as f64 / SR as f64;
    let m = serde_json::json!({"duracao": dur, "frases": frases});
    std::fs::write(format!("{saida}/ditado.json"), serde_json::to_string_pretty(&m).unwrap()).unwrap();

    let so: Vec<f32> = (0..60 * SR).map(|_| r.prox(0.004)).collect();
    sherpa_onnx::write(&format!("{saida}/so-ruido.wav"), &so, SR);
    println!("ditado: {:.1} s, {} frases; so-ruido: 60 s", dur, FRASES.len());
}
