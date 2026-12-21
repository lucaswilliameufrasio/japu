# Instalação do Japu

Este documento cobre o instalador autônomo (`scripts/install.sh`), o layout do
runtime e a fórmula Linux do Homebrew (`Formula/japu.rb`). A instalação não
pede `sudo`, não altera pacotes do sistema e não instala navegador nem
Bubblewrap. Para uma visão rápida dos comandos, veja também o
[README](../README.md#instalação).

## Plataformas suportadas

- Linux GNU (glibc) em `x86_64` (`x64`) ou `aarch64` (`arm64`), com
  Bubblewrap.
- macOS em `arm64` ou `x86_64`, com Seatbelt via `sandbox-exec` e navegadores
  em `/Applications`.
- Em Linux ARM64, o binário 0.3.1 foi testado com Firefox e Brave em um runner
  Ubuntu 24.04 do GitHub. Para repetir, acione manualmente o workflow
  `linux-arm64.yml`.
- O Ubuntu 24.04 restringe por padrão namespaces de usuário sem privilégio, de
  que o Bubblewrap precisa. Se `sysctl kernel.apparmor_restrict_unprivileged_userns`
  mostrar `1` e o `doctor` falhar, peça ao administrador um perfil AppArmor que
  permita `userns` para `/usr/bin/bwrap`. O workflow desliga a restrição só
  porque o runner é descartável; evite isso na sua máquina.
- musl/Alpine e outras arquiteturas são recusados pelo instalador.
- Requisitos do instalador: `bash`, `curl`, `tar`, `realpath`, `readlink`,
  `mktemp` e utilitários básicos (`cp`, `mv`, `ln`, `grep`, `head`). No Linux,
  use `sha256sum`; no macOS, `shasum`, com o bash 3.2 do sistema. `npm` não é
  necessário para instalar.
- Para executar `japu doctor` e os comandos de navegação, os requisitos de
  navegador, `bwrap` em `/usr/bin/bwrap` no Linux, `sandbox-exec` no macOS e
  TCP local continuam os do [README](../README.md#instalação). No macOS, o
  Safari continua bloqueado; veja [macos.md](macos.md).

## Layout instalado

Com o prefixo padrão `PREFIX="$HOME/.local/share/japu"`:

```text
$PREFIX/bin/japu
$PREFIX/runtime/node_modules/@agent-browser/cli-linux-x64-gnu/bin/agent-browser
$PREFIX/runtime/node_modules/@agent-browser/cli-linux-arm64-gnu/bin/agent-browser
$PREFIX/runtime/node_modules/@agent-browser/cli-darwin-arm64/bin/agent-browser
$PREFIX/runtime/node_modules/@agent-browser/cli-darwin-x64/bin/agent-browser
$PREFIX/runtime/node_modules/axe-core/axe.min.js
~/.local/bin/japu -> $PREFIX/bin/japu
```

Apenas o pacote da arquitetura atual é instalado no caminho
`@agent-browser/cli-linux-{x64,arm64}-gnu` no Linux ou
`@agent-browser/cli-darwin-{arm64,x64}` no macOS. O runtime fica ao lado de
`bin/` porque a CLI procura `runtime/` a partir do diretório executável
(`<prefixo>/bin/japu` → `<prefixo>/runtime`). Por isso `~/.local/bin/japu` é um
link simbólico para `$PREFIX/bin/japu`; não copie o binário diretamente para
`~/.local/bin`.

A CLI também aceita o runtime em `$HOME/.local/share/japu/runtime` quando o
executável está em outro prefixo, como `~/.cargo/bin/japu`. O `axe-core` fica
em `$PREFIX/runtime/node_modules/axe-core/axe.min.js`.

## Versões e integridade fixadas

O instalador baixa apenas os arquivos abaixo por HTTPS de
`registry.npmjs.org`, confere o SHA-256 do arquivo `.tgz`, extrai somente os
membros esperados e confere também o SHA-256 do arquivo extraído. A versão do
`package.json` de cada pacote é conferida contra a versão fixada.

| Pacote | Versão | URL do `.tgz` | SHA-256 do `.tgz` |
|---|---|---|---|
| `@agent-browser/cli-linux-x64-gnu` | `0.45.1` | `https://registry.npmjs.org/@agent-browser/cli-linux-x64-gnu/-/cli-linux-x64-gnu-0.45.1.tgz` | `1ef2edd9df1c5522ccc9b2d68ce3469e17815205025ca41929aee6291a74f7a6` |
| `@agent-browser/cli-linux-arm64-gnu` | `0.45.1` | `https://registry.npmjs.org/@agent-browser/cli-linux-arm64-gnu/-/cli-linux-arm64-gnu-0.45.1.tgz` | `1d3443581d2c1e6d8e25841235c8c32c22e4a6beb14be83df0400f4148e100a0` |
| `@agent-browser/cli-darwin-arm64` | `0.45.1` | `https://registry.npmjs.org/@agent-browser/cli-darwin-arm64/-/cli-darwin-arm64-0.45.1.tgz` | `3b7c1c18aaef89fb0f4c0753a175357e7eec76a0b825db81ba573392095a931d` |
| `@agent-browser/cli-darwin-x64` | `0.45.1` | `https://registry.npmjs.org/@agent-browser/cli-darwin-x64/-/cli-darwin-x64-0.45.1.tgz` | `31d7a4e26ff66ca5a88ae8ae524cc96d707f32cfc9cbf8a990523f5666cb2cae` |
| `axe-core` | `4.14.1` | `https://registry.npmjs.org/axe-core/-/axe-core-4.14.1.tgz` | `e6b0ce02b84d892e2e33e403485e7f3d6c29e2be6df65daf44d89ba564139745` |

Hashes dos arquivos extraídos:

- `agent-browser` x64:
  `02a8212b11c45807eea77cee4dd3cd394f5b7574106d3b7f9d289fc23b934603`
- `agent-browser` arm64:
  `dfb777dc8730ed24ddbb9f832265307d3027c302660a04bd6c83f60fc7dc78c3`
- `agent-browser` macOS arm64:
  `2d066f18d715ef7e89eb5bd4026cd2a266e9532c9e1dcd07fe018bdf87183fc7`
- `agent-browser` macOS x64:
  `8bedfd15ffc822f171ea835272d2afb0524489ecbf1204ea4d52d8c8dcf17e7b`
- `axe.min.js` (`axe-core` `4.14.1`):
  `29348999450cdf2849a8e70b7912fc2da85a849da39c0d0d5394f51d4a9ed95c`

A versão `4.14.1` do `axe-core` foi confirmada como última publicada com
`npm view axe-core version` em 2026-12-19. O pacote `agent-browser` é fixado em
`0.45.1`, a mesma versão exigida pela CLI.

## Instalação autônoma (CLI + runtime)

O instalador padrão instala o binário release da CLI, o runtime e o link em
`~/.local/bin/japu`.

### A partir de um binário release local

Use o arquivo da arquitetura da máquina (`japu-linux-x86_64` em Linux x64,
`japu-linux-aarch64` em Linux arm64, `japu-macos-aarch64` em macOS arm64 ou
`japu-macos-x86_64` em macOS x64):

```sh
scripts/install.sh --binary ./japu-linux-x86_64 \
  --binary-sha256 "$(awk 'NR == 1 { print $1 }' japu-linux-x86_64.sha256)"
```

O `--binary-sha256` é opcional para um arquivo local, mas recomendado; quando
informado, o hash é conferido antes de qualquer escrita no prefixo. O binário é
copiado para `$PREFIX/bin/japu` com permissão `0755` e o link
`~/.local/bin/japu` é criado.

### Baixando de uma release

Na raiz de um clone, o comando abaixo baixa `japu-linux-<arquitetura>` ou
`japu-macos-<arquitetura>`, o runtime da plataforma e o `axe-core` da release
`v0.3.1`:

```sh
scripts/install.sh --release v0.3.1
```

Sem `--binary-sha256`, o instalador tenta baixar
`https://github.com/lucaswilliameufrasio/japu/releases/download/v0.3.1/japu-linux-<arch>.sha256`
ou `japu-macos-<arch>.sha256` e usa o hash da primeira coluna. Se esse asset
não existir, a instalação falha sem gravar o binário. Os nomes dos assets são
`japu-linux-x86_64`, `japu-linux-aarch64`, `japu-macos-aarch64` e
`japu-macos-x86_64`. Sem fonte explícita, o modo completo usa `v0.3.1`.

O jeito mais curto, sem clonar o repositório, é baixar o próprio instalador
da release e executá-lo depois de ler o arquivo:

```sh
curl -fsSL https://github.com/lucaswilliameufrasio/japu/releases/download/v0.3.1/install.sh -o japu-install.sh
bash japu-install.sh
```

### Compilando com Cargo pelo instalador

```sh
scripts/install.sh --source .
```

O instalador executa `cargo install --locked --path "$SOURCE_DIR"` em um root
temporário, instala a CLI em `$PREFIX/bin/japu`, instala o runtime e cria o
link em `~/.local/bin/japu`. Requer `cargo` no `PATH`. No macOS, o instalador
usa o runtime `@agent-browser/cli-darwin-${arch}` (`arm64` ou `x64`); veja
[macos.md](macos.md).

## Instalação somente do runtime

O modo `--runtime-only` instala `agent-browser` e `axe-core` no prefixo, sem
tocar na CLI nem criar link.

```sh
scripts/install.sh --runtime-only
```

### Cargo

Com o layout padrão do Cargo, a CLI fica em `~/.cargo/bin/japu` e procura o
runtime em `~/.local/share/japu/runtime`. Instale a CLI e depois apenas o
runtime:

```sh
cargo install --locked --path .
scripts/install.sh --cargo
# --cargo é equivalente a --runtime-only no prefixo padrão.
```

Também é possível instalar a CLI no próprio prefixo do Japu e criar o link em
`~/.local/bin/japu`:

```sh
cargo install --locked --path . --root "$HOME/.local/share/japu"
scripts/install.sh --runtime-only --link
```

O `--link` exige que `$PREFIX/bin/japu` já exista como arquivo executável e
regular; então cria `~/.local/bin/japu -> $PREFIX/bin/japu` com a mesma
proteção contra links externos. Alternativamente, coloque `$PREFIX/bin` no
`PATH` e use apenas `--runtime-only`.

### Homebrew e prefixo `libexec`

O runtime para a fórmula Homebrew fica em `libexec/runtime` e o binário em
`libexec/bin`; a fórmula cria o symlink em `bin`. Para instalar apenas o
runtime em um prefixo de fórmula Homebrew:

```sh
scripts/install.sh --homebrew /caminho/do/prefixo-da-formula
# instala em /caminho/do/prefixo-da-formula/libexec/runtime
```

Ou, apontando diretamente para o `libexec`:

```sh
scripts/install.sh --runtime-only --prefix /caminho/do/libexec
```

O modo `--homebrew` sem argumento usa `HOMEBREW_PREFIX` do ambiente. Ele não
cria o symlink global `bin/japu`; isso fica a cargo da fórmula/gerenciador.

## Fórmula Homebrew

`Formula/japu.rb` é para Linux e:

- usa o arquivo da tag `v0.3.1` como fonte;
- declara `depends_on :linux` e `depends_on "rust" => :build`;
- compila com `cargo install --locked --path . --root libexec`;
- instala o runtime em `libexec/runtime/node_modules/...` com recursos e
  SHA-256 fixados (o mesmo `agent-browser` `0.45.1` e `axe-core` `4.14.1` do
  instalador);
- instala o binário em `libexec/bin/japu` e cria o symlink em `bin/japu`.

A fórmula está na branch `main` e usa o arquivo-fonte da tag `v0.3.1` com o
SHA-256 conferido. Instale por uma tap do próprio repositório:

```sh
brew tap lucaswilliameufrasio/japu https://github.com/lucaswilliameufrasio/japu
brew install lucaswilliameufrasio/japu/japu
```

Para testar a fórmula localmente durante o desenvolvimento, use
`brew install --build-from-source ./Formula/japu.rb`. A fórmula precisa de
rede para baixar o Rust, o `agent-browser` e o `axe-core`; o navegador e o
Bubblewrap continuam sendo responsabilidade do sistema. O binário release
também pode ser instalado sem compilar com `scripts/install.sh --release v0.3.1`.

## Opções de `scripts/install.sh`

| Opção | Efeito |
|---|---|
| `--runtime-only` | Instala apenas `agent-browser` e `axe-core`. |
| `--prefix DIR` | Define o prefixo (padrão `$HOME/.local/share/japu`). |
| `--bin-dir DIR` | Diretório do link da CLI (padrão `$HOME/.local/bin`). |
| `--link` | Com `--runtime-only`, cria o link `$BIN_DIR/japu` se `PREFIX/bin/japu` existir. |
| `--cargo` | Runtime no prefixo padrão, sem CLI/link; para uso com `cargo install`. |
| `--homebrew [PREFIX]` | `--runtime-only` em `PREFIX/libexec` (ou `$HOMEBREW_PREFIX/libexec`). |
| `--binary ARQ` | Instala a CLI a partir de um arquivo local. |
| `--binary-sha256 HEX` | Confere o SHA-256 do binário da CLI. |
| `--release VERSÃO` | Baixa o binário release da versão/tag (padrão `v0.3.1`). |
| `--source DIR` | Instala a CLI com `cargo install --locked --path DIR`. |
| `-h`, `--help` | Mostra a ajuda. |

## Segurança e proteção de links

Antes de gravar qualquer arquivo, o instalador verifica o prefixo, os
diretórios do runtime, os arquivos de destino e o link de `bin`. Ele recusa:

- qualquer componente de diretório gerenciado que seja link simbólico
  (inclusive `runtime`, `node_modules`, o diretório do pacote ou `axe-core`);
- destino de arquivo que seja link simbólico ou diretório;
- `$BIN_DIR/japu` que já exista como link para outro destino ou como arquivo
  comum;
- `--link` quando `$PREFIX/bin/japu` não existe ou não é executável regular.

Links já existentes que apontam para o mesmo destino esperado são aceitos de
forma idempotente. Os arquivos baixados são validados em um diretório
temporário antes da instalação; a troca de arquivos regulares usa arquivo
temporário + `mv -f` e nunca usa `ln -sf` para sobrescrever links.

## Limites conhecidos

- O instalador não instala Firefox, Chrome, Brave, Chromium, Bubblewrap ou
  dependências do sistema; ele apenas verifica os utilitários de download e
  extração. O runtime é baixado de `registry.npmjs.org` e requer rede.
- O instalador não usa `npm`; a lista de arquivos extraídos é fechada
  (`bin/agent-browser` e `axe.min.js`), sem instalar os demais arquivos dos
  pacotes npm.
- O binário ARM64 e seu runtime podem ser instalados em Linux ARM64. Nesta
  máquina de desenvolvimento x86-64, foram verificados sob QEMU apenas
  `--version`, `--help` e o runtime ARM64; o navegador ARM64 precisa ser
  exercitado em hardware real.
- No macOS, o isolamento usa Seatbelt e o Safari continua bloqueado; veja
  [macos.md](macos.md). O sandbox padrão do Codex usado nos testes bloqueia
  TCP local; veja [codex-sandbox.md](codex-sandbox.md).

## Teste isolado recomendado

Para testar sem tocar o `HOME` real, use um diretório temporário dedicado:

```sh
tmp="$(mktemp -d /tmp/japu-test.XXXXXX)"
HOME="$tmp/home" scripts/install.sh --runtime-only
find "$tmp" -maxdepth 8 -type f -o -type l
rm -rf "$tmp"
```

Com um binário local, troque por `--binary ./target/release/japu --binary-sha256 <sha>`
e confira `$tmp/home/.local/bin/japu` e o retorno de `--help`. O teste do
runtime apenas grava dentro do `HOME` temporário e do `TMPDIR` escolhido.
