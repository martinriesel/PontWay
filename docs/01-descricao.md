# O que é o PontWay

**Status:** rascunho para revisão · **Revisão:** 2 · **Data:** 2027-01-01

Marcas usadas: **[C]** confirmado pelo dono do projeto · **[P]** proposta, ainda sem aprovação.

## 1. Em uma frase

O PontWay permite que um assistente de IA, rodando em qualquer lugar, use ferramentas e pastas dos seus computadores, limitado ao que você autorizou para aquele assistente.

## 2. O problema

Assistentes como o LibreChat costumam rodar num servidor. Os programas e arquivos úteis estão no PC do escritório, no notebook ou no NAS. Hoje há três obstáculos:

1. **Alcance:** o servidor não consegue acessar um computador atrás de um roteador ou firewall.
2. **Trabalho repetido:** é preciso configurar cada programa em cada assistente.
3. **Permissão:** conectar as máquinas não define quem pode usar o quê.

Já existem produtos que resolvem o primeiro. O PontWay se justifica pelos outros dois.

## 3. Para quem

Qualquer pessoa que queira usar, a partir de um assistente remoto, os MCPs que rodam no seu computador. **[C]** O público é o destino; os primeiros testes serão com poucos convidados. **[P]**

Dois perfis principais:

- **Pessoas** com um assistente próprio que querem usar os programas do seu PC.
- **Empresas** com vários usuários no mesmo assistente, cada um com acesso só ao que é seu.

## 4. Como a pessoa usa

1. Instala o PontWay no computador.
2. Escolhe o que compartilhar: uma pasta, um programa, algumas ferramentas.
3. Liga o computador ao assistente, criando um **vínculo**.
4. Cadastra **um único MCP** no assistente. Ao adicionar outro computador, não cadastra outro MCP.
5. Conversa normalmente. O assistente só enxerga o que foi liberado.
6. Pode revogar um vínculo sem afetar os demais.

**Exemplo:** pelo celular, Ana pede ao LibreChat para ler um relatório que está no PC do escritório. Bruno usa o mesmo LibreChat, mas não vê a pasta de Ana. Se uma chamada em nome de Bruno tentar abrir o arquivo pelo caminho exato, o PC recusa.

## 5. Como funciona

```text
 Assistente            Conector              Agente                Recurso
 (ex.: LibreChat) ---> (ao lado do     ===>  (no computador  --->  pasta, programa
                        assistente)           do usuário)          ou MCP local
                            \                   /
                             \                 /
                           Servidor PontWay
                    (apresenta as máquinas entre si)

 --->  chamada MCP     ===>  canal cifrado, direto ou por relay
```

| Peça | O que faz | O que não faz |
|---|---|---|
| **Agente** | Roda no computador do usuário, publica o que foi liberado e **decide cada chamada** | Não confia numa chamada só porque veio da rede |
| **Conector** | Apresenta um único MCP ao assistente e leva a chamada à máquina certa | Não é a barreira final de segurança |
| **Servidor** (fase 3) | Cadastra máquinas, ajuda uma a achar a outra e informa revogações | Não conhece em forma legível quais programas você tem |
| **Relay** | Repassa dados cifrados quando não há caminho direto | Não lê o conteúdo |

No primeiro teste não há servidor PontWay: com um computador e um conector, as chaves são trocadas manualmente. **[C]**

**Caminho de uma chamada:**

1. O assistente chama uma ferramenta no conector, com a credencial do usuário.
2. O conector identifica o vínculo por essa credencial, nunca por algo que o modelo escreveu.
3. A chamada segue pelo canal cifrado até o agente.
4. O agente confere a credencial e a permissão. Sem permissão, recusa.
5. O agente executa e devolve o resultado. Com a máquina desligada, o assistente recebe um aviso claro.

## 6. Princípios

1. **Quem decide é a máquina de destino.** Esconder uma ferramenta da lista não basta. **[C]**
2. **Nada é compartilhado por padrão.** **[P]**
3. **Sem identidade válida, a chamada é recusada.** Não existe conta padrão. **[C]**
4. **Neutro:** funciona com assistentes de fornecedores diferentes. **[P]**
5. **Código aberto e instalável por conta própria,** sem depender de um serviço oficial. **[C]**
6. **O servidor sabe o mínimo possível.** **[C]**
7. **Sem terminal genérico:** não há ferramenta para rodar qualquer comando. **[C]** Gravar arquivos ainda pode levar à execução de código; isso exige proteção própria. O MCP do Blender também traz uma ferramenta que roda código Python; ela fica bloqueada no primeiro teste (ver decisões em aberto).

## 7. O que o PontWay não é

- Não é uma VPN de uso geral.
- Não é um assistente nem um modelo de IA.
- Não é acesso remoto à tela do computador.
- Não protege contra um administrador mal-intencionado na própria máquina.
- Não impede abuso se o conector for invadido: ele vê as credenciais e os dados que passam por ali. O desenho deve reduzir esse dano.

## 8. Caminho até a primeira versão

| Fase | Pergunta que responde | Entrega |
|---|---|---|
| 0. Referência **[P]** | O que falta se eu usar só ferramentas prontas, como Tailscale? | Lista do que o PontWay precisa acrescentar |
| 1. Blender, leitura **[C]** | O LibreChat no servidor consegue ler a cena aberta no Blender do PC? | Conector em container e cliente simples no Windows |
| 2. Isolamento **[P]** | Dois usuários no mesmo MCP ficam realmente separados? | Um vínculo por usuário, conferido no computador |
| 3. Servidor PontWay **[C]** | Uma pessoa consegue ligar o computador com um código, sem trocar chaves à mão? | Container do servidor, pareamento e revogação |
| 4. Blender, criação **[P]** | Dá para criar e alterar objetos com risco controlado? | Regra aprovada para execução de código |
| 5. Pastas locais **[P]** | O assistente usa uma pasta liberada, e só ela? | Leitura primeiro; escrita reversível depois |

```text
Fase 1:  LibreChat -> conector (container) -> Iroh -> cliente Windows -> MCP do Blender -> Blender
```

O Iroh é o primeiro transporte a testar. **[C]** As fases 1 e 2 usam só cenas e dados fictícios.

**Fora da primeira versão:** outros programas além do Blender, outros assistentes além do LibreChat, macOS e Linux, loja de integrações, login social, planos pagos e interface completa.

## 9. Como saber se deu certo

| ID | Fase | Situação | Resultado esperado | Como verificar |
|---|---|---|---|---|
| AC-001 | 1 | Um objeto com nome aleatório é criado no Blender e o usuário pede ao LibreChat para descrever a cena | A resposta traz esse nome, sem porta do Windows aberta na internet | Teste pelo LibreChat e varredura de portas autorizada |
| AC-002 | 2 | Ana e Bruno usam o mesmo MCP | Cada um lista só o que é seu | Teste com dois usuários |
| AC-003 | 2 | Uma chamada de Bruno usa o nome exato de uma ferramenta de Ana | O **agente** recusa, e a recusa fica registrada nele | Teste automático direto no agente |
| AC-004 | 2 | O vínculo de Ana é revogado no agente | A chamada seguinte de Ana é recusada; a de Bruno funciona | Teste automático |
| AC-005 | 1 | O computador está desligado ou o Blender está fechado | O assistente recebe "indisponível" em até 10 segundos (valor proposto) | Teste com o agente parado e com o Blender fechado |
| AC-006 | 5 | Pedem um arquivo fora da pasta liberada | O agente recusa e não revela o conteúdo | Teste automático no Windows |
| AC-007 | 1 | O conector chama pelo nome exato uma ferramenta do Blender não liberada, como a que roda código | O **agente** recusa e o Blender não muda | Teste automático direto no agente |

## 10. Suposições a confirmar

- As pessoas aceitam instalar um agente em cada computador.
- O isolamento por usuário vale o esforço frente às ferramentas prontas. A fase 0 ajuda a responder.
- A versão do LibreChat em uso guarda uma credencial separada por usuário. A documentação oficial diz que sim; falta testar.

## 11. Decisões

**Tomadas em 2027-01-01:**

- Público: qualquer pessoa.
- Objetivo principal: usar MCPs locais a partir de assistentes remotos.
- Primeiro teste: LibreChat no servidor com o MCP do Blender no Windows.
- Um único repositório para conector, cliente, protocolo e servidor.
- O servidor PontWay fica para a fase 3.

**Em aberto:**

1. **Execução de código no Blender:** criar exceção ao princípio 7? Proposta: só por escolha do dono, no próprio computador, com aviso, prazo curto e registro. Não bloqueia a fase 1.
2. **Licença:** definir antes de abrir o código ou aceitar contribuições.
3. **Tecnologia:** proposta de TypeScript para o teste; a do cliente final será decidida depois.
