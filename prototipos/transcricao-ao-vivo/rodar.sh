#!/usr/bin/env bash
# PROTÓTIPO DESCARTÁVEL. Um comando: baixa modelos, gera o áudio de teste, roda os dois motores.
# Uso: ./rodar.sh [pasta-de-modelos]   (padrão: ./modelos)  — precisa de ~1,3 GB livres
set -euo pipefail
cd "$(dirname "$0")"
M="${1:-modelos}"; B=https://github.com/k2-fsa/sherpa-onnx/releases/download
mkdir -p "$M" resultados
baixar() { [ -e "$M/$2" ] || (cd "$M" && curl -fsSL -O "$B/$1/$2.tar.bz2" && tar xjf "$2.tar.bz2" && rm "$2.tar.bz2"); }
baixar asr-models sherpa-onnx-nemotron-3.5-asr-streaming-0.6b-560ms-int8-2026-06-11
baixar asr-models sherpa-onnx-whisper-small
baixar tts-models vits-piper-pt_BR-faber-medium
baixar tts-models vits-piper-pt_BR-edresson-low
[ -e "$M/silero_vad.onnx" ] || curl -fsSL -o "$M/silero_vad.onnx" "$B/asr-models/silero_vad.onnx"
cargo build --release -q
./target/release/gerar_audio "$M" audio
A="audio/ditado.wav audio/ditado.json audio/so-ruido.wav"
FIM_DE_FALA=0 ./target/release/bancada nemotron "$M" $A 2 pt-BR > resultados/nemotron-sem-reset.json 2>/dev/null
./target/release/bancada nemotron "$M" $A 2 pt-BR > resultados/nemotron-pt-BR.json 2>/dev/null
PARCIAIS=0 ./target/release/bancada whisper "$M" $A 2 pt > resultados/whisper-pt-sem-previa.json 2>/dev/null
./target/release/bancada whisper "$M" $A 2 pt > resultados/whisper-pt.json 2>/dev/null
for f in resultados/*.json; do python3 -c "
import json,sys; r=json.load(open('$f'))
print(f\"{'$f':42} rtf={r['rtf']:.2f} wer={r['wer']:.1%} 1a={r['atraso_1a_palavra_mediana_s']:.1f}s final={r['atraso_final_mediana_s']:.1f}s (p90 {r['atraso_final_p90_s']:.1f}s) inventadas={r['palavras_inventadas_em_60s_de_ruido']}\")"; done
