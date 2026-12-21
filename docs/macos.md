# macOS

**Estado: suportado com Firefox, Google Chrome, Brave e Chromium.** No macOS,
o isolamento obrigatório usa o Seatbelt do sistema (`sandbox-exec`) em vez do
Bubblewrap. O Safari continua bloqueado (veja [Safari](#safari)).

Validado em um Mac mini Apple Silicon com macOS 27.2.1, Firefox 162, Chrome 158,
Brave 159 e agent-browser 0.45.1 (`cli-darwin-arm64`). O binário x86_64 é
compilado no mesmo Mac, mas não foi executado em hardware Intel.

## Instalação

```sh
curl -fsSL https://github.com/lucaswilliameufrasio/japu/releases/download/v0.3.1/install.sh -o japu-install.sh
bash japu-install.sh
japu doctor
```

O instalador funciona com o bash 3.2 do macOS. Ele baixa `japu-macos-aarch64`
ou `japu-macos-x86_64` e o runtime `@agent-browser/cli-darwin-*`, com hashes
fixos, para `~/.local/share/japu`, e cria `~/.local/bin/japu`. Para compilar a
partir do código-fonte, use `bash scripts/install.sh --source .` com o Rust
instalado. A fórmula Homebrew continua só para Linux.

Navegadores procurados, sempre em `/Applications`:

| `--browser` | Executável |
|---|---|
| `firefox` (padrão) | `Firefox.app/Contents/MacOS/firefox` |
| `chrome` | `Google Chrome.app/Contents/MacOS/Google Chrome` |
| `brave` | `Brave Browser.app/Contents/MacOS/Brave Browser` |
| `chromium` | `Chromium.app/Contents/MacOS/Chromium` |

Navegadores em `~/Applications` não funcionam, porque a pasta pessoal fica
fora do sandbox.

## O que o perfil Seatbelt bloqueia

A cada chamada, o Japu gera um perfil e executa o processo interno, o
agent-browser e o navegador dentro dele. Todos os processos filhos herdam o
perfil.

- **Arquivos:** leitura e escrita negadas em `/Users` (todas as contas), em
  `/Volumes`, na pasta da conta e em `$HOME`. As exceções são:
  - leitura da CLI e do axe-core (o agent-browser roda de uma cópia na sessão);
  - leitura de metadados (`stat`, sem conteúdo nem listagem) de `~`,
    `~/Library`, `~/Library/Application Support` e `~/Library/Caches`, que o
    Firefox consulta ao iniciar.
- **Escrita:** negada em todo o sistema, exceto na árvore privada da sessão e
  em dispositivos como `/dev/null`.
- **Temporários:** leitura negada em `/private/tmp`, `/private/var/tmp` e
  `/private/var/folders`, onde outros apps guardam arquivos.
- **Outros apps:** abrir apps (`open`), enviar Apple Events e criar tarefas no
  `launchd` são negados, porque o novo processo ficaria fora do perfil.
- **Sessão:** pasta, perfil do navegador e sockets ficam numa árvore privada
  (`$TMPDIR/japu-<pid>-<n>`, modo 0700), apagada ao final.
- **Rede:** saída só para o próprio Mac (`localhost:*`). Sockets Unix só dentro da
  árvore privada, o que também corta DNS e serviços locais. Além disso, o
  agent-browser mantém `--allowed-domains`. Para o Seatbelt, `localhost`
  inclui o IP do Mac na rede local; nesse endereço, só `--allowed-domains`
  bloqueia. Outras máquinas são bloqueadas pelos dois.
- **Serviços:** acesso negado ao Chaveiro (`SecurityServer`/`securityd`) e à
  área de transferência (`pasteboard`). O Chrome recebe `--use-mock-keychain`.
- **Ambiente:** limpo; só `PATH`, `HOME` e `TMPDIR` apontando para a árvore
  privada, mais as variáveis internas do Japu.

O processo interno confirma o isolamento com `sandbox_check()` do kernel e
termina com código 2 se não estiver confinado.

### Diferenças em relação ao Linux

- **Sistema de arquivos:** o Bubblewrap monta só `/usr` e alguns arquivos de
  `/etc`. O Seatbelt parte de `allow default` e nega áreas pessoais, então o
  navegador ainda lê `/Applications`, `/Library`, `/etc` e partes de
  `/private/var`.
- **Sandbox interno do navegador:** o sandbox próprio do Chromium e o do
  Firefox não conseguem se aninhar dentro de outro perfil Seatbelt. Por isso o
  Japu passa `--no-sandbox` aos navegadores Chromium e desliga os sandboxes de
  processo do Firefox (`MOZ_DISABLE_*_SANDBOX`). A fronteira passa a ser o
  perfil externo. Uma página maliciosa que explore o renderizador continua sem
  pasta pessoal, rede externa, Chaveiro e área de transferência, mas não
  enfrenta mais a separação interna entre processos.
- **Fim do processo pai:** não há `--die-with-parent`. Um vigia interno detecta
  a morte do processo pai (Ctrl-C, timeout do MCP, `SIGKILL`), encerra o grupo
  de processos e os navegadores da sessão e apaga a árvore privada. O timeout
  por comando substitui o GNU `timeout`.

## Verificação

Com o código-fonte e o runtime em `target/runtime`:

```sh
cargo test --locked
cargo build --locked && cargo build --release --locked
for b in firefox chrome brave; do python3 tests/firefox.py "$b"; done
python3 tests/options.py
python3 tests/mcp.py
python3 tests/isolation.py
```

- `cargo test` sonda o mesmo perfil usado em produção. Cada comando roda também
  fora do perfil, para distinguir "negado" de "não funcionaria de todo modo".
  Cobre leitura da pasta pessoal e de temporários alheios, escrita, área de
  transferência, DNS e rede externa (precisa de internet para o controle).
  Chaveiro, `open` e Apple Events usam o veredito de `sandbox_check()`.
- `tests/isolation.py` abre os navegadores ao mesmo tempo, confirma que um
  subrecurso em outro endereço não é requisitado e envia `SIGINT` e `SIGKILL`
  ao processo pai, exigindo que não sobrem processos nem pastas de sessão.

## Safari

**Bloqueado.** O suporte exigiria abrir mão de proteções que o Japu considera
obrigatórias:

1. O `safaridriver` pede o Safari ao `launchd`. O Safari roda fora de
   qualquer perfil Seatbelt aplicado pelo Japu, então não há como provar que
   a pasta pessoal, os cookies e a rede ficaram isolados.
2. O agent-browser 0.45.1 recusa `--allowed-domains` com o provedor Safari, e
   não há outra forma de restringir a rede só para o processo do Safari.
3. A automação exige mudar permissões do sistema (`sudo safaridriver --enable`
   e "Permitir Automação Remota" no menu Desenvolvedor).

O isolamento das sessões de WebDriver do Safari (armazenamento separado da
navegação normal) é uma garantia da Apple, não algo que o Japu consiga
verificar. Para testar o WebKit, use o Safari manualmente ou outro executor
com política própria. Se o agent-browser passar a aceitar restrição de
domínios no Safari, reavalie os itens 1 e 2.
