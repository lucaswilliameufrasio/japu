# Continuação no Mac: macOS e Safari

**Estado da versão 0.2.0: bloqueado por isolamento.** A CLI suporta Linux GNU.
O Bubblewrap usa namespaces do Linux. O `agent-browser` 0.45.1 tem um
provedor Safari, mas rejeita `--allowed-domains` nesse provedor. O suporte
a Safari exige resolver os dois pontos. Não remova as proteções para obter
um teste verde. A fórmula do Homebrew desta versão é para Linux.

## 1. Inventário no Mac, sem mudar permissões

Na raiz do clone, registre arquitetura, versões e opções do motor:

```sh
uname -m
sw_vers
rustc --version
cargo --version
safaridriver --version
npm view agent-browser@0.45.1 optionalDependencies
```

Verifique a distribuição nativa para a arquitetura encontrada e confira
`agent-browser --help` (opções `--provider` e `--allowed-domains`).
Confirme também se a versão atual do motor já aceita as duas opções juntas.
Não habilite automação remota nem altere o perfil pessoal nessa fase.

## 2. Pendências de implementação

- [ ] Separar `src/browser.rs` em implementações por plataforma. Preservar
  o caminho Linux, incluindo validação do processo interno e limpeza ao sair.
- [ ] Escolher e testar isolamento nativo que proteja pasta pessoal, chaves,
  variáveis, sockets, cookies e perfil real, inclusive no processo do Safari.
  Se isso exigir uma VM isolada, documentar como disponibilizar o servidor
  de teste dentro dela. Falhar com código 2 se a proteção não for comprovada.
- [ ] Restringir navegação e subrecursos ao host local autorizado, inclusive
  redirecionamentos. Validar antes de abrir a primeira página. A validação
  da URL inicial em `src/main.rs` sozinha é insuficiente.
- [ ] Substituir a dependência de GNU `timeout` por um limite equivalente
  para todo o grupo de processos. Verificar término normal, interrupção e timeout.
- [ ] Só então integrar `--browser safari`, `doctor`, distribuição por
  arquitetura e Homebrew. Confirmar com o responsável pelo Mac antes de
  qualquer mudança de permissão do Safari.

## 3. Critérios de aceite no Mac

Use o [formulário local](primeiros-passos.md) quando a proteção estiver pronta.
Estes comandos são critérios futuros e falham na versão atual:

```sh
japu --browser safari doctor
japu --browser safari verify http://127.0.0.1:8765/ --json
japu --browser safari verify http://127.0.0.1:8765/index.html
japu --browser safari run http://127.0.0.1:8765/ <<'JSON'
[["fill","#name","Ana"],["click","#submit"],["expect","#result","Olá, Ana"]]
JSON
```

Esperado: diagnóstico OK, `PASS`/0, `FAIL`/1 por overflow e `PASS`/0.
Confirme os três tamanhos, rede, console, exceções, axe, PNG sob demanda e
métricas disponíveis. Rejeite medições ausentes em vez de fabricar um PASS.
Teste duas sessões simultâneas, ausência de processos residuais, isolamento
com dados fictícios e bloqueio de saída com um segundo host local controlado.
Registre SHA, máquina, versões, códigos e limitações antes de anunciar suporte.
