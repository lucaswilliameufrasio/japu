# Contribuindo com o Japu

Obrigado pelo interesse em contribuir. O Japu é uma ferramenta local de linha
de comando: a saída em texto precisa continuar curta, legível e útil para
pessoas e agentes, e o isolamento precisa continuar intacto.

## Antes de abrir uma mudança

- Descreva o problema ou a proposta com um exemplo mínimo reproduzível, usando
  apenas dados fictícios e URLs locais.
- Não inclua segredos, tokens, cookies, conteúdo de `.env*` ou dados pessoais em
  issues, testes, exemplos, capturas ou commits.
- Mantenha o escopo do projeto: HTTP apenas em `localhost` ou `127.0.0.1`, sem
  query, fragmento ou credenciais, e cada execução em uma sessão isolada pelo
  Bubblewrap no Linux ou pelo Seatbelt no macOS.
- Mudanças que enfraqueçam o isolamento, a sanitização dos diagnósticos ou as
  restrições de rede precisam de justificativa explícita.

## Desenvolvimento

Os requisitos de instalação e os comandos de construção estão no
[README](README.md). Use Rust 1.88 ou mais recente, com Cargo, e mantenha o
estilo e as convenções do código existente.

Antes de enviar uma contribuição, valide localmente na raiz do repositório:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
cargo test --locked
python3 tests/firefox.py
python3 tests/firefox.py brave
python3 tests/firefox.py chromium
```

Rode o teste de integração de cada navegador disponível no seu ambiente. Se
algum não puder ser executado, informe qual ficou de fora e o motivo. Relate o
commit testado e a evidência local observada.

## Testes, exemplos e diagnóstico

- Use apenas dados fictícios, como `Ana`, e servidores locais em `127.0.0.1` ou
  `localhost`.
- Novos comportamentos devem vir acompanhados de testes em `tests/firefox.py`,
  em testes do próprio módulo Rust ou em exemplos locais, conforme o caso.
- Erros e diagnósticos não devem expor URLs, cabeçalhos, mensagens brutas do
  navegador, nomes acessíveis sensíveis ou variáveis do ambiente.
- Preserve os códigos de saída documentados: `0` para sucesso, `1` para
  `FAIL` em `verify`/`run` e `2` para erro do Japu.
- Ao alterar o exemplo `examples/formulario`, mantenha a jornada descrita em
  `docs/primeiros-passos.md` funcionando.
- Ao alterar o formato ou o volume da saída, rode o benchmark em `benchmarks/`
  e registre os novos números; veja [benchmarks/README.md](benchmarks/README.md).

## Enviando contribuições

- Prefira mudanças pequenas e focadas, com um problema por contribuição.
- Descreva o que mudou, os comandos executados, os resultados e as limitações
  conhecidas.
- Ao contribuir, você concorda que suas contribuições são licenciadas sob a
  licença MIT do projeto (veja [LICENSE](LICENSE)).
