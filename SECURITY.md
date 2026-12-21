# Política de segurança

## Versões suportadas

Correções de segurança são aplicadas à branch `main` atual. Se você usa um
commit antigo ou um fork, verifique se o problema ainda existe na `main` antes
de relatar.

## Como relatar uma vulnerabilidade

Não publique detalhes exploráveis em uma issue pública. Use o relato privado
de vulnerabilidades do GitHub do repositório, quando disponível, ou contate o
mantenedor por um canal privado já conhecido.

Inclua, quando possível:

- commit ou versão do Japu e forma de instalação;
- sistema operacional, versão do navegador, Bubblewrap ou Seatbelt e
  agent-browser;
- passos mínimos para reproduzir, com um servidor local próprio e dados
  fictícios;
- impacto observado e eventuais mitigações;
- uma prova de conceito sem segredos, tokens, cookies, conteúdo de `.env*` ou
  dados pessoais.

## Escopo

O Japu se propõe a abrir páginas locais confiáveis em um navegador isolado e a
produzir diagnósticos em texto sem expor detalhes sensíveis. São considerados
vulnerabilidades do projeto:

- falha no isolamento que permita ao navegador ou à página acessar a pasta
  pessoal, o projeto, sockets do usuário ou arquivos fora das áreas
  permitidas pelo isolamento;
- acesso HTTP fora de `localhost`/`127.0.0.1` ou contorno das restrições de
  credenciais, query e fragmento na URL;
- persistência inesperada entre sessões, como perfil, diretório temporário ou
  socket deixado para trás;
- vazamento de URLs, cabeçalhos, mensagens brutas, nomes acessíveis sensíveis
  ou variáveis de ambiente nos diagnósticos;
- injeção ou execução de comandos a partir de argumentos, do JSON de passos ou
  do conteúdo da página;
- falha ao encerrar o navegador ou ao limpar a sessão descartável;
- consumo desproporcional de tempo ou memória causado por entradas ou páginas
  sem os limites esperados.

Ficam fora do escopo:

- vulnerabilidades no Firefox, Brave, Chromium, Bubblewrap, Seatbelt, no
  kernel, no agent-browser ou no sistema operacional que não sejam causadas por
  uso incorreto do Japu; relato ao fornecedor correspondente;
- um servidor ou uma aplicação local maliciosa com acesso ao próprio ambiente:
  o Japu é destinado a aplicações locais confiáveis e não substitui firewall,
  contêiner ou controle de acesso do host;
- dados sensíveis fornecidos de propósito em campos de formulário: valores de
  `fill` e comandos semelhantes podem aparecer nos argumentos do processo do
  motor; use apenas dados fictícios;
- qualidade visual, auditoria WCAG completa e testes de jornada, que são
  limitações documentadas e não vulnerabilidades.
