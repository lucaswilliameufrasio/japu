# Símbolo do Japu

O [SVG](japu.svg) mostra a ave de perfil. A cauda longa e o bico definem a
silhueta. Use o símbolo em uma cor, com 16 unidades de margem externa para
cada 128 de largura. O SVG usa `prefers-color-scheme` para fundos escuros.

Construção livre, descrita em [japu.json](japu.json). Resultado do verificador:

```text
pass  freehand: Perfil de ave com cauda longa e recorte da asa. Margem externa livre mínima de 16 unidades para o símbolo de 128.
```

Revisão em 32 e 256 px: silhueta escura sobre branco e versão branca sobre
fundo escuro, rasterizadas com resvg-js 2.6.2. O recorte da asa perde detalhe
no tamanho menor; preserve a forma externa.
