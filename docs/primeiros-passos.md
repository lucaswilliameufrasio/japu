# Primeiros passos: teste um formulário com o Japu

Você vai preencher um nome, conferir a resposta e descobrir por que o mesmo
formulário pode falhar só no celular. O exemplo funciona em memória e não
salva dados. Você precisa de Python 3 e da [instalação do Japu](../README.md#instalação).

## 1. Sirva o exemplo

Abra um terminal na raiz do repositório e execute:

```sh
python3 -m http.server 8765 --bind 127.0.0.1 --directory examples/formulario
```

Quando aparecer `Serving HTTP on 127.0.0.1 port 8765`, deixe esse terminal
aberto. Se a porta estiver em uso, escolha outra e ajuste todas as URLs abaixo.

## 2. Confira a página inicial

Em outro terminal, também na raiz do repositório, execute:

```sh
export PATH="$PWD/target/release:$PATH"
japu doctor
japu verify http://127.0.0.1:8765/
```

O exemplo usa Firefox. Para usar Brave, por exemplo, substitua `japu` por
`japu --browser brave` em cada comando. Se `doctor` acusar bloqueio de TCP
local, pare: o navegador precisa se comunicar com o servidor. Use um ambiente
autorizado para testes locais.

Saída observada no Firefox (o número de requisições pode variar):

```text
1440x900 OK
768x1024 OK
390x844 OK
HTTP=200 requisições=1 falhas=0 console=0 JS=0
PASS
```

Até aqui, o Japu examinou a página sem acionar o botão **Salvar**.

## 3. Teste o envio

```sh
japu run http://127.0.0.1:8765/ <<'JSON'
[
  ["fill", "#name", "Ana"],
  ["click", "#submit"],
  ["expect", "#result", "Olá, Ana"]
]
JSON
```

`fill` preenche o campo, `click` envia o formulário e `expect` procura
o trecho **Olá, Ana** na resposta visível por até três segundos. Procure
`1 fill`, `2 click`, `3 expect` e, após as medições, `PASS` (código 0).
Se a expectativa falhar, a jornada termina com `FAIL` antes das medições.

## 4. Reproduza uma falha no celular

Abra explicitamente `/index.html`. Nesse caminho, o
[exemplo](../examples/formulario/index.html) ativa uma regra de CSS que
impõe largura mínima de 500 px ao formulário em telas de até 480 px.

```sh
japu verify http://127.0.0.1:8765/index.html
```

Trecho da saída esperada no Firefox:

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

O código 1 é esperado. O servidor entregou a página, mas faltaram 110 px
para acomodar o formulário em 390 px. Os seletores apontam para o formulário,
o campo e o botão. Para localizar um deles, abra essa URL no navegador,
ajuste a largura para 390 px e cole o seletor na busca do inspetor de elementos.

## 5. Confira a versão sem a largura mínima

```sh
japu verify http://127.0.0.1:8765/
```

Espere `PASS` e código 0. Encerre o servidor com `Ctrl+C` no primeiro terminal.

## Leve o teste para sua aplicação

Inicie o servidor de desenvolvimento do seu projeto e troque a URL pela
rota local que vai testar. Use `japu inspect URL` para conhecer os controles
e procure seletores CSS únicos no HTML. Adapte os três passos do exemplo
e salve apenas a lista JSON em `jornada.json`. Execute com dados fictícios:

```sh
japu run http://localhost:3000 < jornada.json
```

Cada execução começa com uma sessão nova. Inclua as ações necessárias para
chegar à tela que deseja conferir. Escolha uma resposta que só apareça após
a ação, para que o teste detecte um botão que deixou de funcionar.
