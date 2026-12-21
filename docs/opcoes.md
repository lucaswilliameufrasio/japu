# Diagnósticos opcionais da versão 0.2

Use o [exemplo local](primeiros-passos.md) na porta 8765. As opções abaixo
funcionam com `verify` e `run`. Uma nova chamada cria outra sessão. Confira
primeiro `japu --version` e `japu doctor`. Sem terminal, o
[modo MCP](mcp.md) oferece `checks` e `failures_only`.

## Comparar antes e depois

```sh
japu verify http://127.0.0.1:8765/ --json > antes.json
japu verify http://127.0.0.1:8765/index.html --diff antes.json
```

A segunda rota ativa o defeito proposital. `+` indica linhas novas e `-`,
linhas ausentes. O código 1 vem da falha atual. O comparador textual ignora
ordem e multiplicidade de linhas iguais. Para comparar uma correção real,
use a mesma rota, navegador, jornada e opções nas duas versões. Tempos e
contagens de rede podem variar. Guarde apenas bases locais confiáveis:
`inspect` pode conter dados da página. Bases filtradas ou truncadas são recusadas.

```sh
japu verify http://127.0.0.1:8765/ --json --failures-only --tokens 512
```

O JSON inclui `schema`, `status`, `exit`, `lines`, `filtered` e `truncated`.
Exija `PASS` e saída 0. Uma execução incompleta retorna 2; nesse caso o
JSON de erro é reduzido e a explicação vai para stderr. `--failures-only`
omite linhas de sucesso e preserva avisos. `--tokens N` limita stdout de
forma conservadora a N **bytes UTF-8** (mínimo 128), incluindo a quebra
final. É um teto para tokenizadores BPE por byte, sem estimar o custo do
prompt do agente. O Japu remove linhas inteiras e mantém o veredito.

## Verificações adicionais

```sh
japu verify http://127.0.0.1:8765/ --axe --links --metrics
```

Essas opções também funcionam com `audit`. Rodam uma vez, após as ações e
antes dos redimensionamentos. A ordem é métricas, links e axe.

- `--axe` executa o [axe-core](https://github.com/dequelabs/axe-core)
  4.14.1 localmente. Violações reprovam `verify` e `run`. Mostra até dez
  regras e contagens. Casos inconclusivos, teclado e leitores de tela
  precisam de revisão humana. O motor é instalado separadamente (MPL-2.0).
- `--links` testa até 32 destinos únicos por `HEAD`, sem credenciais, da
  mesma origem. Use apenas com permissão para essas requisições extras.
  Ignora links externos, URLs com query e downloads. Verifica fragmentos da
  página atual no DOM. `#N` é a posição na lista `a[href]`, começando em 1.
  HTTP 405 pode significar que o servidor só aceita GET. Status 0 indica
  ausência de resposta; redirecionamentos não são seguidos. A coleta de rede
  inclui essas sondagens. O relatório é parcial quando há links ignorados.
- `--metrics` consulta a API Performance do navegador. TTFB, carregamento,
  FCP e LCP são tempos em ms; CLS mede instabilidade visual. INP é uma
  aproximação a partir das interações disponíveis no buffer de eventos.
  Sem dados suficientes aparece `n/a`. São medições de laboratório até
  aquele instante, sensíveis ao navegador e à máquina. Não representam o
  percentil 75 de [Core Web Vitals em campo](https://web.dev/articles/vitals)
  e não alteram o resultado.

## Evidência visual sob demanda

```sh
japu verify http://127.0.0.1:8765/ --screenshot celular.png
```

Somente com solicitação explícita, grava o último viewport (390×844 após
uma auditoria responsiva completa), sem sobrescrever arquivos. Se um `expect`
falhar antes da auditoria, a captura mostra a tela da falha. O PNG é privado
(modo 0600), pode conter dados pessoais e não passa pela sanitização textual.
Não versione imagens ou relatórios de sessões reais.
