# Captação e transcrição de áudio ao vivo para o Escuta

- Data: 2026-12-18
- Pergunta: Qual motor usar para transcrever ao vivo no Escuta: manter o Whisper que já está em produção (imagem `escuta:0.1.0`, modelo `small`) ou trocar por um modelo nativo de streaming, de preferência em Rust, rodando no Bunker sem GPU e sem o áudio sair do servidor?
- Alimenta: nenhuma decisão ainda (proposta: decisão 0008, "motor de transcrição do Escuta", depois do protótipo abaixo)

## Resumo

**Manter o Escuta como está em produção agora, e testar um backend em Rust com Nemotron 3.5 ASR Streaming antes de decidir migrar.** Nada justifica reescrever às cegas, mas o Whisper deixou de ser a melhor opção para *ao vivo*.

1. **O que a Anthropic usa não é uma opção para o Escuta.** O ditado do Claude Code manda o áudio para os servidores da Anthropic, só funciona com login do claude.ai, não tem API pública e fica desligado em organizações com HIPAA ativado. A Anthropic não diz publicamente qual modelo faz o STT. A lista de subprocessadores dela inclui a ElevenLabs, que entrou em 2025 para a voz falada (TTS); não encontrei confirmação de que a ElevenLabs também faça o reconhecimento.
2. **Whisper não foi feito para streaming.** Ele recebe janelas de 30 s; o "ao vivo" é simulado cortando o áudio em pedaços, o que custa latência e traz o defeito mais conhecido dele: inventar ou repetir frases em silêncio. Dá para conviver com VAD e `condition_on_previous_text=False`, mas é remendo.
3. **O melhor candidato hoje para CPU, PT-BR e Rust é o Nemotron 3.5 ASR Streaming 0.6B** (NVIDIA, junho/2026): streaming nativo com cache, 0,56 s de atraso, 40 idiomas com pt-BR marcado como "pronto para transcrição", pontuação e maiúsculas, versão ONNX int4 publicada, e a crate `parakeet-rs` já carrega a variante multilíngue. Tem o mesmo tamanho do Whisper small-medium, cabe em CPU.
4. **Voxtral Realtime (Mistral)** tem a melhor qualidade aberta em streaming e licença Apache-2.0, mas são 4B parâmetros: precisa de GPU para ficar em tempo real. Fica para quando o Bunker tiver GPU (fora da V1).
5. **APIs de nuvem** (Deepgram, ElevenLabs, Mistral) são baratas e melhores em latência, mas quebram a promessa do Escuta ("nenhum áudio sai do servidor") e, para áudio clínico, criam questão de LGPD. Só como plano B opcional, nunca padrão.

Confiança: **alta** para descartar a solução da Anthropic e Kyutai; **média** para preferir Nemotron a Whisper em PT-BR (os números de PT-BR vêm de benchmarks de terceiros e do FLEURS, não do seu áudio nem de vocabulário médico). O protótipo resolve isso.

## Alternativas

| | A. Manter Whisper (atual) | B. Nemotron 3.5 Streaming via `parakeet-rs` | C. Voxtral Realtime local | D. API de nuvem (Deepgram/ElevenLabs/Mistral) | E. Ditado da Anthropic |
|---|---|---|---|---|---|
| Faz bem | Já em produção; PT-BR bom; ecossistema enorme; em Rust via `whisper-rs` ou `whisper-cpp-plus` | Streaming nativo (sem janelas sobrepostas), 0,56 s, pt-BR, ONNX int4, crate Rust pronta, roda em CPU | Qualidade de modelo offline com <0,5 s de atraso; Apache-2.0; existe implementação em Rust puro (Burn) | ~150 ms de latência, melhor precisão, zero manutenção de modelo | Afinado para vocabulário técnico, integrado ao Claude Code |
| Falha em | Alucinação e repetição em silêncio; streaming é simulado; latência alta em CPU com modelos maiores | Modelo novo (jun/2026), pouca estrada; PT-BR medido só por terceiros; ONNX Runtime traz dependência nativa C++ | 4B: lento em CPU (relato de não ser tempo real nem num M4 Max na versão Rust de lançamento); versão 3 (53 idiomas) é só API | Áudio sai do servidor; custo recorrente; depende de internet | Sem API; áudio vai à Anthropic; não disponível com HIPAA; não serve a app próprio |
| Licença / manutenção | MIT (modelo e whisper.cpp); `whisper-rs` Unlicense, 0.16 | Modelo OpenMDW-1.1; `parakeet-rs` MIT/Apache, 0.3.7, ativo | Apache-2.0; `voxtral-mini-realtime-rs` projeto de uma pessoa | Comercial | Fechado |

## Detalhes por alternativa

### E. O que a Anthropic usa

- Claude Code `/voice`: o áudio vai em streaming para os servidores da Anthropic, a transcrição aparece enquanto você fala, e não roda localmente. Exige conta claude.ai; não funciona com chave de API, Bedrock, Vertex ou Foundry. 20 idiomas, incluindo `pt`. Dicas de reconhecimento: nome do projeto e da branch são enviados automaticamente. Limites: para sozinho após 60 s sem palavras ou 10 min no total (modo tap). Fonte: docs oficiais.
- As páginas traduzidas da mesma doc (zh-TW, ko) listam como requisito "organização sem HIPAA ativado". Ou seja, a própria Anthropic não oferece esse STT para dado de saúde regulado.
- Modo de voz do app (conversa falada): a fala do Claude vem da ElevenLabs (subprocessador adicionado no lançamento, maio/2025). Quem faz o reconhecimento não é divulgado. **Não encontrado** em fonte primária.
- Conclusão: é um serviço fechado do produto Claude, não um componente que o Escuta possa usar ou copiar.

### A. Whisper (o que está em produção)

- O que sei do Escuta: imagem `ghcr.io/samueldutradasilva/escuta:0.1.0`, `ESCUTA_MODELO=small`, porta 8080, rota `/saude`, microfone no navegador (por isso o HTTPS por app no Bunker). **Não consegui ler o código**: ele está só no PC (a pasta `Craft Anything/github-com/app`; o repositório `app` no GitHub é outro projeto) e o PC estava desconectado. Linguagem e biblioteca do Whisper usadas no Escuta: não confirmadas.
- Problema de fundo: Whisper foi treinado em legendas; em silêncio, ruído ou pausa longa ele gera texto que ninguém disse ("obrigado por assistir") ou repete a última frase em laço. Relatos em whisper.cpp #1490, #1538, openai/whisper #679, e uma ferramenta Rust (`whisrs`) tem um teste de reprodução só para isso (issue #55). Mitigações conhecidas: VAD (Silero) antes do modelo, `condition_on_previous_text=False`, temperatura 0.
- Em Rust: `whisper-rs` 0.16 (bindings do whisper.cpp, agora no Codeberg) e `whisper-cpp-plus` 0.1.5 (MIT), que já traz streaming de PCM com VAD Silero, mas fixado num fork do whisper.cpp 1.8.3 mantido por terceiros.

### B. Nemotron 3.5 ASR Streaming 0.6B (recomendado para protótipo)

- Lançado no Hugging Face em 04/06/2026. Arquitetura FastConformer-RNNT com cache: não recalcula janelas sobrepostas como o Whisper "picotado".
- Idiomas: pt-BR e pt-PT na faixa "transcription-ready" (19 locales); 40 no total.
- Versão ONNX int4 oficial no `onnx-community`, com 0,56 s de latência.
- WER no FLEURS pt_br: cerca de 6,1–6,4 % conforme o tamanho do bloco, em benchmark de terceiros (porta CoreML da FluidInference). Ponto de comparação: não medi Whisper small no mesmo conjunto; isso entra no protótipo.
- Rust: `parakeet-rs` (altunenes) tem `Nemotron` com detecção automática da variante multilíngue 3.5, escolha de idioma, blocos de 560 ms, e também diarização (Sortformer) e Parakeet TDT offline. Usa ONNX Runtime via `ort`, com CPU por padrão e CUDA opcional. Há ainda `speechcore` (MIT/Apache) que junta VAD, captura e vários backends (Nemotron, Parakeet, Moonshine, whisper.cpp) atrás de uma interface só.
- Licença do modelo: OpenMDW-1.1 (ver Lacunas).

### C. Voxtral Realtime

- 4B parâmetros, Apache-2.0, atraso configurável de 240 ms a 2,4 s; a 480 ms empata com Whisper offline e com ElevenLabs Scribe v2 Realtime no FLEURS. 13 idiomas na versão aberta 2602.
- A Mistral já depreciou essa versão em favor do "Voxtral Mini Transcribe Realtime 3" (40+ idiomas), que aparece como modelo de API em pré-visualização. Não encontrei pesos abertos da versão 3.
- Rust: `voxtral-mini-realtime-rs` (Burn, wgpu, também no navegador via WASM/WebGPU, Q4 de 2,5 GB). Há também `voxtral.c` (antirez) em C puro para CPU.
- Para o Bunker V1 (sem GPU, Xeon), 4B em tempo real em CPU é arriscado. Reavaliar quando houver GPU.

### Descartadas

- **Kyutai STT**: servidor de produção em Rust (`moshi-server`) e ótima latência, mas os modelos são só inglês/francês. Sem português.
- **sherpa-onnx streaming Zipformer**: crate Rust oficial (1.13.1), muito leve, mas os modelos de streaming publicados não incluem português. Continua útil como runtime alternativo.
- **Parakeet TDT 0.6B v3**: bom e com pt, mas é offline (não streaming) e treinado com português europeu; a própria NVIDIA atribui parte do erro em pt-BR a isso.

### D. APIs de nuvem (referência de preço e latência)

- Deepgram Nova-3: modelo de português atualizado em maio/2026 com `pt-BR`; streaming monolíngue por volta de US$ 0,0077/min.
- ElevenLabs Scribe v2 Realtime: ~150 ms, 90+ idiomas; US$ 0,39/h no Vercel AI Gateway. A empresa já anuncia o Scribe v3 Live.
- Mistral Voxtral Realtime via API: US$ 0,006/min.
- Para 1 h/dia de uso, qualquer uma fica entre US$ 7 e 14 por mês. O custo não é o problema; a privacidade é.

## Captação (vale para qualquer motor)

- Navegador: `getUserMedia` + AudioWorklet, reamostrar para 16 kHz mono, mandar PCM por WebSocket. Exige contexto seguro (HTTPS), que o Bunker já garante pelo Tailscale (decisão 0006).
- Servidor: VAD Silero antes do modelo em qualquer caso. Para Whisper é obrigatório contra alucinação; para Nemotron economiza CPU.
- Interface: mostrar texto parcial (cinza) e final (preto), como o Claude Code faz.

## O que copiar e o que evitar

- Copiar do Claude Code: dicas de vocabulário automáticas (lá, nome do projeto; aqui, uma lista de termos médicos e nomes de medicamentos) e paradas automáticas por silêncio e por tempo máximo.
- Copiar do `speechcore`: um trait `Transcritor` com backends trocáveis. Assim o Escuta pode ter Whisper e Nemotron lado a lado e trocar por configuração (`ESCUTA_MOTOR`).
- Evitar: Whisper sem VAD em streaming (vira teste: 60 s de silêncio não pode gerar nenhuma palavra). Evitar depender de fork de terceiro fixado em versão antiga (caso do `whisper-cpp-plus`).
- Evitar: API de nuvem ligada por padrão. Se existir, desligada, com aviso claro de que o áudio sai do servidor.

## Lacunas

- **Código do Escuta não lido** (PC offline). Falta saber linguagem, biblioteca, como faz o streaming hoje e se a imagem 0.1.0 já está publicada. Resolve: abrir a pasta do Escuta com o app desktop conectado ou subir o código para o GitHub.
- **WER em PT-BR médico**: nenhum benchmark público cobre. Resolve: o protótipo abaixo, com 10–20 min de áudio seu (ditado de evolução, prescrição) e transcrição de referência.
- **Desempenho em CPU do Xeon/VM**: números publicados são de Apple Silicon ou GPU. Resolve: medir RTF na `ubuntu-server`.
- **Licença OpenMDW-1.1**: não li o texto; parece permissiva, mas conferir antes de distribuir o modelo junto com a imagem.
- **Provedor de STT da Anthropic**: não divulgado.

## Próximo passo proposto

Protótipo descartável (skill `prototipo`), fora do código do Escuta:
1. CLI em Rust com `parakeet-rs` + Nemotron 3.5 int8/int4 e `whisper-rs` + Whisper small, lendo o mesmo WAV em blocos de 560 ms.
2. Medir na VM `ubuntu-server`: RTF, atraso até a palavra aparecer, WER contra a referência, palavras inventadas em trechos de silêncio.
3. Se o Nemotron ganhar em latência e não perder em erro, abrir a decisão 0008 e migrar o backend do Escuta atrás do trait, mantendo Whisper como opção.

## Atualização 2026-12-18: protótipo

Protótipo na branch `prototipo/transcricao-ao-vivo`, pasta `prototipos/transcricao-ao-vivo` (um comando: `./rodar.sh`).

**Pergunta:** o Nemotron 3.5 Streaming, em Rust e só em CPU, transcreve ao vivo em PT-BR melhor que o Whisper small? **Resposta: sim, com folga em atraso e com vantagem em erro.** Confiança média, porque o áudio é sintético.

Como foi medido: os dois motores rodam pelo `sherpa-onnx` 2.0.4 (crate Rust oficial, modelos int8 dos releases do projeto no GitHub), na mesma máquina, um Xeon virtual com 2 núcleos e sem GPU, parecido com a VM `ubuntu-server`. O áudio entra em blocos de 560 ms num relógio de tempo real: se o motor demora mais que o áudio, o texto atrasa. Áudio de teste: 128 s de ditado clínico (16 frases de evolução de CTI, com nomes de medicamentos, doses e siglas) gerado com duas vozes piper pt_BR, pausas de 0,6 a 20 s e ruído de fundo, mais 60 s só de ruído.

| Motor | RTF (2 núcleos) | WER | 1ª palavra (mediana / p90) | Texto final após a frase (mediana / p90) | Palavras inventadas em 60 s de ruído |
|---|---|---|---|---|---|
| Nemotron 3.5, pt-BR | 0,29 | 22,2 % | 0,9 s / 1,6 s | 1,7 s / 1,9 s | 0 |
| Nemotron 3.5, 1 núcleo | 0,37 | 22,2 % | 1,0 s / 1,7 s | 1,7 s / 2,0 s | 0 |
| Nemotron 3.5, idioma automático | 0,28 | 24,0 % | 0,9 s / 1,6 s | 1,7 s / 7,3 s | 0 |
| Whisper small + VAD, só texto final | 0,32 | 36,2 % | 3,6 s / 10,9 s | 4,4 s / 14,1 s | 0 |
| Whisper small + VAD, com prévia a cada 1,1 s | **2,07** (não acompanha) | 36,2 % | 1,3 s / 5,1 s | 21,0 s / 40,5 s | 0 |

O que os números dizem:

1. **Atraso:** o Nemotron entrega o texto final 1,7 s depois do fim da frase, de forma estável. O Whisper paga o custo de uma janela de 30 s a cada decodificação: sem prévia ele fica em 4,4 s (p90 de 14 s), e com prévia na tela ele passa a gastar o dobro do tempo do áudio e vai acumulando atraso (40 s no p90). Com mais núcleos o Whisper melhora, mas o Nemotron sobra até com 1 núcleo (RTF 0,37).
2. **Erro:** 22 % contra 36 %. Os dois erram nomes de medicamentos nesse áudio sintético ("noradrenalina", "enoxaparina", "fentanil"), e os dois acertam 8 dos 26 termos médicos da lista. O Whisper perdeu uma frase inteira ("Pressão arterial de noventa por cinquenta…") e juntou outras. O WER absoluto vale pouco aqui (vozes sintéticas, uma delas sem o til nasal); o que importa é a diferença.
3. **Alucinação:** nenhum dos dois inventou texto em 60 s de ruído. Com VAD na frente, o Whisper fica limpo nesse teste.
4. **Idioma:** forçar `pt-BR` é melhor que o automático (no automático o erro subiu para 24 % e o p90 do texto final foi a 7,3 s).
5. **Memória:** cerca de 1,6 GB de pico em cada rodada, com duas instâncias do motor carregadas ao mesmo tempo. Um Escuta com um motor deve ficar abaixo disso (não medido isolado).

Armadilha encontrada (vira requisito): com detecção de fim de fala e `reset` do fluxo, o Nemotron **perdeu a primeira palavra** de várias frases ("Pressão", "Iniciado", "Mantida", "Família") quando a pausa era curta. Sem o `reset` as palavras voltam (WER 23,5 %, quase igual). Isso é integração, não modelo. O Escuta deve separar as frases pelo resultado (`is_final`/fim de fala) **sem descartar o áudio já recebido**, e precisa de um teste com pausa de 0,6 s entre frases que prove que a primeira palavra da frase seguinte aparece.

Detalhe de configuração do Whisper no sherpa: o padrão limita a 6 tokens por segundo e corta o texto em português; o protótipo usa `max_tokens_per_second=20`.

**Veredito:** usar o Nemotron 3.5 ASR Streaming 0.6B (int8, idioma `pt-BR`, blocos de 560 ms) via `sherpa-onnx` como motor do Escuta, com o Whisper mantido atrás da mesma interface até a troca ser validada com áudio real. Antes de abrir a decisão 0008 falta uma rodada com **10–20 min de ditado gravado por você** (com a referência digitada), porque voz sintética não substitui sotaque, ruído de UTI e velocidade de fala real.

Lacuna nova: o código do Escuta segue sem leitura. A migração depende de saber como ele captura e envia o áudio hoje.

## Fontes

- https://code.claude.com/docs/en/voice-dictation (consultado em 2026-12-18)
- https://code.claude.com/docs/zh-TW/voice-dictation.md (requisito sem HIPAA; consultado em 2026-12-18)
- https://the-decoder.com/anthropics-claude-uses-elevenlabs-technology-for-speech-features-rather-than-an-in-house-model/ (consultado em 2026-12-18)
- https://companyscope.io/vendors/anthropic (lista de subprocessadores, verificada por terceiro em 2026-10-04)
- https://huggingface.co/nvidia/nemotron-3.5-asr-streaming-0.6b (consultado em 2026-12-18)
- https://huggingface.co/onnx-community/nemotron-3.5-asr-streaming-0.6b-onnx-int4 (consultado em 2026-12-18)
- https://huggingface.co/FluidInference/Nemotron-3.5-ASR-Streaming-Multilingual-0.6b-CoreML (WER pt_br, terceiro; consultado em 2026-12-18)
- https://docs.rs/crate/parakeet-rs (0.3.7; consultado em 2026-12-18)
- https://docs.rs/crate/speechcore/0.1.1 (consultado em 2026-12-18)
- https://docs.rs/crate/whisper-rs/latest (0.16.0; consultado em 2026-12-18)
- https://docs.rs/crate/whisper-cpp-plus/latest (0.1.5; consultado em 2026-12-18)
- https://github.com/ggml-org/whisper.cpp/discussions/1490 e /1538; https://github.com/openai/whisper/discussions/679 (alucinação; consultados em 2026-12-18)
- https://arxiv.org/abs/2602.11298 e https://huggingface.co/mistralai/voxtral-mini-4b-realtime-2602 (consultados em 2026-12-18)
- https://docs.mistral.ai/models/voxtral-mini-transcribe-realtime (depreciação; consultado em 2026-12-18)
- https://github.com/TrevorS/voxtral-mini-realtime-rs (consultado em 2026-12-18)
- https://kyutai.org/stt e https://github.com/kyutai-labs/delayed-streams-modeling (consultados em 2026-12-18)
- https://docs.rs/sherpa-onnx (1.13.1; consultado em 2026-12-18)
- https://build.nvidia.com/nvidia/parakeet-tdt-0_6b/modelcard (consultado em 2026-12-18)
- https://developers.deepgram.com/changelogs/voice-agent-changelog (Nova-3 pt-BR; consultado em 2026-12-18)
- https://smallest.ai/blog/deepgram-pricing-plans-cost-what-you-get-in-2026 (preço Deepgram, terceiro; consultado em 2026-12-18)
- https://elevenlabs.io/blog/introducing-scribe-v2-realtime e https://vercel.com/ai-gateway/models/scribe-v2-realtime (consultados em 2026-12-18)
- https://mistral.ai/news/voxtral-transcribe-2 (consultado em 2026-12-18)
