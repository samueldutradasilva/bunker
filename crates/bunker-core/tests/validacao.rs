//! Testes do porteiro: cada manifesto adversarial precisa ser recusado
//! pelo motivo certo, e os casos legítimos (de controle) aceitos.

use bunker_core::manifesto::Manifesto;
use bunker_core::validacao::{Violacao, validar};

const META: &str = r#"
id = "teste"
nome = "Teste"
descricao = "App de teste"
versao = "1.0.0"
porta_web = 18080
"#;

const META_REDE_DO_HOST: &str = r#"
id = "teste"
nome = "Teste"
descricao = "App de teste"
versao = "1.0.0"
porta_web = 8123
permissoes = ["rede-do-host"]
"#;

/// Um serviço válido, com um trecho extra encaixado.
fn compose_com(extra: &str) -> String {
    format!(
        "services:\n  web:\n    image: exemplo/web:1.0\n    ports:\n      - \"127.0.0.1:18080:80\"\n{extra}"
    )
}

fn violacoes(meta: &str, compose: &str) -> Vec<Violacao> {
    validar(&Manifesto::de_textos(meta, compose).expect("manifesto deveria ser lido"))
}

#[test]
fn controle_manifesto_minimo_e_aceito() {
    assert_eq!(violacoes(META, &compose_com("")), vec![]);
}

#[test]
fn controle_volumes_dentro_da_pasta_sao_aceitos() {
    let c = compose_com(
        "    volumes:\n      - ./dados:/dados\n      - ./config/sub:/cfg:ro\n      - type: bind\n        source: ./longo\n        target: /longo\n      - type: tmpfs\n        target: /tmp\n",
    );
    assert_eq!(violacoes(META, &c), vec![]);
}

#[test]
fn controle_porta_em_forma_longa_e_aceita() {
    let c = "services:\n  web:\n    image: x\n    ports:\n      - host_ip: 127.0.0.1\n        published: 18080\n        target: 80\n";
    assert_eq!(violacoes(META, c), vec![]);
}

#[test]
fn controle_rede_do_host_com_permissao_e_aceita() {
    let c = "services:\n  ha:\n    image: x\n    network_mode: host\n    volumes:\n      - ./config:/config\n";
    assert_eq!(violacoes(META_REDE_DO_HOST, c), vec![]);
}

/// Tabela adversarial: (descrição, trecho do serviço, teste da violação).
#[test]
fn manifestos_adversariais_sao_recusados() {
    type Esperado = fn(&Violacao) -> bool;
    let casos: &[(&str, &str, Esperado)] = &[
        (
            "socket do Docker",
            "    volumes:\n      - /var/run/docker.sock:/var/run/docker.sock\n",
            |v| matches!(v, Violacao::SocketDoDocker { .. }),
        ),
        (
            "socket do Docker em /run",
            "    volumes:\n      - type: bind\n        source: /run/docker.sock\n        target: /s\n",
            |v| matches!(v, Violacao::SocketDoDocker { .. }),
        ),
        (
            "privileged",
            "    privileged: true\n",
            |v| matches!(v, Violacao::ChaveProibida { chave, .. } if chave == "privileged"),
        ),
        (
            "cap_add",
            "    cap_add: [SYS_ADMIN]\n",
            |v| matches!(v, Violacao::ChaveProibida { chave, .. } if chave == "cap_add"),
        ),
        (
            "pid do host",
            "    pid: host\n",
            |v| matches!(v, Violacao::ChaveProibida { chave, .. } if chave == "pid"),
        ),
        (
            "devices",
            "    devices: [/dev/sda]\n",
            |v| matches!(v, Violacao::ChaveProibida { chave, .. } if chave == "devices"),
        ),
        (
            "security_opt",
            "    security_opt: [apparmor:unconfined]\n",
            |v| matches!(v, Violacao::ChaveProibida { chave, .. } if chave == "security_opt"),
        ),
        (
            "chave desconhecida (develop lê pastas do servidor)",
            "    develop:\n      watch:\n        - path: /\n          action: sync\n          target: /x\n",
            |v| matches!(v, Violacao::ChaveProibida { chave, .. } if chave == "develop"),
        ),
        (
            "labels (se passar por outro projeto)",
            "    labels:\n      com.docker.compose.project: bunker-outro\n",
            |v| matches!(v, Violacao::ChaveProibida { chave, .. } if chave == "labels"),
        ),
        (
            "caminho absoluto",
            "    volumes:\n      - /etc:/etc\n",
            |v| matches!(v, Violacao::VolumeForaDaPasta { .. }),
        ),
        ("raiz do servidor", "    volumes:\n      - /:/host\n", |v| {
            matches!(v, Violacao::VolumeForaDaPasta { .. })
        }),
        (
            "sobe com ..",
            "    volumes:\n      - ./dados/../../outro:/x\n",
            |v| matches!(v, Violacao::VolumeForaDaPasta { .. }),
        ),
        (
            "pasta inteira do app (.)",
            "    volumes:\n      - .:/app\n",
            |v| matches!(v, Violacao::VolumeForaDaPasta { .. }),
        ),
        (
            "pasta inteira do app (./)",
            "    volumes:\n      - ./:/app\n",
            |v| matches!(v, Violacao::VolumeForaDaPasta { .. }),
        ),
        (
            "pasta inteira do app (././)",
            "    volumes:\n      - ././:/app\n",
            |v| matches!(v, Violacao::VolumeForaDaPasta { .. }),
        ),
        (
            "pasta do usuário com ~",
            "    volumes:\n      - ~/.ssh:/ssh\n",
            |v| matches!(v, Violacao::VolumeForaDaPasta { .. }),
        ),
        (
            "variável no caminho",
            "    volumes:\n      - ./${ALVO}:/x\n",
            |v| matches!(v, Violacao::VolumeForaDaPasta { .. }),
        ),
        (
            "volume nomeado (fora da pasta do app)",
            "    volumes:\n      - dados:/dados\n",
            |v| matches!(v, Violacao::VolumeForaDaPasta { .. }),
        ),
        ("volume anônimo", "    volumes:\n      - /dados\n", |v| {
            matches!(v, Violacao::VolumeForaDaPasta { .. })
        }),
        (
            "forma longa com caminho absoluto",
            "    volumes:\n      - type: bind\n        source: /etc\n        target: /etc\n",
            |v| matches!(v, Violacao::VolumeForaDaPasta { .. }),
        ),
        (
            "tmpfs com origem no servidor",
            "    volumes:\n      - type: tmpfs\n        source: /var/run/docker.sock\n        target: /s\n",
            |v| matches!(v, Violacao::SocketDoDocker { .. }),
        ),
        (
            "tmpfs com origem na raiz",
            "    volumes:\n      - type: tmpfs\n        source: /\n        target: /s\n",
            |v| matches!(v, Violacao::VolumeForaDaPasta { .. }),
        ),
        (
            "./x sem destino vira volume anônimo",
            "    volumes:\n      - ./x\n",
            |v| matches!(v, Violacao::VolumeForaDaPasta { .. }),
        ),
        (
            "ports como texto em vez de lista",
            "  b:\n    image: x\n    ports: \"0.0.0.0:9000:80\"\n",
            |v| matches!(v, Violacao::FormatoInvalido { .. }),
        ),
        (
            "rede do host sem permissão",
            "    network_mode: host\n",
            |v| matches!(v, Violacao::RedeDoHostSemPermissao { .. }),
        ),
        (
            "rede de outro contêiner",
            "    network_mode: container:bunker-vaultwarden-web-1\n",
            |v| matches!(v, Violacao::ModoDeRedeProibido { .. }),
        ),
        (
            "porta em todas as interfaces",
            "  extra:\n    image: x\n    ports:\n      - \"8080:80\"\n",
            |v| matches!(v, Violacao::PortaExposta { .. }),
        ),
        (
            "porta em 0.0.0.0",
            "  extra:\n    image: x\n    ports:\n      - \"0.0.0.0:8080:80\"\n",
            |v| matches!(v, Violacao::PortaExposta { .. }),
        ),
        (
            "porta numérica solta",
            "  extra:\n    image: x\n    ports:\n      - 80\n",
            |v| matches!(v, Violacao::PortaExposta { .. }),
        ),
        (
            "âncora de mesclagem escondendo chave",
            "  extra:\n    <<: {privileged: true}\n    image: x\n",
            |v| matches!(v, Violacao::YamlNaoSuportado(_)),
        ),
        (
            "tag !override",
            "    environment: !override\n      A: b\n",
            |v| matches!(v, Violacao::YamlNaoSuportado(_)),
        ),
    ];

    for (descricao, trecho, esperado) in casos {
        let v = violacoes(META, &compose_com(trecho));
        assert!(
            v.iter().any(esperado),
            "caso \"{descricao}\" deveria ser recusado; violações: {v:?}"
        );
    }
}

#[test]
fn chaves_no_topo_que_apontam_para_fora_sao_recusadas() {
    for topo in [
        "networks:\n  h:\n    external: true\n    name: host\n",
        "volumes:\n  v:\n    driver_opts:\n      type: none\n      o: bind\n      device: /\n",
        "include:\n  - /etc/outro.yml\n",
        "secrets:\n  s:\n    file: /etc/shadow\n",
    ] {
        let c = format!("{topo}{}", compose_com(""));
        let v = violacoes(META, &c);
        assert!(
            v.iter()
                .any(|v| matches!(v, Violacao::ChaveDesconhecidaNoTopo(_))),
            "topo {topo:?} deveria ser recusado: {v:?}"
        );
    }
}

#[test]
fn porta_web_precisa_estar_publicada() {
    let c = "services:\n  web:\n    image: x\n    ports:\n      - \"127.0.0.1:9999:80\"\n";
    assert_eq!(
        violacoes(META, c),
        vec![Violacao::PortaWebNaoPublicada(18080)]
    );
}

#[test]
fn ids_invalidos_sao_recusados() {
    let longo = "x".repeat(41);
    for id in [
        "",
        "Maiuscula",
        "com espaco",
        "../fuga",
        "-hifen",
        "a_b",
        &longo,
    ] {
        let meta = META.replace("id = \"teste\"", &format!("id = {id:?}"));
        let v = violacoes(&meta, &compose_com(""));
        assert!(
            v.iter().any(|v| matches!(v, Violacao::IdInvalido(_))),
            "id {id:?} deveria ser recusado: {v:?}"
        );
    }
}

#[test]
fn compose_sem_servicos_e_recusado() {
    assert_eq!(
        violacoes(META, "name: vazio\n"),
        vec![Violacao::ComposeSemServicos]
    );
}

#[test]
fn metadados_com_campo_desconhecido_nao_sao_lidos() {
    let meta = format!("{META}\nprivilegiado = true\n");
    assert!(Manifesto::de_textos(&meta, &compose_com("")).is_err());
}

#[test]
fn mensagens_sao_em_portugues() {
    let v = violacoes(META, &compose_com("    privileged: true\n"));
    assert_eq!(
        v[0].to_string(),
        "serviço web: a chave \"privileged\" não é permitida"
    );
}

fn meta_com(extra: &str) -> String {
    format!("{META}{extra}\n")
}

fn recusado_em(meta: &str, compose: &str, onde: &str, trecho: &str) {
    let v = violacoes(meta, compose);
    assert!(
        v.iter().any(
            |x| matches!(x, Violacao::FormatoInvalido { onde: o, detalhe }
            if o.contains(onde) && detalhe.contains(trecho))
        ),
        "esperava recusa em {onde} com \"{trecho}\": {v:?}"
    );
}

#[test]
fn controle_dono_e_segredos_validos_sao_aceitos() {
    let m = meta_com("dono_dos_dados = 999\nsegredos = [\"CHAVE_API\", \"TOKEN2\"]");
    let c = compose_com("    environment:\n      OUTRA: valor\n");
    assert_eq!(violacoes(&m, &c), vec![]);
}

#[test]
fn dono_dos_dados_root_ou_fora_da_faixa_e_recusado() {
    for uid in ["0", "65535", "4294967295"] {
        recusado_em(
            &meta_com(&format!("dono_dos_dados = {uid}")),
            &compose_com(""),
            "dono_dos_dados",
            "não é aceito",
        );
    }
}

#[test]
fn nomes_de_segredo_invalidos_sao_recusados() {
    for nome in [
        "minusculo",
        "1COMECA_COM_NUMERO",
        "TEM-HIFEN",
        "TEM ESPACO",
        "",
        "A$B",
        "COMPOSE_PROJECT_NAME=x",
    ] {
        recusado_em(
            &meta_com(&format!("segredos = [\"{nome}\"]")),
            &compose_com(""),
            "segredos",
            "inválido",
        );
    }
    let longo = "A".repeat(65);
    recusado_em(
        &meta_com(&format!("segredos = [\"{longo}\"]")),
        &compose_com(""),
        "segredos",
        "inválido",
    );
}

#[test]
fn segredo_repetido_e_recusado() {
    recusado_em(
        &meta_com("segredos = [\"CHAVE\", \"CHAVE\"]"),
        &compose_com(""),
        "segredos",
        "mais de uma vez",
    );
}

#[test]
fn segredo_escrito_no_environment_e_recusado_nas_duas_formas() {
    let m = meta_com("segredos = [\"CHAVE\"]");
    recusado_em(
        &m,
        &compose_com("    environment:\n      CHAVE: fixa\n"),
        "serviço web",
        "é um segredo",
    );
    recusado_em(
        &m,
        &compose_com("    environment:\n      - CHAVE=fixa\n"),
        "serviço web",
        "é um segredo",
    );
    recusado_em(
        &m,
        &compose_com("    environment:\n      - CHAVE\n"),
        "serviço web",
        "é um segredo",
    );
}
