# Benchmark do Japu

`benchmarks/run.py` mede o `japu` instalado no `PATH` usando o formulário
local `examples/formulario`. Ele foi feito para ser reproduzível em qualquer
máquina Linux x86-64 compatível com o [README](../README.md): inicia um
servidor HTTP próprio em `127.0.0.1` com porta aleatória, executa os comandos e
confere códigos de saída, vereditos `PASS`/`FAIL` e trechos esperados da saída.
O script não modifica o repositório, não lê `.env*` nem segredos e não usa a
API do GitHub.

## Requisitos

- Linux x86-64 GNU, o mesmo ambiente de `japu doctor` no
  [README](../README.md);
- `japu` instalado e disponível no `PATH` (ou passar `--japu CAMINHO`);
- Python 3.10+ e o codificador `o200k_base` do `tiktoken` 0.14.0 (ou versão
  compatível que tenha `o200k_base`);
- para a comparação opcional com snapshot: Firefox e `agent-browser 0.45.1`,
  localizado ao lado da instalação do `japu` ou no `PATH`.

O comando público recomendado executa o Python com o `tiktoken` em ambiente
efêmero do `uv`, sem instalar pacotes no sistema:

```sh
uv run --no-project --with tiktoken==0.14.0 python3 benchmarks/run.py
```

Se o seu Python já tiver `tiktoken`, basta:

```sh
python3 benchmarks/run.py
```

Para comparar também com o snapshot completo do `agent-browser`:

```sh
uv run --no-project --with tiktoken==0.14.0 python3 benchmarks/run.py --snapshot
```

Na primeira execução, o `tiktoken` pode precisar baixar ou consultar o cache
do codificador `o200k_base`.

## Casos verificados

O servidor local serve `examples/formulario` em `http://127.0.0.1:<porta>/`.
Cada caso é executado `--runs` vezes (padrão: 3) e todas as execuções precisam
passar na mesma verificação; qualquer divergência encerra o benchmark com
código 1.

| Caso | Comando | Entrada | Código | Veredito | Conferências |
|---|---|---|---|---|---|
| `inspect` | `inspect URL/` | — | `0` | — | Cabeçalho `referências` |
| `verify` | `verify URL/` | — | `0` | `PASS` | `390x844 OK`, `HTTP=200` |
| `run` | `run URL/` | JSON de `fill`, `click` e `expect` | `0` | `PASS` | `1 fill`, `2 click`, `3 expect`, `HTTP=200` |
| `verify_fail` | `verify URL/index.html` | — | `1` | `FAIL` | `390x844 overflow=110px`, `HTTP=200` |

A jornada de `run` usa apenas dados fictícios:

```json
[["fill","#name","Ana"],["click","#submit"],["expect","#result","Olá, Ana"]]
```

Códigos de saída do benchmark:

- `0`: todos os casos, códigos e vereditos conferidos (`benchmark: OK`);
- `1`: código, veredito, trecho esperado ou limite de tempo divergente;
- `2`: ambiente/dependência ausente, como `japu`, `tiktoken`, `o200k_base` ou
  o diretório do exemplo.

## O que é medido

- **Tokens (`o200k_base`)**: número de tokens do texto combinado de
  `stdout` + `stderr`, decodificado em UTF-8, exatamente como o terminal
  recebe, incluindo quebras de linha. É a contagem do texto de saída, não do
  DOM, dos argumentos internos nem do protocolo com o navegador. O JSON
  registra a contagem de cada execução; se variar, a tabela mostra o intervalo.
- **Tempo (`tempo_med_s`)**: tempo de parede medido com `time.perf_counter`,
  da criação do processo até a coleta, incluindo abrir o navegador, medir a
  página e encerrar a sessão. A tabela e o JSON usam a mediana das execuções;
  o JSON também traz mínimo e máximo. O valor varia com máquina, carga,
  navegador e versão do `agent-browser`.
- **Pico de RSS (`rss_pico_mib`)**: a cada 20 ms, o benchmark soma o `VmRSS`
  de todos os processos da sessão criada para a execução (o `japu`, o motor, o
  `agent-browser` e o Firefox) e guarda o maior valor. A tabela e o JSON usam o
  maior pico entre as execuções; o JSON traz os picos por execução. Por ser
  amostrado, é um limite inferior e inclui o custo do navegador, não apenas o
  processo `japu`.

As opções `--runs N`, `--timeout SEG`, `--japu CAMINHO`,
`--browser firefox|brave|chromium`, `--snapshot`, `--agent-browser CAMINHO` e
`--json` estão em `--help`.

## Comparação com snapshot completo

Com `--snapshot`, o benchmark abre o mesmo exemplo local em uma sessão
descartável do `agent-browser`:

1. descobre o executável ao lado da instalação do `japu` (mesmo caminho usado
   pelo instalador do README) ou aceita `--agent-browser`;
2. cria um diretório temporário próprio para `HOME`, `TMPDIR`, cache, config,
   dados, estado e `AGENT_BROWSER_SOCKET_DIR`;
3. executa `agent-browser --session ... --engine firefox ... --allowed-domains
   127.0.0.1 --idle-timeout 45s open URL`, depois `snapshot` simples (árvore de
   acessibilidade completa, sem `-i`) e `close`;
4. remove o diretório temporário em `finally`, mesmo se algo falhar;
5. conta os tokens `o200k_base` do texto puro de `snapshot` e compara com os
   tokens de `japu inspect`.

Limites e cuidados dessa comparação:

- é feita apenas com Firefox; com Brave/Chromium o comparativo é marcado como
  indisponível;
- o `agent-browser` da comparação roda diretamente no host, fora do sandbox
  Bubblewrap do `japu`. Use `--snapshot` somente com o exemplo local confiável
  e em ambiente autorizado para testes locais;
- mede apenas tokens do snapshot textual; não mede tempo nem RSS do
  `agent-browser`, não inclui o JSON de ciclo de vida do CLI, o HTML/DOM, a
  captura de tela nem a saída de `open`;
- o exemplo é mínimo (um formulário), então a diferença de tokens não
  representa aplicações maiores;
- se o navegador ou o `agent-browser` não estiver disponível ou a sessão
  descartável falhar, o benchmark mostra o motivo e continua com os demais
  casos, sem transformar a comparação opcional em falha dos casos principais.

## Amostra registrada

Coletada em 2026-12-19T15:34:26+00:00 na tag `v0.2.1` (commit `b311761`),
com a árvore limpa desse commit e o `benchmarks/run.py` deste repositório,
usando:

```sh
uv run --no-project --with tiktoken==0.14.0 python3 benchmarks/run.py --snapshot --runs 3
```

Ambiente: Linux 7.3.4-1-cachyos x86_64, Python 3.12.13 (via `uv`),
`tiktoken` 0.14.0, Firefox 160.0, `agent-browser` 0.45.1 e `japu` instalado em
`/home/lucaseufrasio/.local/lib/japu/bin/japu` (link em
`/home/lucaseufrasio/.local/bin/japu`).

```text
commit: b311761
data_utc: 2026-12-19T15:34:26+00:00
japu: /home/lucaseufrasio/.local/lib/japu/bin/japu (navegador=firefox)
codificador: o200k_base (tiktoken 0.14.0)
plataforma: Linux 7.3.4-1-cachyos x86_64
execucoes_por_caso: 3

caso         codigo  veredito  tokens  tempo_med_s  rss_pico_mib
inspect      0       -         28      1.73         1188.8
verify       0       PASS      38      1.92         1065.8
run          0       PASS      47      2.08         1324.1
verify_fail  1       FAIL      137     2.60         1288.0

snapshot_completo: 64 tokens (agent-browser snapshot, Firefox)
japu_inspect: 28 tokens = 43.8% do snapshot (snapshot tem 2.29x mais tokens)

benchmark: OK
```

Os tempos e o RSS são observações desta máquina sob a carga do momento; repita
o comando no seu ambiente e registre o commit e as versões ao comparar. A
amostra da tag `v0.2.0` teve tempos semelhantes, mas não incluía a correção de
interpretador do Homebrew desta versão.
