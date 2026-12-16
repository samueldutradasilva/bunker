//! Carregamento do catálogo a partir de pastas reais no disco.

use bunker_core::catalogo::Catalogo;
use std::fs;
use std::path::Path;

fn app(raiz: &Path, pasta: &str, meta: &str, compose: &str) {
    let dir = raiz.join(pasta);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("bunker.toml"), meta).unwrap();
    fs::write(dir.join("docker-compose.yml"), compose).unwrap();
}

fn meta(id: &str) -> String {
    format!("id = \"{id}\"\nnome = \"N\"\ndescricao = \"D\"\nversao = \"1\"\nporta_web = 18080\n")
}

const COMPOSE_OK: &str =
    "services:\n  web:\n    image: x\n    ports:\n      - \"127.0.0.1:18080:80\"\n";

#[test]
fn o_catalogo_do_repositorio_carrega_os_tres_apps_sem_recusas() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalogo");
    let (catalogo, recusados) = Catalogo::carregar(&raiz).unwrap();
    assert_eq!(recusados, vec![]);
    let ids: Vec<_> = catalogo.apps().map(|m| m.metadados.id.as_str()).collect();
    assert_eq!(ids, ["escuta", "home-assistant", "vaultwarden"]);
}

#[test]
fn manifesto_ruim_fica_de_fora_e_os_bons_continuam() {
    let raiz = tempfile::tempdir().unwrap();
    app(raiz.path(), "bom", &meta("bom"), COMPOSE_OK);
    app(
        raiz.path(),
        "ruim",
        &meta("ruim"),
        &COMPOSE_OK.replace("image: x", "image: x\n    privileged: true"),
    );
    app(raiz.path(), "quebrado", "isso não é toml", COMPOSE_OK);

    let (catalogo, recusados) = Catalogo::carregar(raiz.path()).unwrap();
    assert_eq!(catalogo.apps().count(), 1);
    assert!(catalogo.obter("bom").is_some());
    let pastas: Vec<_> = recusados
        .iter()
        .map(|r| r.pasta.file_name().unwrap().to_str().unwrap())
        .collect();
    assert_eq!(pastas, ["quebrado", "ruim"]);
    assert!(recusados[1].motivos[0].contains("privileged"));
}

#[test]
fn pasta_com_nome_diferente_do_id_e_recusada() {
    let raiz = tempfile::tempdir().unwrap();
    app(raiz.path(), "outro-nome", &meta("bom"), COMPOSE_OK);
    let (catalogo, recusados) = Catalogo::carregar(raiz.path()).unwrap();
    assert_eq!(catalogo.apps().count(), 0);
    assert!(recusados[0].motivos[0].contains("mesmo nome"));
}

#[test]
fn pasta_do_catalogo_inexistente_e_erro_claro() {
    let erro = Catalogo::carregar(Path::new("/nao/existe")).unwrap_err();
    assert!(erro.to_string().contains("não consegui abrir o catálogo"));
}
