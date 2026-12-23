# 0014: A interface é montada com `wasm-bindgen`, sem o Trunk

- Status: proposta (vira aceita com o merge do PR)
- Data: 2026-12-23
- Decidido por: agente
- Substitui: a parte da [0002](0002-interface-leptos-csr.md) que cita o Trunk. Leptos em modo CSR continua

## Contexto
O Trunk põe na página um script embutido. A interface controla o servidor, e a política de conteúdo dela proíbe script embutido.

## Decisão
Um script de shell (`scripts/compilar-interface.sh`) chama o `cargo` e o `wasm-bindgen`, copia três arquivos estáticos e recusa resultado acima de 300 KB comprimido.

## Alternativas rejeitadas
- **Trunk com o script liberado por hash:** o hash muda a cada compilação, e o `bunkerd` teria de lê-lo do HTML.
- **Permitir script embutido:** anula a proteção contra texto de app que vire código na página.

## Consequências
- Medido nesta fatia: 89 KB comprimida.
- Não há recarga automática ao editar. Se fizer falta, o Trunk pode voltar só no desenvolvimento.
- A versão do `wasm-bindgen` está em três lugares (Cargo.toml, script e CI). Diferença entre eles faz a compilação falhar.
