# Aprendizados

## Lista de proibidas deixa passar o que ninguém pensou (2026-12-15)
O validador de manifestos começou recusando chaves perigosas conhecidas. Ao escrever, apareceram `networks` com rede externa `host`, `develop.watch` e `labels`. Trocado por lista de permitidas (decisão 0007). Mesmo assim, o verificador separado achou três formas que passavam: `tmpfs` com `source`, `ports` como texto (ignorado em silêncio) e `./x` sem `:` (vira volume anônimo). Regra: todo campo que o validador não consegue interpretar vira violação, nunca é pulado. Coberto pelos casos na tabela de `crates/bunker-core/tests/validacao.rs`.

## Leitura de arquivos segue links simbólicos (2026-12-15)
`std::fs::read_to_string` e `Path::is_dir` seguem links. O catálogo agora confere `symlink_metadata` antes de ler. A mesma checagem vale para a pasta de dados do app na T03.

## A pasta inteira do app não pode ser montada (2026-12-15)
Com `.:/x`, um app grava um `.env` na pasta do projeto, e o `docker compose` lê esse arquivo na próxima execução (inclusive variáveis `COMPOSE_*`). O validador agora exige subpasta (`./dados`), o compose instalado fica numa pasta separada que só o Bunker escreve (`<raiz>/compose/<id>/`) e toda chamada passa `--env-file` vazio.

## `sudo -i` quebra comandos de várias linhas (2026-12-19)
`sudo -iu usuario bash -c '<várias linhas>'` junta as linhas antes de passar ao shell de login, e um `if` vira erro de sintaxe ("unexpected end of file"). Aconteceu na primeira execução do `scripts/preparar-vm.sh` na VM. Usar `sudo -u usuario -H bash -c '<uma linha>'`.

## Pasta pessoal fechada no Ubuntu recente (2026-12-19)
Na VM, `cd /home/bunker-ci/...` com o usuário do dono deu "Permission denied": a pasta pessoal de cada usuário é fechada para os outros. `sudo cd` não existe; usar `sudo bash -c 'cd ... && ...'`. Também: colar `exit` junto com outros comandos faz o shell que está fechando engolir as linhas seguintes.

## Certificado HTTPS: 5 por nome por semana (2026-12-20)
O Tailscale emite os certificados pelo Let's Encrypt no primeiro acesso HTTPS a cada nome. O Let's Encrypt limita a 5 certificados por nome exato a cada 168 h. O `whoami.tail73b6ba.ts.net` estourou o limite em ~25 min de tentativas pelo celular, sem nenhum certificado guardado em `/var/lib/tailscale/certs/` (causa ainda não explicada). Já o do `escuta`, quando deu certo, ficou guardado (`escuta.tail73b6ba.ts.net.crt` e `.key`): o cache é por nome. Regras: testes automáticos nunca abrem o endereço HTTPS de verdade; no teste manual, abrir uma vez e esperar até 1 min, sem recarregar. O erro aparece em `journalctl -u tailscaled` como `429 ... rateLimited`.

## Service aprovado aparece em CapMap."service-host" (2026-12-20)
Depois da aprovação (manual ou por `autoApprovers`), `tailscale status --json` traz `Self.CapMap."service-host"` = `[{"svc:<nome>": [ipv4, ipv6]}]`; antes, o campo não existe. O `bunkerd` usa isso para o aviso "aguardando o Tailscale". Também é preciso uma regra de acesso com `dst` no Service (`svc:<nome>`) na política.

## Diagnóstico por camadas (2026-12-20)
O "tempo esgotado" no celular tinha uma causa boba: o `docker run` do usuário falhou por falta de permissão (só o `bunker-ci` está no grupo `docker`) e não havia app escutando. Antes de suspeitar da rede, conferir cada camada de dentro para fora: app responde em `127.0.0.1` → `tailscale serve status` → `service-host` → cliente `active` em `tailscale status` → certificado no log.

## Ideia para o marco 2: identidade pelo Tailscale (2026-12-20)
O `tailscale serve` manda ao app os cabeçalhos `Tailscale-User-Login` e `Tailscale-User-Name` de quem acessou. O login da interface do Bunker pode se apoiar nisso. Avaliar na spec do marco 2 (só vale atrás do serve; nunca confiar no cabeçalho vindo de outro caminho).

## Teste falso que finge cobrir o caso (2026-12-20)
Na T07, um teste chamou `falhar_quando` duas vezes achando que eram dois gatilhos; a segunda substituiu a primeira, todos os `up` falharam (inclusive o da volta) e o teste passou mesmo assim. Isso escondeu um defeito real: a mensagem prometia "o app continua na versão anterior" quando a volta também falhava. Agora há `falhar_uma_vez` e um teste para a volta que falha. Regra: todo teste de "volta" afirma que o comando da volta rodou e deu certo, não só o resultado final.

## Mutação que não compila não conta (2026-12-20)
Ao quebrar o código de propósito para ver o teste falhar, uma mutação com chave desbalanceada dá "0 testes vermelhos" porque nada compilou. Conferir que a mutação compila antes de concluir que o teste não morde.

## Aprovação do Tailscale às vezes passa de 10 s (2026-12-20)
Na T07, o `tailscale_real` falhou uma vez porque o `service-host` não apareceu nas 5 tentativas de 2 s, e passou ao rodar de novo. Além do teste instável, há efeito para o dono: o aviso "aguardando o Tailscale" fica gravado no estado mesmo depois de a aprovação chegar. A tratar na T09: rever o aviso a cada `bunker apps` (ler o `service-host` de novo) em vez de só na instalação.

## `Path::starts_with` não protege contra `..` (2026-12-20)
`Path::new("/raiz/apps/../../etc").starts_with("/raiz")` é `true`: a comparação é por componentes de texto, sem resolver `..`. E `Path::components` some com o `.` do meio (`apps/./x` vira `apps/x`). Para apagar com segurança: caminho relativo, só componentes `Normal`, e `symlink_metadata` em cada pasta do caminho. Coberto em `apps/pastas.rs` (testes) e `tests/remover_e_permissoes.rs`.

## Testar só como root esconde permissões (2026-12-20)
Na T09a, os testes passavam aqui (root) e quebravam no CI (usuário comum): instalar o Escuta precisa de `CAP_CHOWN`, que root sempre tem. Um teste até travou, esperando um comando do Docker que nunca vinha. Antes de abrir PR que mexe com dono ou permissão de arquivo, rodar todos os binários de teste como usuário comum:
`cargo test --no-run --message-format=json` lista os executáveis; cada um roda com `setpriv --reuid=65534 --regid=65534 --clear-groups env HOME=/tmp TMPDIR=/tmp <executável>`, a partir da pasta do crate.

## Troca em massa com sed muda constantes de teste (2026-12-20)
O `sed s/escuta/vaultwarden/g` nos testes também reescreveu uma constante que listava dois Services (`svc:vaultwarden` e `svc:escuta`), deixando o mesmo nome duas vezes. Os testes seguiram verdes, então o erro passou. Depois de uma troca em massa, ler o diff procurando constantes e textos com mais de um nome.

## Tailscale tem um operador só (2026-12-20)
`tailscale set --operator=<usuário>` aceita um único usuário. Na VM de testes, ou o runner ou o serviço publica endereços; decisão 0011.

## Aviso do `paste` aceito só na interface (2026-12-23)
O `cargo audit` acusa o `paste` 1.0.15 como sem manutenção (RUSTSEC-2024-0436). Ele vem do Leptos 0.8, roda só durante a compilação e não tem versão corrigida. O CI ignora esse aviso, por número, apenas em `interface/Cargo.lock`; qualquer outro continua barrando. Tirar a exceção quando o Leptos deixar de usá-lo: `cargo tree -i paste`, na pasta `interface`, mostra se ele ainda está lá.

## O alvo WebAssembly tem de ser da mesma versão do Rust (2026-12-23)
Onde `rustup target add wasm32-unknown-unknown` é bloqueado pela rede, o Ubuntu tem `rustc-1.97`, `cargo-1.97` e `libstd-rust-1.97-dev-wasm32`. O Rust do Ubuntu fica em `/usr/lib/rust-1.97/bin`; pôr essa pasta no começo do `PATH` só para compilar a interface.

## O nome do Service no Tailscale vai sem `svc:` (2026-12-24)
No painel, o campo de nome já põe `svc:`. Quem escreve `svc:bunker` cria o `svc:svc-bunker`, e o endereço não existe (`ERR_NAME_NOT_RESOLVED`). Para saber se a máquina foi aprovada, procure o nome dentro de `service-host`: `tailscale status --json | grep -A 3 '"svc:bunker": \['`. O endereço que aparece junto de `"Name": "svc:bunker"` só diz que o Service existe. Se a regra de `autoApprovers` entrou depois da publicação, publique de novo (`tailscale serve clear svc:<nome>` e `serve`).

## Sinal do Leptos avisa até com o mesmo valor (2026-12-24)
`tela.set(Tela::Painel)` a cada 5 s refazia a página inteira e fechava o "Arrumar painel" sozinho. `RwSignal::set` sempre avisa; para reagir só à mudança, leia por um `Memo`. O teste no navegador agora espera 6 s com o painel aberto.

## Teste que cria processo não divide arquivo com teste de socket (2026-12-24)
`religa_sobre_o_resto_antigo…` falhou uma vez no CI: entre criar o processo e trocar de programa, o filho segura cópias dos sockets do pai, então o socket "fechado" ainda atendia. Reproduzido com um laço que cria processos sem parar. O Rust roda os testes de um arquivo no mesmo processo; arquivos separados rodam um de cada vez.

## Fechar o componente mata o que ele guardava (2026-12-24)
Na tela de remover, a caixa fechava (`aberto.set(false)`) e só depois a tarefa lia o `StoredValue` dela. Fechada, o valor já não existe, e o pedido nunca saía. Copie o que a tarefa precisa antes de fechar. O teste no navegador pegou; os testes do servidor não tinham como.

## O libvirt só enxerga um gancho novo depois de reiniciar (2026-12-24)
Pôr um arquivo em `/etc/libvirt/hooks/network.d` com o `libvirtd` já de pé não faz nada, e nada avisa: a rede subiu sem a regra de isolamento. O `preparar-maquinas.sh` reinicia o libvirt quando o gancho muda e, no fim, confere se a tabela existe.

## `HTTPServer` do Python trava numa rede sem DNS (2026-12-24)
Ao abrir a porta, ele pergunta ao DNS o nome do endereço. Num `ip netns` isolado, isso demora mais que o teste, e o caso de controle dizia que a casa era inalcançável. Use `socketserver.ThreadingTCPServer` e espere a porta responder antes de testar.

## Imagens de nuvem não vêm iguais ao sistema instalado

O Debian 13 pronto não traz `console-setup` (o teclado do console não muda) nem a lista `/etc/locale.gen` preenchida (o `locale-gen` termina sem erro e sem gerar nada). O X lê o teclado do udev, e não do arquivo: depois de mudar `/etc/default/keyboard`, rode `udevadm trigger --subsystem-match=input --action=change`. E o libvirt troca as aspas do que guardamos em `<metadata>`: leia aceitando as duas.

## Entrar no console durante a instalação das janelas (2026-12-26)

O dono entrou no texto enquanto o XFCE era instalado. A sessão dele nasceu antes do `dbus-user-session`, e a área de trabalho abriu com "Falha ao executar dbus-launch". A máquina agora reinicia ao terminar, e o teste repete esse caminho.

## Desligar é um pedido, e a área de trabalho pode segurá-lo (2026-12-26)

`virsh shutdown` aperta o botão da máquina e volta na hora com sucesso, mesmo que ela não desligue. Sem aviso, o dono achou que o botão não funcionava. O XFCE ainda toma o botão para si, para perguntar. O Bunker agora conta que pediu e sugere o próximo passo depois de um minuto, e os sistemas que ele prepara obedecem ao botão (`PowerKeyIgnoreInhibited=yes`).
