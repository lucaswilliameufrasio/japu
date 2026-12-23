<img src="assets/japu.svg" width="96" alt="">

# Japu

[English](README.en.md) · [Instalador, Cargo e Homebrew](docs/install.md) ·
[Benchmark](benchmarks/README.md) · [Contribuir](CONTRIBUTING.md) ·
[Segurança](SECURITY.md) · [Licença MIT](LICENSE)

**Japu é uma ferramenta de terminal que abre sua aplicação local em um
navegador real e relata problemas de interface em texto.** Serve para quem
desenvolve o frontend e para agentes de programação que precisam verificar
uma mudança antes de entregá-la.

Imagine que você alterou um formulário. O projeto compila e a página responde
com HTTP 200. Mas o botão de salvar fica fora da tela no celular. Com o
servidor local em execução, rode:

```sh
japu verify http://localhost:3000
```

Esta é a saída real do Japu 0.3.2 no formulário de exemplo deste repositório,
que tem esse defeito:

```text
1440x900 OK
768x1024 OK
390x844 overflow=110px cobertos=0 cortados=2 vazia=false sem-nome=0 contraste=0
  overflow html>:nth-child(2)>:nth-child(1)>:nth-child(2)
  cortado html>:nth-child(2)>:nth-child(1)>:nth-child(2)>:nth-child(2)
  cortado html>:nth-child(2)>:nth-child(1)>:nth-child(2)>:nth-child(3)
HTTP=200 requisições=1 falhas=0 console=0 JS=0
FAIL
```

O Japu mede a página em três tamanhos. Aqui, faltaram 110 px na tela de
celular, e os seletores mostram o formulário, o campo e o botão afetados. Para conferir também se o
formulário funciona, use `run` para preencher, clicar e verificar a mensagem
de confirmação.

**[Experimente com o formulário de exemplo](docs/primeiros-passos.md)** ·
[Instalação](#instalação) · [Comandos](#comandos) · [Diagnósticos](#diagnósticos)

## Por que usar o Japu?

- **Ao mexer no CSS**, encontre controles cobertos ou cortados, texto com
  baixo contraste e páginas com rolagem horizontal. O relatório inclui
  seletores CSS para localizar os elementos no navegador.
- **Ao mexer no comportamento**, repita uma sequência de ações com dados
  fictícios. A página pode mostrar a confirmação esperada e ainda assim
  reprovar por uma requisição com erro ou uma exceção JavaScript.
- **Ao trabalhar com um agente**, compartilhe um resumo curto no terminal.
  Para essas verificações, você dispensa capturas de tela, extensões e um
  servidor de ferramentas de navegador (MCP) sempre ligado.

Cada comando de navegação abre uma sessão isolada no Firefox, Brave,
Chromium ou Google Chrome e a encerra ao terminar. O Japu usa o
[agent-browser](https://agent-browser.dev/) via WebDriver BiDi ou CDP.

## Por que “Japu”?

O [japu (*Psarocolius decumanus*)](https://www.wikiaves.com.br/wiki/japu)
é uma ave brasileira de canto característico. A associação com a ferramenta
é sonora: assim como dá para reconhecer a ave pelo canto sem vê-la, dá para
identificar uma falha na página pelo que o Japu escreve no terminal.

## Instalação

Em Linux GNU x86-64 ou ARM64, use um dos navegadores abaixo, Bubblewrap em
`/usr/bin` e permissionamento para namespaces de usuário e de processos. Em
macOS com Apple Silicon, o isolamento usa o Seatbelt (`sandbox-exec`) e os
navegadores ficam em `/Applications`. O Japu funciona sem servidor MCP, perfil
ou marcador de harness.

Para instalar o binário publicado e o runtime (sem compilar nem instalar
pacotes do sistema):

```sh
curl -fsSL https://github.com/lucaswilliameufrasio/japu/releases/download/v0.3.2/install.sh -o japu-install.sh
bash japu-install.sh
```

O instalador escolhe `japu-linux-x86_64`, `japu-linux-aarch64` ou
`japu-macos-aarch64`, confere os SHA-256 publicados,
instala em `~/.local/share/japu`, copia o runtime da plataforma para o mesmo
prefixo e cria o link `~/.local/bin/japu`. Confira [instalação,
Cargo e Homebrew](docs/install.md) antes de executar e para os requisitos e
os limites do instalador. Para compilar a partir do código-fonte:

```sh
git clone https://github.com/lucaswilliameufrasio/japu.git
cd japu
arch=$(node -p process.arch)
npm install --ignore-scripts --no-save --no-package-lock --no-fund --prefix ./target/runtime "@agent-browser/cli-linux-${arch}-gnu@0.45.1" axe-core@4.14.1
cargo build --release --locked
export PATH="$PWD/target/release:$PATH"
japu doctor
```

No macOS, use `@agent-browser/cli-darwin-arm64` no lugar de `cli-linux-${arch}-gnu`. Com Firefox instalado, procure
`OK: Bubblewrap, TCP local, /usr/bin/firefox e agent-browser 0.45.1` no Linux
ou `OK: Seatbelt, TCP local, /Applications/Firefox.app/Contents/MacOS/firefox e
agent-browser 0.45.1` no macOS. Para outro navegador, use
`japu --browser brave doctor` ou
`japu --browser chromium doctor` e mantenha a opção antes do comando.

O `export` vale para o terminal atual. `cargo clean` apaga também o motor
local. Para usar `japu` em outros terminais,
crie um link simbólico para `target/release/japu` após `cargo build --release --locked`.
Mantenha `target/runtime` ao lado de `target/release`.

- `firefox` (padrão): `/usr/bin/firefox`, versão 150+.
- `chrome`: `/opt/google/chrome/chrome` ou lançador de sistema em `/usr/bin`.
- `brave`: instalação em `/opt/brave-bin`, `/opt/brave.com/brave` ou `/usr/bin`.
- `chromium`: `/usr/bin/chromium` ou `/usr/bin/chromium-browser`. Se ausentes,
  usa a versão mais recente de Chrome for Testing já disponível no cache
  padrão do Playwright. Apenas a pasta dessa distribuição é montada para leitura.

No macOS, os caminhos ficam em `/Applications` (veja [macOS](docs/macos.md)):

- `firefox` (padrão): `/Applications/Firefox.app/Contents/MacOS/firefox`.
- `chrome`: `/Applications/Google Chrome.app/Contents/MacOS/Google Chrome`.
- `brave`: `/Applications/Brave Browser.app/Contents/MacOS/Brave Browser`.
- `chromium`: `/Applications/Chromium.app/Contents/MacOS/Chromium`.

`doctor` informa o executável selecionado e testa a abertura de uma conexão
TCP em loopback. Se o sandbox do harness negar sockets, a verificação termina
com código 2. Execute em ambiente com permissão para testes locais.
Nesse caso registre a limitação, sem mudar permissões. Para macOS e o
bloqueio do Safari, consulte [docs/macos.md](docs/macos.md).

## Comandos

| Comando | Resultado |
|---|---|
| `doctor` | Confere isolamento, versões e TCP local, sem navegar. |
| `inspect URL` | Até 16 referências com função e nome abreviados. |
| `audit URL` | Mede em 1440×900. Com `--responsive`, redimensiona também para 768×1024 e 390×844. |
| `verify URL` | Auditoria responsiva com `PASS` (0) ou `FAIL` (1). |
| `run URL` | Lê os passos da entrada padrão, executa a jornada uma vez e aplica `verify` ao estado final. |

Exemplo para uma página com campo `#name`, botão `#submit` e resposta `#result`:

```sh
japu run http://localhost:3000 <<'JSON'
[["fill","#name","Ana"],["click","#submit"],["expect","#result","Olá, Ana"]]
JSON
```

Até 20 passos e 16 KiB por entrada. Use seletores CSS únicos e dados fictícios:
valores podem aparecer nos argumentos do processo do motor. O último passo deve
ser `expect` (trecho de texto visível em até 3 s). Se a expectativa falhar,
o código é 1. `click` e `fill` podem alterar dados na aplicação.

## O que um `PASS` comprova?

Em `verify`, nenhuma das verificações automáticas detectou falha durante a
sessão. Em `run`, as expectativas de texto também foram atendidas. A interação
acontece uma vez; só o estado final é redimensionado. Uma confirmação na tela
por si só não comprova que o servidor salvou os dados.

Erros do Japu retornam 2. O próprio isolamento (Bubblewrap no Linux, Seatbelt
no macOS) pode falhar antes do Japu iniciar; confira a presença de `PASS` ou
`FAIL` em `verify` e `run`.
`audit` é informativo. `verify`
reprova overflow horizontal, controles parcialmente fora da largura, centro
encoberto por outro elemento (exceto controles `inert`, como os atrás de um
modal), página aparentemente vazia, controles sem nome,
contraste insuficiente, erros JS, mensagens
de erro no console e requisições HTTP sem status 2xx/3xx. São heurísticas
sobre o documento principal após o carregamento, fontes e dois frames por
tamanho. A rede e os erros são agregados na sessão. Requisições em andamento
podem contar como falha; conteúdo tardio pode não ser observado. Não substitui
testes de jornada, revisão visual ou auditoria WCAG.

## Diagnósticos

Veja [opções avançadas](docs/opcoes.md) para comparar duas versões, limitar a
saída e coletar métricas. Por exemplo, com um servidor local de teste:

```sh
japu verify http://localhost:3000 --json > antes.json
japu verify http://localhost:3000 --diff antes.json --failures-only
japu verify http://localhost:3000 --axe --links --metrics
```

O relatório inclui até seis seletores CSS estruturais por tamanho de tela.
O seletor de overflow é um candidato à investigação. Identificadores, classes
e textos do DOM ficam fora dos seletores. As falhas HTTP incluem método,
status e categoria. As exceções JS incluem classe e posição quando disponíveis.
Mensagens arbitrárias e URLs não são reproduzidas.

Para harnesses sem acesso ao terminal, há um [modo MCP opcional](docs/mcp.md)
(`japu mcp`). Com terminal disponível, prefira a CLI: as ferramentas MCP
ocupam contexto em toda sessão.

Para contraste, o Japu usa 4,5:1 para texto comum e 3:1 para texto grande
(24 px ou 18,667 px em negrito). A medição percorre os estilos dos ancestrais
até encontrar uma cor de fundo sólida. Gradientes, transparências parciais
e fundos desconhecidos podem gerar `contraste indeterminado`, que é um aviso.
Sobreposições, pseudo-elementos, imagens, navegação por teclado e leitores
de tela exigem validação complementar. A verificação de nomes considera
rótulos e atributos comuns, sem implementar o algoritmo completo do W3C.

## Escopo

- O Japu respeita as permissões do terminal e não gerencia perfis. Cada
  chamada cria um ambiente Bubblewrap com processos isolados, `/tmp` em
  memória, ambiente limpo e arquivos de sistema montados para leitura.
  No macOS, o isolamento é feito pelo Seatbelt, com as diferenças descritas
  em [docs/macos.md](docs/macos.md).
  O navegador não recebe a pasta pessoal, o projeto ou os sockets do usuário.
  Se o isolamento falhar, não há execução alternativa fora dele.
- HTTP em `localhost` ou `127.0.0.1`, sem query, fragmento ou credenciais.
  A rede é compartilhada com o host para acessar o servidor local.
  A lista de domínios do navegador restringe o host, não a porta;
  ela não substitui um firewall.
  Use aplicações de teste locais; dependências em outros hosts podem falhar.
- Cada chamada usa diretório e socket exclusivos e fecha o navegador ao final.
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
python3 tests/firefox.py brave
python3 tests/firefox.py chromium
python3 tests/options.py
cargo build --release --locked && python3 tests/mcp.py
python3 tests/isolation.py
```

A integração cria um servidor HTTP local em porta aleatória e exige o mesmo
ambiente de `doctor`. Verifica inspeção, aprovação e reprovação com erros
propositais, sem depender de uma aplicação externa.
Também testa variáveis simuladas de quatro harnesses sem MCP no PATH.
Isso não verifica as permissões de cada aplicativo em uma sessão nativa.
