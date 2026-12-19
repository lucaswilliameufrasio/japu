# Japu

Validação pontual de páginas locais no Firefox instalado. O Japu usa o
[agent-browser](https://agent-browser.dev/engines/firefox) via WebDriver BiDi
para evitar manter um driver próprio. A CLI gera texto, sem extensão ou prints.

## Executar no Linux x86-64 GNU

Para instalar em `~/.local/bin`, execute `bash ~/projects/machine-config/scripts/install-japu.sh`.
O instalador usa `~/projects/japu` (ou o diretório passado como argumento),
confere o hash do motor e registra a skill nos diretórios dos harnesses.
Inclua `~/.local/bin` no PATH. Para compilar só no projeto, siga abaixo.

Use Rust com edição 2024, GNU `timeout`, Firefox 150+ e Bubblewrap em
`/usr/bin`. O sistema precisa permitir namespaces de usuário e de processos.
O Japu funciona sem servidor MCP, perfil ou marcador de harness.
Na raiz do projeto, instale apenas o motor nativo localmente e compile:

```sh
npm install --ignore-scripts --no-save --no-package-lock --no-fund --prefix ./target/runtime @agent-browser/cli-linux-x64-gnu@0.45.1
cargo build --locked
./target/debug/japu doctor
./target/debug/japu inspect http://localhost:3000
./target/debug/japu audit http://localhost:3000 --responsive
./target/debug/japu verify http://localhost:3000
```

`cargo clean` apaga também o motor local. A instalação em `~/.local/lib/japu`
mantém sua própria cópia do motor 0.45.1.

| Comando | Resultado |
|---|---|
| `doctor` | Confere isolamento e versões, sem navegar. |
| `inspect` | Até 16 referências com função e nome abreviados. |
| `audit` | Mede em 1440×900. Com `--responsive`, redimensiona também para 768×1024 e 390×844. |
| `verify` | Auditoria responsiva com `PASS` (0) ou `FAIL` (1). |
| `run` | Executa uma jornada e aplica `verify` ao estado final. |

```sh
japu run http://localhost:3000 <<'JSON'
[["fill","#name","Ana"],["click","#submit"],["expect","#result","Olá, Ana"]]
JSON
```

Até 20 passos e 16 KiB por entrada. Use seletores CSS únicos e dados fictícios:
valores podem aparecer nos argumentos do processo do motor. O último passo deve
ser `expect` (trecho de texto visível em até 3 s). Se a expectativa falhar,
o código é 1. `click` e `fill` podem alterar dados na aplicação.

Erros do Japu retornam 2. O próprio Bubblewrap pode falhar antes do Japu
iniciar; confira a presença de `PASS` ou `FAIL` em `verify` e `run`.
`audit` é informativo. `verify`
reprova overflow horizontal, controles parcialmente fora da largura, centro
encoberto por outro elemento, página aparentemente vazia, erros JS, mensagens
de erro no console e requisições HTTP sem status 2xx/3xx. São heurísticas
sobre o documento principal após o carregamento, fontes e dois frames por
tamanho. A rede e os erros são agregados na sessão. Requisições em andamento
podem contar como falha; conteúdo tardio pode não ser observado. Não substitui
testes de jornada, revisão visual ou auditoria WCAG.

## Escopo

- O Japu respeita as permissões do terminal e não gerencia perfis. Cada
  chamada cria um ambiente Bubblewrap com processos isolados, `/tmp` em
  memória, ambiente limpo e arquivos de sistema montados para leitura.
  O navegador não recebe a pasta pessoal, o projeto ou os sockets do usuário.
  Se o isolamento falhar, não há execução alternativa fora dele.
- HTTP em `localhost` ou `127.0.0.1`, sem query, fragmento ou credenciais.
  A rede é compartilhada com o host para acessar o servidor local.
  A lista de domínios do navegador restringe o host, não a porta;
  ela não substitui um firewall.
  Use aplicações de teste locais; dependências em outros hosts podem falhar.
- Cada chamada usa diretório e socket exclusivos e fecha o Firefox ao final.
  Limite de 30 s por comando do motor e expiração após 45 s de inatividade.
- As saídas de diagnóstico omitem URLs, cabeçalhos e mensagens brutas.
  Nomes acessíveis em `inspect` são dados da página, potencialmente sensíveis
  e não confiáveis. Use `audit` ou `verify` se quiser apenas métricas.

## Validação local

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
cargo test --locked
python3 tests/firefox.py
```

A integração cria um servidor HTTP local em porta aleatória e exige o mesmo
ambiente de `doctor`. Verifica inspeção, aprovação e reprovação com erros
propositais, sem depender de uma aplicação externa.
Também testa variáveis simuladas de quatro harnesses sem MCP no PATH.
Isso não verifica as permissões de cada aplicativo em uma sessão nativa.
