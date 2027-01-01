1. Corrigida a leitura dos índices da ISO: o DISM em português devolvia o acento de "Índice" quebrado e o PlumaISO achava zero edições. Agora a leitura força UTF-8, pede a saída do DISM em inglês e reconhece o rótulo mesmo quebrado.
2. Comparar ISOs não mostra mais "0 diferenças" quando a leitura falha: o erro aparece na tela, no detalhe e no status, sem fingir comparação pronta.
3. Depois de comparar, as categorias Aplicativos, Recursos, Componentes, Pacotes e Serviços mostram os itens reais lidos da ISO original, com Ativar, Desativar, Remover e Manter.
4. Título, detalhe e status não ficam mais sobrepostos ao trocar de categoria: a janela repinta o fundo antes de desenhar o texto novo.
5. Leitura vazia do DISM vira erro claro em vez de lista vazia. Nada dentro das ISOs é alterado: comparação continua somente leitura.
