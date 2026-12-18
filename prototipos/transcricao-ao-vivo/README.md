# Protótipo descartável: transcrição ao vivo do Escuta

Este código só existe para responder uma pergunta e não vai para a branch principal.

**Pergunta:** o Nemotron 3.5 ASR Streaming 0.6B, rodando em Rust e só em CPU, transcreve ao vivo em PT-BR melhor que o Whisper small (o motor do Escuta hoje)? Se sim, ele vira o motor do Escuta.

## Rodar

```bash
./rodar.sh            # baixa ~1,3 GB de modelos dos releases do sherpa-onnx, gera o áudio e roda tudo
```

Precisa de Rust e curl. Se o build reclamar de certificado (rede com proxy), baixe os dois pacotes de biblioteca à mão e aponte `SHERPA_ONNX_ARCHIVE_DIR` e `PIPER_PHONEMIZE_ARCHIVE_DIR` para a pasta.

Para testar com **áudio seu**: grave um WAV 16 kHz mono, escreva um `.json` igual ao `audio/ditado.json` (início, fim e texto de cada frase) e rode
`./target/release/bancada nemotron modelos seu.wav seu.json audio/so-ruido.wav 2 pt-BR`.

## O que tem aqui

- `src/bin/gerar_audio.rs`: ditado clínico sintético (16 frases de evolução de CTI, duas vozes piper pt_BR, pausas de 0,6 a 20 s, ruído de fundo) e 60 s só de ruído.
- `src/bin/bancada.rs`: entrega o áudio em blocos de 560 ms num relógio simulado de tempo real e mede RTF, atraso, WER, termos médicos e palavras inventadas no ruído. Motores: `nemotron` (streaming nativo) e `whisper` (Whisper small + VAD Silero, streaming simulado). Variáveis: `PARCIAIS=0` desliga a prévia do Whisper; `FIM_DE_FALA=0` desliga a detecção de fim de fala do Nemotron.
- `resultados/`: saídas JSON da rodada de 2026-12-18.

Veredito e números: `docs/pesquisa/2026-12-18-transcricao-ao-vivo.md`, seção "Atualização 2026-12-18".
