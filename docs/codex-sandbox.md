# Codex sandbox e TCP local

## Resultado observado

No ambiente Linux testado em 2026-12-19, o sandbox padrão do Codex bloqueou
sockets TCP, inclusive em loopback. O Japu relata isso antes de abrir o
navegador e retorna código 2; não há fallback fora do isolamento.

```sh
codex sandbox -- python3 -c 'import socket; socket.socket(socket.AF_INET, socket.SOCK_STREAM)'
# PermissionError: [Errno 1] Operation not permitted

japu doctor
# japu: TCP local bloqueado pelo ambiente; navegador indisponível
# japu: Não foi possível concluir a execução

japu verify http://127.0.0.1:8765/ --json
# {"schema":1,"status":"ERROR","exit":2}
```

O teste foi repetido com o binário 0.2.0 em `codex sandbox`; a criação do
socket falhou antes de qualquer página ser carregada. `japu doctor` também
falha com código 2 do lado de fora do sandbox quando o bloqueio é imposto por
outro mecanismo de sandbox do terminal.

## Por que o Japu não contorna isso

O motor (`agent-browser`) conversa por um socket local com o navegador, e o
próprio navegador abre conexões TCP para o servidor de teste e para o DevTools.
Sem sockets em loopback não há como abrir a página nem medir o layout. Alterar
permissões, desligar o sandbox, usar rede do host ou embutir um navegador sem
sockets seriam mudanças de segurança fora do escopo do Japu.

## Como validar sem enfraquecer o sandbox

- Execute o Japu em uma sessão comum autorizada para testes locais, fora do
  `codex sandbox`, ou peça ao responsável pelo ambiente para permitir apenas o
  necessário em loopback e para os processos do navegador. Registre a mudança
  de política separadamente.
- Alternativa de menor privilégio: rode o Codex e o Japu em uma máquina virtual
  ou contêiner descartável com o servidor de teste e o navegador dentro dela,
  onde o loopback seja permitido sem expor a máquina hospedeira.
- Use o Japu como CLI independente (`japu ...`) nessa sessão; ele não exige
  MCP, perfil ou troca de permissões do harness.
- Se nenhuma dessas opções for autorizada, pare e reporte `doctor` com código
  2. Não trate um `FAIL` ausente como `PASS`.

Limites: o nome exato das permissões do sandbox varia entre versões do Codex.
Confirme os comandos na versão instalada antes de documentar uma exceção
permanente.
