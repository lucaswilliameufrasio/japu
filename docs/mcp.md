# Modo MCP opcional

`japu mcp` inicia um servidor [MCP](https://modelcontextprotocol.io/) por
stdio (JSON-RPC 2.0, uma mensagem por linha). Serve para harnesses **sem
acesso ao terminal**. Quando o agente consegue rodar comandos, prefira a CLI
com a [skill](../skills/japu/SKILL.md): as definições de ferramentas MCP
entram no contexto de toda sessão, mesmo quando o Japu não é usado, e a CLI
oferece todas as opções.

## Ferramentas

| Ferramenta | Argumentos | Equivale a |
|---|---|---|
| `doctor` | `browser?` | `japu doctor` |
| `verify` | `url`, `browser?`, `checks?`, `failures_only?` | `japu verify URL` |
| `run` | `url`, `steps`, `browser?`, `checks?`, `failures_only?` | `japu run URL < steps.json` |

`browser` aceita `firefox`, `brave`, `chromium` ou `chrome`. `checks` aceita
`axe`, `links` e `metrics` (`links` faz requisições `HEAD` extras). `steps`
usa o mesmo formato da CLI, por exemplo
`[["fill","#name","Ana"],["click","#submit"],["expect","#result","Olá, Ana"]]`.

A resposta de `tools/list` tem cerca de 1,1 KB (1130 bytes na versão atual).
`inspect`, `audit`, `--json`, `--tokens`, `--diff` e `--screenshot` ficam
fora do MCP: use a CLI para eles.

Cada chamada executa o próprio binário como um processo da CLI, sem shell,
com o mesmo isolamento (Bubblewrap no Linux, Seatbelt no macOS) e o mesmo
texto de saída. O servidor valida
os argumentos antes, atende uma chamada por vez e encerra o processo após
180 s. `isError` vale `true` quando a saída não é 0: com `FAIL` no fim, é um
achado; com `ERROR exit=N`, a execução ficou incompleta.

## Configuração

Use o caminho absoluto se `japu` não estiver no `PATH` do harness.

OpenCode (`opencode.json`), desligado por padrão; ative em `/mcps` quando precisar:

```json
{
  "mcp": {
    "japu": { "type": "local", "command": ["japu", "mcp"], "enabled": false }
  }
}
```

Claude Code:

```sh
claude mcp add japu -- japu mcp
```

Codex (`~/.codex/config.toml`):

```toml
[mcp_servers.japu]
command = "japu"
args = ["mcp"]
```

Para conferir sem harness:

```sh
printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"tools/list"}' | japu mcp
```

O teste `python3 tests/mcp.py` cobre inicialização, `tools/list`, `doctor`,
`verify` e `run` com aprovação e reprovação.
