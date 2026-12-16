//! O executor real passa os argumentos direto ao programa, sem shell.

use bunkerd::apps::executor::{Comando, Executor, ExecutorReal};

#[tokio::test]
async fn argumentos_com_caracteres_de_shell_chegam_como_texto() {
    let perigoso = "a; echo invadido $(id) `id` | cat > /tmp/x";
    let saida = ExecutorReal
        .executar(Comando {
            programa: "printf".into(),
            args: vec!["%s".into(), perigoso.into()],
        })
        .await
        .unwrap();
    assert!(saida.sucesso);
    assert_eq!(saida.stdout, perigoso);
}

#[tokio::test]
async fn programa_inexistente_vira_erro_e_nao_panico() {
    let r = ExecutorReal
        .executar(Comando {
            programa: "programa-que-nao-existe-bunker".into(),
            args: vec![],
        })
        .await;
    assert!(r.is_err());
}

#[tokio::test]
async fn codigo_de_saida_diferente_de_zero_e_falha() {
    let saida = ExecutorReal
        .executar(Comando {
            programa: "false".into(),
            args: vec![],
        })
        .await
        .unwrap();
    assert!(!saida.sucesso);
}
