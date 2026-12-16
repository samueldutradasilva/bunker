//! A CLI conversando com um bunkerd de verdade, por TCP, em loopback.

use bunker::Cliente;
use bunker_core::endereco::EnderecoLocal;

#[tokio::test]
async fn cliente_le_a_versao_de_um_bunkerd_real() {
    // Porta 0: o sistema escolhe uma livre, para os testes não brigarem.
    let listener = bunkerd::escutar(EnderecoLocal::na_porta(0)).await.unwrap();
    let endereco = EnderecoLocal::novo(listener.local_addr().unwrap()).unwrap();
    tokio::spawn(bunkerd::servir(listener));

    let versao = Cliente::new(endereco).versao().await.unwrap();
    assert_eq!(versao.bunkerd, bunkerd::VERSAO);
}

#[tokio::test]
async fn sem_bunkerd_o_erro_explica_o_que_fazer() {
    // Abre e fecha uma porta para ter certeza de que nada escuta nela.
    let porta = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let erro = Cliente::new(EnderecoLocal::na_porta(porta))
        .versao()
        .await
        .unwrap_err();
    assert!(erro.to_string().contains("Ele está rodando?"), "{erro}");
}
