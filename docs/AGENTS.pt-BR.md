# Guia de agentes para ssh-cli


> Corte o desperdício de RAM e mantenha o SSH em vários hosts sob controle do agente.

- Leia este documento em [Inglês (en)](AGENTS.md)
- Combine com [../INTEGRATIONS.pt-BR.md](../INTEGRATIONS.pt-BR.md) e [../skills/ssh-cli-pt/SKILL.md](../skills/ssh-cli-pt/SKILL.md)
- Linha de produto: 0.5.7
- Este guia é um híbrido: uma abertura persuasiva que vende o modelo, depois um contrato imperativo a partir da seção Contrato do agente
- Descubra a superfície viva com `ssh-cli commands`, `ssh-cli schema` e `ssh-cli doctor` (alias raiz de `vps doctor`)
- `ssh-cli --help` imprime os exit codes em `Exit status:` e `Examples:` copiáveis sem custo de rede, e o `--help` das 48 folhas acrescenta ao menos um exemplo em cada enquanto o `-h` continua curto


## Por quê

### Troque processos SSH Node de longa duração por um binário que morre após rodar
- Processos SSH persistentes de longa duração queimam RAM enquanto seguram sockets ociosos
- Um host por processo daemon multiplica a contagem de processos para N servidores
- Um único binário Rust de interface de linha de comando (CLI) com armazenamento XDG Base Directory (XDG) para vários hosts elimina essa proliferação
- Agentes ganham JSON determinístico e sysexits sem custo extra de protocolo


## Economia

### Meça o ganho operacional
- Toda chamada inicia, responde e termina, então nenhum processo fica residente entre as chamadas, e `ssh-cli --version` confere a instalação sem nenhuma chamada de rede
- A memória do processo volta ao sistema após cada comando
- Não há custo de ambiente Node nem processo gerenciador SSH permanente
- Uma instalação serve Claude Code, Cursor, Windsurf, Codex e agentes de shell


## Soberania

### Mantenha credenciais e confiança de host locais
- Os hosts vivem no XDG sem proliferação de `.env`
- Prefira chaves privadas e segredos por stdin a senhas coladas no chat
- Os segredos são cifrados em repouso com ChaCha20-Poly1305, e o primeiro segredo guardado cria a chave primária sozinho a menos que você passe `--allow-plaintext-secrets`, então gerencie essa chave com `secrets status`, `secrets init` e `secrets reencrypt`
- O `known_hosts` de confiança no primeiro uso (TOFU) dificulta um ataque silencioso de intermediário
- A elevação pode ser desligada sempre que um fluxo precisa ficar sem privilégio
- O diretório de configuração nasce 0700 e o conjunto de caracteres do nome de host bloqueia truques de terminal e metacaracteres de shell
- PROIBIDO: registrar em log a chave primária, senhas de host ou segredos decifrados


## Superpoderes para agentes de IA
- Uma chamada, um objeto JSON, um exit code: sem raspar tela, sem prosa para adivinhar
- Prova de onde rodou: `target_resolved` e `target_source` voltam em toda chamada de um host
- Frota em um processo: `--all`, `--hosts` e `--tags` rodam sessões concorrentes limitadas
- Ensaio antes do risco: `--dry-run` pré-visualiza oito operações e ecoa o alvo
- Economia de tokens: oito flags de redução cortam o payload antes de ele ser serializado, o que também corta custo e latência
- Menos erros e alucinações: códigos de saída tipados, `error_code`, `retryable`, `commands` e `schema` substituem a memória e a adivinhação
- Menor tempo do pedido à conclusão: `--step` reaproveita uma sessão e as frotas rodam em paralelo, então o agente vai do pedido à prova mais rápido
- Mudança segura: troque a autenticação, renomeie e limpe campos em uma chamada, com `updated` como recibo
- Autodescritivo: `commands --json` publica todo argumento e `schema` publica todo formato de saída


## Agentes e orquestradores compatíveis
- Claude Code com o pacote de skill incluído
- Cursor com ferramentas de shell ou de agente
- Ferramenta de shell do Windsurf
- Ferramenta de shell do Codex CLI
- Ferramenta de shell do OpenCode
- Aider, Continue, Gemini CLI, OpenHands e bash ou zsh genéricos


## Inventário de comandos (árvore completa)
- As 48 folhas estão escritas por inteiro, não em notação de chaves
- Um agente que busca por `tls acme account create` precisa achar esse texto exato
- Descubra a mesma árvore em tempo de execução com `ssh-cli commands` (`event: "commands"`)

| Superfície | Comandos |
| --- | --- |
| `vps` | `ssh-cli vps add` `ssh-cli vps list` `ssh-cli vps remove` `ssh-cli vps rename` `ssh-cli vps edit` `ssh-cli vps show` `ssh-cli vps path` `ssh-cli vps doctor` `ssh-cli vps export` `ssh-cli vps import` |
| Sessão | `ssh-cli connect` |
| Exec | `ssh-cli exec` `ssh-cli sudo-exec` `ssh-cli su-exec` |
| `scp` | `ssh-cli scp upload` `ssh-cli scp download` (somente arquivos regulares) |
| `sftp` | `ssh-cli sftp upload` `ssh-cli sftp download` `ssh-cli sftp ls` `ssh-cli sftp mkdir` `ssh-cli sftp rmdir` `ssh-cli sftp rm` `ssh-cli sftp stat` `ssh-cli sftp rename` |
| Rede | `ssh-cli tunnel` (quatro modos: local, `--reverse`, `--socks5`, `--remote-socket`) `ssh-cli health-check` |
| `secrets` | `ssh-cli secrets status` `ssh-cli secrets init` `ssh-cli secrets reencrypt` |
| Descoberta | `ssh-cli completions` `ssh-cli commands` `ssh-cli schema` `ssh-cli doctor` (alias raiz de `ssh-cli vps doctor`) |
| `locale` | `ssh-cli locale show` `ssh-cli locale set` `ssh-cli locale clear` |
| `tls` | `ssh-cli tls provider` `ssh-cli tls paths` |
| `tls mtls` | `ssh-cli tls mtls list` `ssh-cli tls mtls import` `ssh-cli tls mtls show` `ssh-cli tls mtls remove` |
| `tls acme` | `ssh-cli tls acme account create` `ssh-cli tls acme account show` `ssh-cli tls acme issue` `ssh-cli tls acme complete` `ssh-cli tls acme status` `ssh-cli tls acme list` |

### Argumentos e opções de cada comando
- `<X>` é um argumento obrigatório, `[X]` é um opcional, `...` aceita vários, e deixar de fora uma opção marcada como obrigatória sai com 2
- O conjunto de autenticação é `--password`, `--password-stdin`, `--key`, `--key-passphrase`, `--key-passphrase-stdin`, `--use-agent` e `--agent-socket`, e uma linha que diz "conjunto de autenticação" aceita as sete
- Todo comando também aceita as 27 flags globais, listadas abaixo nas seções de flags globais, de redução de payload e de recusa e ensaio
- O tipo e o significado de cada opção estão em [HOW_TO_USE.pt-BR.md](HOW_TO_USE.pt-BR.md)
- Sem argumento e sem opção própria: `ssh-cli vps path`, `ssh-cli secrets status`, `ssh-cli secrets reencrypt`, `ssh-cli commands`, `ssh-cli locale show`, `ssh-cli locale clear`, `ssh-cli tls provider`, `ssh-cli tls paths`, `ssh-cli tls mtls list`, `ssh-cli tls acme account show` e `ssh-cli tls acme list`
- `ssh-cli vps add`: `--name`, `--host` e `--user` obrigatórias, `--port`, `--timeout`, `--max-command-chars`, `--max-output-chars`, `--max-chars`, `--sudo-password`, `--sudo-password-stdin`, `--su-password`, `--su-password-stdin`, `--disable-sudo`, `--tag`, `--tls`, `--tls-sni`, `--tls-client-cert`, `--tls-client-key`, `--tls-ca`, `--check` e o conjunto de autenticação
- `ssh-cli vps list`: `--tag`
- `ssh-cli vps remove <NAME>`: sem opção própria
- `ssh-cli vps rename <NAME> <NEW_NAME>`: sem opção própria
- `ssh-cli vps edit <NAME>`: `--name`, `--host`, `--port`, `--user`, `--timeout`, `--max-command-chars`, `--max-output-chars`, `--max-chars`, `--sudo-password`, `--sudo-password-stdin`, `--su-password`, `--su-password-stdin`, `--disable-sudo`, `--enable-sudo`, `--tls`, `--no-tls`, `--tls-sni`, `--tls-client-cert`, `--tls-client-key`, `--tls-ca`, `--tag`, `--clear-tags`, `--no-key`, `--no-agent-socket`, `--clear-sudo-password`, `--clear-su-password`, `--no-tls-sni`, `--no-tls-client-cert`, `--no-tls-client-key`, `--no-tls-ca` e o conjunto de autenticação
- `ssh-cli vps show <NAME>`: sem opção própria
- `ssh-cli vps doctor` e o alias `ssh-cli doctor`: `--probe-ssh` e `--hosts`
- `ssh-cli vps export`: `--include-secrets`, `--output` (curta `-o`) e `--i-understand-secrets-on-stdout`
- `ssh-cli vps import`: `--file` obrigatória e `--allow-incomplete`
- `ssh-cli connect <NAME>`: sem opção própria
- `ssh-cli exec <VPS> <COMMAND>`, ou só `<COMMAND>` com `--all`, `--hosts`, `--tags` ou `--use-active`: também `--step`, `--timeout`, `--description` e o conjunto de autenticação
- `ssh-cli sudo-exec`: o mesmo que `ssh-cli exec`, mais `--sudo-password` e `--sudo-password-stdin`
- `ssh-cli su-exec`: o mesmo que `ssh-cli exec`, mais `--su-password` e `--su-password-stdin`
- `ssh-cli scp upload <VPS> <LOCAL>... <REMOTE>`, ou `<LOCAL> <REMOTE>` com `--all` ou `--hosts`: também `--src` e `--dest` no lugar dos caminhos, `--timeout` e o conjunto de autenticação
- `ssh-cli scp download <VPS> <REMOTE>... <LOCAL>`, ou `<REMOTE> <LOCAL>` com `--all` ou `--hosts`: também `--src` e `--dest` no lugar dos caminhos, `--timeout` e o conjunto de autenticação
- `ssh-cli sftp upload <VPS> <LOCAL>... <REMOTE>`: o mesmo que `ssh-cli scp upload`, mais `--recursive`
- `ssh-cli sftp download <VPS> <REMOTE>... <LOCAL>`: o mesmo que `ssh-cli scp download`, mais `--recursive`
- `ssh-cli sftp ls <VPS_NAME> <REMOTE>`: `--timeout` e o conjunto de autenticação
- `ssh-cli sftp mkdir <VPS_NAME> <REMOTE>`: `--timeout` e o conjunto de autenticação
- `ssh-cli sftp rmdir <VPS_NAME> <REMOTE>`: `--timeout` e o conjunto de autenticação
- `ssh-cli sftp rm <VPS_NAME> <REMOTE>`: `--timeout` e o conjunto de autenticação
- `ssh-cli sftp stat <VPS_NAME> <REMOTE>`: `--timeout` e o conjunto de autenticação
- `ssh-cli sftp rename <VPS_NAME> <FROM> <TO>`: `--timeout` e o conjunto de autenticação
- `ssh-cli tunnel <VPS_NAME> <LOCAL_PORT> [REMOTE_HOST] [REMOTE_PORT]`: `--timeout-ms` obrigatória, `--socks5`, `--remote-socket`, `--reverse`, `--bind`, `--i-accept-network-exposure` e o conjunto de autenticação
- `ssh-cli health-check [VPS_NAME]`: `--all`, `--hosts`, `--use-active`, `--timeout` e o conjunto de autenticação
- `ssh-cli secrets init`: `--keyring` e `--force`
- `ssh-cli completions <SHELL>`: sem opção própria
- `ssh-cli schema [NAME]`: sem opção própria
- `ssh-cli locale set <LOCALE>`: sem opção própria
- `ssh-cli tls mtls import`: `--name`, `--cert` e `--key`, todas obrigatórias
- `ssh-cli tls mtls show <NAME>`: sem opção própria
- `ssh-cli tls mtls remove <NAME>`: sem opção própria
- `ssh-cli tls acme account create`: `--contact` obrigatória, `--staging` e `--force`
- `ssh-cli tls acme issue`: `--domain` obrigatória, `--print-challenge`, sem a qual ele sai com 64, e `--staging`
- `ssh-cli tls acme complete`: `--domain` obrigatória
- `ssh-cli tls acme status`: `--domain`, opcional

### Comportamento das opções por tarefa
- `--max-command-chars` e `--max-output-chars` aceitam `0` ou `none` para ficar sem limite, e `--max-chars` é o nome antigo de `--max-command-chars`
- O Transport Layer Security (TLS) no registro do host é definido com `--tls`, `--tls-sni`, `--tls-client-cert`, `--tls-client-key` e `--tls-ca`, e `vps edit --no-tls` desliga de volta e apaga o SNI, os caminhos mTLS e a CA
- As quatro últimas saem 64 em um host com o TLS desligado, e um host guardado assim por uma versão antiga continua conectando sem TLS
- O SSH-over-TLS confia na lista embutida de CAs públicas, e o `--tls-ca <PATH>` troca essa lista, naquele host, pelas CAs de um arquivo PEM, enquanto o `--no-tls-ca` volta para as públicas
- Esse arquivo é conferido quando você o registra e lido de novo a cada conexão, então um ausente sai 66 e um sem certificado válido sai 64
- Com `--allow-plaintext-secrets` em um perfil sem chave, um segredo que começa com `sshcli-enc:` sai 64
- O ponto de acesso do agente é definido com `--use-agent` e `--agent-socket`, e limpo com `--no-agent-socket`
- `vps add --check` roda um `health-check` logo após registrar, então um registro quebrado aparece na gravação
- Quando essa checagem falha o host já está salvo, o `vps-added` não é impresso e `retryable` é `false`, então conserte o registro com `vps edit` e rode o `health-check`, porque repetir o `vps add` sai com 64 e `vps_duplicate`
- As flags de limpeza do `vps edit` são `--clear-tags`, `--clear-sudo-password`, `--clear-su-password`, `--no-key`, `--no-agent-socket`, `--no-tls-sni`, `--no-tls-client-cert`, `--no-tls-client-key` e `--no-tls-ca`
- `vps import --file <PATH>` lê arquivo TOML ou envelope `vps-export`, e `--allow-incomplete` aceita registros sem campos opcionais
- Uma identidade de TLS mútuo (mTLS) é importada com `tls mtls import --cert CERT --key KEY --name NAME`
- Uma conta do Automatic Certificate Management Environment (ACME) é criada com `tls acme account create --contact mailto:ops@example.com`, e `--staging` aponta para o diretório de testes
- `tls acme issue --domain NAME --print-challenge` abre o DNS-01 e imprime o desafio, e `--staging` mantém o pedido fora de produção
- O `tls acme issue` sai com 64 quando a conta é de outro servidor ou não registra nenhum, com `--staging` em uma conta de produção e sem ele em uma conta de testes, então troque antes a conta com `tls acme account create --force`, com `--staging` quando for esse o servidor que você quer
- Rode o `next_command` do JSON dele depois de publicar o registro DNS, ou na hora quando `dns_name` e `dns_value` vierem vazios
- O `tls acme complete` salva a chave privada antes de enviar o pedido, então repita-o depois de uma resposta perdida
- Os comandos `tls acme account create`, `tls acme issue` e `tls acme complete` obedecem ao `--timeout`, param em 120 segundos sem ele e encerram no primeiro sinal, e `--timeout 0` sai 64
- Quando a CA recusa o pedido, o `tls acme complete` sai 64 e o `message` traz o motivo da CA e o registro DNS TXT que ela esperava
- Um `tls acme account create` cortado pode deixar uma conta órfã na CA, e cada repetição cria outra
- O `tls mtls import` sai 64 quando a chave não é par do certificado
- O cofre do sistema é selecionado por `--use-keyring` ou por `secrets init --keyring`, e os dois resolvem a mesma entrada com escopo de perfil
- Esse cofre é o Keychain no macOS, o Credential Manager no Windows e o Secret Service por zbus no Linux, e um cofre que não responde a uma escrita sai 69 em vez de um sucesso falso
- A chave primária é resolvida nesta ordem: `--secrets-key-file`, o cofre do sistema quando `--use-keyring` está ativo, `secrets.key` no diretório de configuração e, por fim, uma entrada deixada por um `secrets init --keyring` anterior
- Com `--use-keyring`, um cofre que não responde sai 69 na gravação e nunca cria `secrets.key`, enquanto uma leitura abre os segredos guardados com o `secrets.key` e sai 69 quando não consegue
- Quando os segredos guardados estão cifrados e nenhum lugar tem a chave, o exit 65 quer dizer que o cofre respondeu sem ela e o exit 69 quer dizer que o cofre não respondeu, e em nenhum dos casos nasce uma segunda chave
- O `secrets status` e o `doctor` dizem `plaintext` enquanto houver um segredo guardado em claro, mesmo quando existe chave, e o `secrets reencrypt` conserta, e sem nenhum segredo guardado dizem como o próximo seria guardado
- Quando o cofre do sistema trava sem responder, um SIGINT, SIGTERM ou SIGHUP faz a CLI esperar até 4 segundos por ele e sair com o código do sinal, sem envelope JSON, e as senhas guardadas continuam abrindo
- Um perfil tem uma chave primária só, então o `secrets init` sai 64 quando já existe chave em qualquer um dos dois armazenamentos ou o cadastro já tem segredo cifrado, e o `--force` rotaciona e aposenta a outra fonte
- A troca mantém a chave nova em `secrets.key.next` até o cadastro ser salvo, então uma interrupção nunca perde os segredos. Nunca apague esse arquivo, porque ele pode ser a única chave que abre o cadastro, e rode `secrets init --force` de novo para terminar a troca
- No Linux e no macOS, quando o `config.toml` é um link seu, a gravação vai para o arquivo apontado e mantém o link, e sai 74 sem mudar nada quando esse arquivo não pode ser gravado ou é de outro usuário
- Essa gravação reescreve o arquivo inteiro, então os comentários dele somem e só o dono consegue lê-lo, como em qualquer cadastro
- Uma gravação pelo link também trava a pasta do arquivo verdadeiro, então um `config.toml.lock` aparece lá também, e chamadas por qualquer uma das pastas esperam uma pela outra
- O `secrets init --force` sai 64 quando o `secrets.key` é um link, ou quando o `config.toml` é um link e a pasta do arquivo verdadeiro tem outra `secrets.key`, então ponha o próprio arquivo da chave no lugar do link dela, ou apague essa outra chave, e só depois faça a troca
- Guardar a primeira senha por um link do `config.toml` também sai 64 quando a pasta do arquivo verdadeiro tem outra `secrets.key`, porque o cadastro deixaria de abrir por lá
- `kill -9` durante uma gravação do cadastro pode deixar o `config.toml.tmp` na pasta de configuração, e a próxima gravação o substitui sozinha
- `kill -9` durante a gravação da chave, de um export, de um arquivo TLS ou de um cadastro salvo por um link pode deixar um arquivo `.tmpXXXXXX` ao lado do arquivo gravado, com acesso só do dono, e nada o apaga, então apague-o à mão quando nenhum `ssh-cli` estiver rodando
- Um arquivo desses pode guardar uma chave, ou os hosts e usuários legíveis com as senhas cifradas, e as senhas ficam em claro quando já estavam assim no cadastro ou em um export JSON com `--include-secrets`
- Um `--secrets-key-file` que não existe sai 64 e um sem permissão de leitura sai 74 com `retryable` `false`, e um `secrets.key` que é pasta, é grande demais ou não é texto sai 64
- Com `--secrets-key-file` e `--force` o arquivo só é lido como a chave antiga, a chave nova vai para o perfil, e a chamada sai 64 quando outro `.toml` da mesma pasta usa essa chave
- `doctor --probe-ssh` prova a conexão SSH, e `--hosts <LIST>` limita o `doctor` ou o `health-check` a esse subconjunto, e no `doctor` sai com 64 sem o `--probe-ssh`
- `--description` envia um comentário de shell em uma linha própria antes do comando remoto, então nunca muda o comando, e o número da linha nos erros do shell sobe 1
- Esse comentário não é enviado a um servidor que se identifica como OpenSSH do Windows, porque `#` não é comentário no `cmd`
- Com login em csh ou tcsh, o `--description` do `sudo-exec` e do `su-exec` pode falhar, porque esse shell não aceita quebra de linha entre aspas
- `--verbose` é a forma longa de `-v`, e o nível é repetível até `-vvv`

### Flags globais de destaque
- `--lang`, `-v`, `-vv`, `-vvv` (G14 graduado, G2 restrito à crate `warn,ssh_cli=*`), `-q`, `--config-dir`, `--no-color`, `--output-format`, `--json`
- `--disable-sudo`, `--replace-host-key`
- `--disable-sudo` tem dois sentidos: em `sudo-exec` e `su-exec` ele bloqueia a elevação naquela chamada, e em `vps add` e `vps edit` ele persiste `disable_sudo: true` no registro, `vps edit --enable-sudo` desfaz
- O sentido que persiste segue o subcomando e não a posição da flag, então `ssh-cli --disable-sudo vps edit <NAME> --port 22` também grava `disable_sudo` e o lista em `updated`
- O alias `--disableSudo` é aceito antes do subcomando e depois de todo subcomando exceto `vps add` e `vps edit`, que têm o seu próprio `--disable-sudo` e recusam o alias com exit 2 (conferido com `--help` nas 48 folhas)
- `--allow-plaintext-secrets`, `--secrets-key-file`, `--use-keyring`
- `--timeout`, `--max-concurrency`, `--fail-fast`, `--scp-file-concurrency`, `--lock-wait-ms`
- Escreva as flags globais antes do subcomando, o binário também as aceita depois dele

### Redução de payload (0.5.4): não gaste tokens com dados que você vai descartar
- Oito flags globais moldam a resposta antes da serialização, então o envelope grande nunca é construído
- `--select <PATHS>` (alias `--fields`) mantém só estes caminhos pontuados em cada registro, ou no objeto único
- `--filter key=value`, `key!=value` ou `key~substring` mantém registros que casam, repetível e combinado com AND
- Um predicado malformado é rejeitado na análise com exit 64, então um erro de digitação nunca é confundido com resultado vazio
- `--limit N` emite no máximo N registros e é distinto dos limites de consulta de cada comando
- `--sort <PATH>` ordena de forma crescente por caminho pontuado, comparando números numericamente
- `--dedupe-by <PATH>` descarta registros posteriores que repetem o valor do caminho
- `--count-only` troca a coleção de registros por `{"count": N}`, contado depois de toda filtragem
- `--truncate-content <CHARS>` encurta textos longos por caracteres, nunca bytes, então o UTF-8 continua válido
- `--max-output-bytes <BYTES>` limita o envelope descartando registros finais, nunca cortando o texto JSON
- Prefira estas flags a passar o stdout por uma ferramenta JSON externa, porque o encadeamento paga o custo total de tokens primeiro
- O array puro de `vps list` não tem espaço para `agent_shape`, então o relatório da redução vai para o stderr em uma linha JSON com `"event":"agent-shape"` sempre que algo foi descartado ou truncado, e o `--quiet` a suprime
- Numa coleção a redução se descreve em `agent_shape` com `input_count`, `output_count` e `dropped`
- Toda flag alcança as coleções de registros: o array de `vps list`, `results` dos envelopes em lote e `entries` do `sftp ls`
- Só `--select` e `--truncate-content` reduzem um objeto único como `vps show`, `doctor`, `commands` ou `exec` em um host
- Num objeto único o `agent_shape` traz `selected`, `content_truncated` e `ignored`, e `ignored` nomeia cada flag de coleção que não tinha o que reduzir
- Um item de `vps list --select` é a forma reduzida que `ssh-cli schema vps-list` publica ao lado do registro completo, então ele valida contra o schema publicado
- `--select` nomeia campos dentro de cada registro, então `--select results` devolve objetos vazios e a chamada certa é `--select name,stdout`
- Os registros do lote de health-check trazem `name`, `status` (`ok` ou `error`), `latency_ms` e `error`, então filtre com `--filter status!=ok`

### Editando e renomeando um host (0.5.6)
- `vps rename <NAME> <NEW_NAME>` é a renomeação nativa e `vps edit <NAME> --name <NEW>` chega ao mesmo caminho
- Os dois verbos tomam o sujeito do argv, publicam `target_resolved` e `target_source: argv`, e nunca leem o marcador `active` como sujeito
- Os segredos guardados continuam legíveis porque o registro os sela sem dados associados, então o nome novo não muda nada neles
- Todo salvamento sela de novo com um nonce novo, o que é normal e nunca toca o texto em claro
- O desvio export, edição, import não é mais necessário para renomear, e ele descartava em silêncio a autenticação de agente porque o export não levava `use_agent` nem `agent_socket`
- O envelope `vps-renamed` traz `name`, `previous_name`, `active_rewritten` (true só quando o marcador apontava para o nome antigo), `updated`, `target_resolved` e `target_source`
- `vps edit --name` também emite `vps-renamed`, `vps-edited` só é emitido quando nada é renomeado e nunca traz `previous_name`
- `updated` lista os campos cujo valor guardado mudou, em ordem de aplicação, cada um no máximo uma vez, e está sempre presente
- Fica vazio quando todo valor pedido já coincidia ou quando a chamada só renomeou o host
- Uma edição que não muda nada não tem efeito: exit 0, `vps-edited`, `updated: []` e o `config.toml` não é reescrito
- O exit 64 é reservado para uma chamada sem nenhum campo, renomeação ou flag de limpeza
- `vps rename` NÃO é idempotente: repeti-lo depois de um sucesso sai com 66 porque o nome antigo não existe mais, e `vps rename ghost ghost` também sai com 66
- Um destino já usado sai com 64 com `vps_duplicate`, um nome idêntico sai com 64 com `new name ... is identical to the current name` e um inválido também sai com 64
- Confirme o resultado com `vps show <NEW_NAME>` ou `vps list` em vez de repetir a chamada
- Flags de limpeza removem um campo: `--clear-tags`, `--clear-sudo-password`, `--clear-su-password`, `--no-tls-sni`, `--no-tls-client-cert`, `--no-tls-client-key`, `--no-tls-ca`, `--no-key` e `--no-agent-socket`
- `--no-key` também limpa a passphrase, então um segredo que ninguém lê nunca fica para trás
- `--no-key` em um host cuja única autenticação é essa chave sai com 64 com `error_code` `domain_validation` e mensagem com prefixo `vps_auth:`
- `--no-agent-socket` sai com 64 quando o host ficaria sem ponto de acesso do agente em uma plataforma que não tem um padrão
- O lock da configuração espera um tempo limitado (`--lock-wait-ms`, padrão 5000, teto 300000) e depois sai com 69 com `unavailable`, que pode ser repetido
- `vps import` valida TLS como o `vps edit` (um certificado de cliente sem a sua chave sai com 64) e o envelope `vps-import` traz `replaced`, os nomes ordenados dos hosts que ele sobrescreveu, sempre presente
- Toda flag é descobrível: `ssh-cli commands --json` publica cada argumento com `id`, `long`, `short`, `value_name`, `required`, `repeatable`, `takes_value` e `hidden`

### Flags de recusa e de ensaio
- `--no-input` recusa ler o stdin e falha rápido em vez de bloquear esperando um humano ausente
- `--no-input` também proíbe segredos no stdin (`--password-stdin` e as outras flags `--*-stdin` saem com 64), então use-o em execuções que não passam segredo pelo stdin
- `--dry-run` imprime o plano de uma operação destrutiva e sai sem executá-la
- `--dry-run` é aceita só por `vps remove`, `vps import`, `vps edit`, `vps rename`, `sftp rm`, `sftp rmdir`, `secrets init` e `secrets reencrypt`
- O plano é sempre um objeto JSON no stdout, também em modo texto, com `event` `dry-run`, `operation`, `dry_run` `true` e `executed` `false`
- Os dois ensaios de `sftp` nunca abrem conexão nem procuram o host, então a saída 0 ali não prova que o host ou o caminho existe
- `vps import --dry-run` lista `hosts` com `name`, `incomplete` e `replaces_existing` mais `imported`, uma previsão, enquanto a execução real informa `replaced`
- `secrets init --dry-run` informa `hosts_to_reencrypt`, então leia-o antes de `--force`, e `secrets reencrypt --dry-run` informa `hosts`
- Para `vps remove`, `vps edit` e `vps rename` o plano também traz `target_resolved`, `target_source` (`argv`), `host_resolved` e `host_source` depois que a busca dá certo
- Nesses três um host ausente sai com 66 na execução real e no ensaio, e não cria diretório nem arquivo de lock
- Em qualquer outro lugar `--dry-run` é rejeitada com exit 64 em vez de aceita e ignorada, então um ensaio nunca é confundido com um comando que já rodou sem mudar nada


## Contrato do agente

### Obrigatório: processo e fluxos
- Invoque o `ssh-cli` como subprocesso e espere a saída (execução única)
- Leia o sucesso do stdout e a falha do envelope de erro no stderr
- Exceção: quando o próprio comando remoto falha, o stdout mantém o objeto do `exec` com o `exit_code` remoto, o stderr recebe um envelope `command_failed` com `remote_exit_code`, e a CLI sai com 1

### Obrigatório: saída e entrada de segredos
- Interprete o JSON do stdout quando `--json` ou `--output-format json` está definido, o JSON é automático quando o stdout não é TTY
- Interprete exatamente um objeto JSON em um caminho de sucesso (G8), as exceções são `vps add --check`, que imprime o objeto do `health-check` e depois `vps-added`, `exec --step`, que imprime um objeto por passo com `step` e `command`, e `tunnel --json`, que imprime `tunnel_listening` e depois `tunnel_closed`
- `completions` imprime um script de shell e `vps export` em modo texto imprime um corpo TOML, todo outro sucesso é JSON
- Trate o tracing do stderr como log, nunca como contrato
- Passe segredos por `--password-stdin`, `--sudo-password-stdin`, `--su-password-stdin` e `--key-passphrase-stdin`

### Proibido: segredos no argv e com no-input
- Passar um segredo no argv, a CLI avisa no stderr quando um valor parecido com senha aparece ali
- Combinar `--no-input` com um segredo `--*-stdin`, essa chamada sai com 64

### JSON, erros e exit codes
- OBRIGATÓRIO: quando o modo de erros JSON está ativo, interprete o envelope de falha no stderr, ele tem oito campos: `exit_code`, `error_code`, `message`, `remote_exit_code`, `error_class`, `retryable`, `suggestion` e `remote_process_may_be_running`
- Linhas de log em nível de erro podem sair antes do envelope no stderr, então leia como envelope a última linha que abre como objeto JSON
- Cinco estão sempre presentes, `remote_exit_code`, `suggestion` e `remote_process_may_be_running` são opcionais, e o eco do alvo vem ao lado deles, veja `docs/schemas/error-envelope.schema.json`
- OBRIGATÓRIO: quando `remote_process_may_be_running` é `true`, confira o servidor antes de repetir o comando, porque o fim do processo remoto não foi confirmado e `retryable` é `false`
- `error_class` é `transient`, `permanent`, `cancelled` ou `partial`, e `partial` marca uma distribuição por vários hosts em que alguns alvos tiveram sucesso
- Um erro de uso do clap (exit 2) e um `--filter` malformado (exit 64, uma falha antes do despacho) imprimem texto puro no stderr mesmo com `--json`, o texto do clap é sempre em inglês e o do `--filter` segue o idioma do host, então passe `--lang en` para lê-lo em inglês, só erros de execução trazem o envelope, então não passe todo stderr para um leitor de JSON
- OBRIGATÓRIO: decida por `error_code`, o único discriminador estável, e nunca por `message`
- OBRIGATÓRIO: decida uma repetição por `retryable`, nunca por `error_class`, porque um timeout depois que o comando começou continua `transient` e traz `retryable` `false`
- PROIBIDO: decidir uma repetição pelo exit 74, porque disco cheio, permissão negada e recusa do servidor também saem 74 e trazem `retryable` `false`
- Excesso de arquivos abertos nesta máquina sai 74 com `retryable` `true`, porque essa falta passa
- `remote_refused` (exit 74, nunca repetível) quer dizer que o servidor recusou o caminho, a permissão, o espaço, o comando ou o túnel reverso, ou que o `sudo-exec` ou o `su-exec` terminou sem a marca dele, e aí o comando pode ter rodado
- `exit_status_missing` (exit 74, nunca repetível) quer dizer que o comando terminou sem código de saída, então ele pode ter rodado e o efeito dele precisa ser conferido antes
- `retryable` também é `false` quando parte do trabalho remoto já aconteceu, como um `--step` concluído, um comando que terminou sozinho antes do primeiro sinal ou uma falha ao escrever o resultado na tela
- Um comando que começou e foi cortado pelo prazo, por uma sessão que caiu ou por um sinal sai sempre com `retryable` `false`, mesmo com o fim confirmado, porque parte do trabalho pode estar feita
- O modo texto não tem `retryable`, então um erro nesses casos em um host vem com um aviso no stderr de que parte do trabalho pode ter sido feita
- OBRIGATÓRIO: em uma frota leia `error_code` e `retryable` de cada host que falhou e repita só os hosts com `retryable` `true`
- Uma falha parcial em vários hosts ainda imprime o envelope do lote no stdout, depois o stderr recebe `error_code` `partial_failure` com `error_class` `partial`, e o exit é 1
- OBRIGATÓRIO: espere o nível de tracing padrão error e use `-v`, `-vv` ou `-vvv` só para depurar
- PROIBIDO: depender do `RUST_LOG` do ambiente, ele é ignorado

### Idempotência

| Chamada | Comportamento ao repetir |
| --- | --- |
| `vps add` | Exit 64 `vps_duplicate`, o host existe |
| `vps edit` | Idempotente: exit 0 com `updated: []`, sem reescrita |
| `vps rename` | Não idempotente: exit 66 porque o nome antigo sumiu |
| `vps remove` | Não idempotente: exit 66 `vps_not_found` |
| `vps import` | Idempotente: exit 0 e `replaced` lista os nomes sobrescritos |
| `vps export -o` | Grava o arquivo de novo, por cima do que existe |
| `connect` | Idempotente: exit 0 |
| `locale set` e `locale clear` | Idempotente: exit 0 |
| `secrets init` | Exit 64 a menos que `--force`, a chave existe |
| `secrets init --force` | Seguro repetir depois de uma interrupção, e cada sucesso cria uma chave nova |
| `secrets reencrypt` | Seguro repetir, ele recifra com a chave atual |
| `tls mtls import` | Idempotente: grava de novo a identidade de mesmo nome |
| `tls mtls remove` | Não idempotente: exit 66 porque a identidade sumiu |
| `tls acme account create` | Exit 64 a menos que `--force`, a conta existe, e cada sucesso cria outra conta na CA |
| `tls acme issue` | Começa um pedido de novo e troca o que estava salvo, então leia o `dns_value` outra vez |
| `tls acme complete` | Seguro repetir depois de uma resposta perdida, e exit 66 depois de um sucesso porque o pedido salvo sumiu |
| `exec`, `sudo-exec`, `su-exec` | Idempotente só até onde o comando remoto é, o binário nunca repete sozinho |
| Transferências `scp` e `sftp` | Sobrescrevem o destino, verifique o checksum depois |
| `sftp rm`, `sftp rmdir`, `sftp mkdir` e `sftp rename` | Não idempotentes: repetir depois de um sucesso falha, e depois de uma resposta perdida `retryable` é `false`, então confira antes com `sftp stat` |

### Limites de payload e de execução
- `max_command_chars` (padrão 1000) rejeita um comando grande demais com exit 64 `command_too_long` antes de qualquer trabalho SSH
- `max_output_chars` (padrão 100000) corta a saída remota e define `truncated_stdout` ou `truncated_stderr`
- As mesmas duas flags também valem `true` quando um timeout, uma sessão que caiu ou um sinal interrompeu a saída, então o texto está incompleto mesmo abaixo do limite
- Em uma frota cada resultado de host traz as duas flags só quando elas valem `true`
- `--max-output-bytes` limita o envelope e `--truncate-content` limita cada texto
- `--truncate-content` remove um `stdout_base64` ou `stderr_base64` maior que o limite em vez de cortá-lo, porque um base64 cortado engana quem lê
- `--max-concurrency` aceita 1..=64 e sai com 2 fora dessa faixa, o valor automático segue CPUs e RAM livre
- `--fail-fast` para de admitir novas unidades da frota depois da primeira falha, as unidades em andamento terminam, e cada host nunca iniciado volta com um `error` que começa com `not attempted`: `not attempted (fail-fast stopped admission)` para `exec` e `not attempted (fan-out admission stopped)` para `scp`, `sftp`, `health-check` e `vps doctor --probe-ssh`
- Um host assim tem `error_code` `not_attempted` e `retryable` `true`, enquanto um host parado por sinal tem `cancelled` e `retryable` `false`, mesmo com `--fail-fast`
- `--scp-file-concurrency` define quantos canais do Secure Copy Protocol (SCP) rodam em paralelo em uma sessão, e o padrão é 1
- Nunca abra mais canais que o `MaxSessions` do servidor, porque a CLI pede de novo um canal recusado por cerca de 1,5 segundo e então falha com `channel_failed`
- Um servidor com `MaxSessions 1` funciona com um arquivo ou um passo por vez, e `MaxSessions 0` dá `remote_refused`, ou `ssh_timeout` quando o prazo é menor que essa espera
- `--timeout` é em milissegundos e o padrão é 60000, ou 120000 nos comandos `tls acme` que usam a rede
- Só `vps add --timeout` avisa quando o valor é menor que 1000, enquanto `vps edit`, `exec` e `health-check` o aceitam em silêncio
- `--lock-wait-ms` limita o lock da configuração, aceita 1..=300000 (exit 2 fora), padrão 5000
- Um `tunnel` sempre precisa de `--timeout-ms`, e omiti-lo é exit 2

### Idioma com --lang
- `--lang en` ou `--lang pt-BR` define o idioma do texto humano em uma chamada, `locale set` o persiste
- Decida por `error_code`: a B2 tornou a linha de erro humana localizável, então `--lang pt-BR` a renderiza em português no modo texto
- O `message` do envelope JSON fica em inglês estável por contrato, então a análise nunca depende do idioma do host
- A separação fica em `emit_resolved_ssh_error`: o ramo `--json` mantém o `Display` em inglês e o ramo humano consulta `i18n::localized_error_text`
- Códigos de erro sem tradução voltam ao `Display` em inglês, a localização é tolerante a falha e nunca deixa uma linha de erro em branco
- Na frota o erro de cada host segue o idioma no modo texto e fica em inglês no JSON


## Detalhes de integração para agentes

### Obrigatório: registrar e trocar hosts
- Registre hosts com `vps add` antes de trabalho remoto repetido, com senha, chave ou `--use-agent` e `--agent-socket`
- Troque um host entre senha, chave e agente com uma chamada `vps edit`: `--key <PATH>`, `--password-stdin` ou `--use-agent`
- Cada uma limpa os outros métodos e `updated` lista o que mudou
- Uma `--key` diferente descarta a passphrase antiga a menos que a chamada traga uma nova, e `--agent-socket` sozinho implica `--use-agent`
- PROIBIDO: dois métodos primários de autenticação em uma chamada `vps edit` (o clap sai com 2) ou uma passphrase sem chave (exit 64, registro intacto)
- Um caminho de `--key` que não existe sai com 66 com `error_code` `file_not_found`
- No `vps add`, `--password` com `--key` sai com 64, e `--use-agent` com qualquer uma das duas sai com 2
- Um arquivo de chave RSA precisa ter 2048 bits ou mais
- OBRIGATÓRIO: leia cada entrada de `updated` como uma de `host`, `port`, `user`, `password`, `key_path`, `key_passphrase`, `use_agent`, `agent_socket`, `timeout_ms`, `max_command_chars`, `max_output_chars`, `sudo_password`, `su_password`, `disable_sudo`, `tls`, `tls_sni`, `tls_client_cert`, `tls_client_key`, `tls_ca` e `tags`
- Esses 20 nomes também são o enum em `docs/schemas/vps-edit.schema.json`
- OBRIGATÓRIO: nomeie hosts com letras ASCII, dígitos, ponto, hífen e sublinhado, começando por letra ou dígito, de 1 a 255 bytes
- `vps add`, `vps rename`, `vps edit --name` e `vps import` recusam outros nomes com exit 64
- `vps import` valida todos os itens primeiro e lista todos os nomes inválidos de uma vez, sem gravar nada, também sob `--dry-run`
- Um `config.toml` antigo com outros nomes ainda carrega, mesmo com caracteres de controle
- O `doctor` os lista em `local.invalid_host_names` e `vps rename '<old name>' <new name>` os repara
- Um nome com caractere de controle é recusado como alvo por `exec`, `health-check`, `--hosts` e `connect` com exit 64, e o `connect` não grava marcador
- `tls mtls import --name` recusa caracteres de controle, formatação e bidi com exit 64 e não cria diretório

### Obrigatório: credenciais, comandos e escopo do SCP
- Informe uma senha ou uma chave, credenciais vazias são rejeitadas na gravação
- Trate uma senha vazia em list e show JSON como `null` (hosts só com chave) e uma não vazia como mascarada com três asteriscos
- Um comando remoto vazio falha com a mensagem técnica `empty command` (sempre em inglês) e exit 64
- O `su-exec` sem senha guardada e sem nenhuma na chamada sai com 64 e `su_password_missing`
- Passe `--timeout-ms` em toda invocação de `tunnel`
- Trate o `scp` como somente arquivos regulares, sem diretórios e sem `-r`
- Para árvores e operações no sistema de arquivos remoto use `sftp` (`upload` e `download` com `--recursive`, `ls`, `mkdir`, `rm`, `stat`, `rename`)
- OBRIGATÓRIO: use a linha de produto 0.5.3 como piso para o SSH File Transfer Protocol (SFTP) (a linha atual é a 0.5.7), a G1 corrigiu o truncamento do upload a zero byte, e nunca dependa da 0.3.9 do crates.io para SCP porque esse protocolo estava quebrado (uma versão obsoleta, mantida aqui como história)
- Verifique transferências com um `sha256` no destino (G15), não só com tamanhos informados pelo cliente

### Obrigatório: resultados do SCP e formato do export
- Interprete um sucesso de SCP com `docs/schemas/scp-transfer.schema.json` (`ok`, `event` `scp-transfer`, `direction`, `vps`, `local`, `remote`, `bytes`, `duration_ms`)
- Um arquivo local ou remoto de SCP ausente sai com 66 com `file not found: <path>`, caminho canônico e sem prefixo `SCP:` empilhado
- Leia `mtime_preserved` e `durable` no evento `scp-transfer`, preservar mtime e modo é melhor esforço (G-SCP-R01/R02)
- Um upload por `scp` cortado pelo prazo ou por um sinal, ou um por `sftp` sobre um arquivo que já existe, pode deixar metade do arquivo com o nome final, então repita a cópia ou confira o arquivo antes de usar
- Esse erro termina com `the file on the server may already have changed`, no `scp` e no `sftp`
- Dois envios por `scp` ao mesmo tempo para o mesmo arquivo remoto podem os dois dar certo com o conteúdo misturado, como no `scp` do OpenSSH
- Para evitar isso, envie o arquivo com um nome seu na mesma pasta e depois rode `ssh-cli exec <VPS> "mv -f -- <TMP> <FINAL>" --json`
- Um `sftp upload` de um arquivo novo vai para um nome temporário e é renomeado no fim, menos em uma pasta em que o servidor proíbe renomear ou apagar, que recebe a gravação direta
- Em uma pasta de um servidor OpenSSH que deixa criar e não deixa apagar, o `sftp upload` termina com sucesso, uma linha de erro no stderr traz o caminho do `.ssh-cli.partial` que sobrou, e os próximos arquivos da pasta vão direto para o nome final
- Um arquivo que aparece com o nome final durante esse envio fica como está, e o envio falha com `remote_refused`
- Um `sftp upload` sobre um arquivo existente primeiro tira as permissões de grupo e de outros que o arquivo local não tem, e só depois envia o conteúdo
- Um envio por `scp` sobre um arquivo existente mantém a permissão antiga até o fim da cópia, então quem lia o conteúdo antigo pode ler o novo enquanto ele chega, e o `sftp` não tem esse limite
- Um envio sobre um arquivo existente termina com a permissão do arquivo local, como faz o `scp -p`, então um arquivo 644 enviado sobre um 600 o deixa em 644, por `scp` e por `sftp`
- Um download cortado do mesmo jeito deixa o caminho final intacto, e a CLI remove o `<random>.ssh-cli.partial` da pasta do destino
- `kill -9`, uma rede morta, um segundo sinal ou, fora do Linux, o terminal fechado podem deixar um arquivo temporário, e `*.ssh-cli.partial` pode ser apagado quando nenhum download está rodando
- Quando o servidor não confirma a remoção de um arquivo temporário de envio, o stderr recebe um erro com o caminho dele
- Em um host, menos no `scp` com vários arquivos ou com `--src` e `--dest`, o prazo vencido de uma transferência sai com 74 e `retryable: true`, e um sinal sai com 129, 130 ou 143, com envelope de erro só quando um envio pode ter mudado o arquivo no servidor
- O erro de uma cópia cortada pelo prazo não diz quanto chegou, e a repetição começa do zero, então aumente o `--timeout` antes de repetir
- Um `sftp rm`, `sftp rmdir`, `sftp mkdir` ou `sftp rename` com a resposta perdida traz `retryable` `false`, porque a mudança pode ter acontecido, então confira antes com `sftp stat`
- Ctrl+C depois do envio desse pedido sai 130 sem aviso de que a mudança pode ter acontecido
- Duas origens com o mesmo nome final saem 64, no upload antes da conexão e no download antes do primeiro arquivo
- Um destino local que é pasta, link para pasta, FIFO ou dispositivo sai 64, no `scp`, no `sftp` e no `vps export -o`, e um arquivo do próprio perfil, como `config.toml` ou `known_hosts`, também
- O `scp` envia o nome real do arquivo, inclusive com barra invertida em servidor POSIX, e com vários arquivos aquele cujo nome já é uma pasta no destino é recusado
- O `scp upload` sai 64 para um arquivo local com quebra de linha no nome
- Em servidor POSIX o caminho remoto do `scp upload` e do `scp download` de um único arquivo pode ter quebra de linha, enquanto o `sftp` sai 64 para um caminho remoto com caractere de controle
- Envie um arquivo com quebra de linha no nome por `sftp upload`, com um caminho remoto completo sem a quebra
- O `scp upload` de um arquivo local sem permissão de leitura falha antes de criar algo no servidor
- O `sftp upload` de um link local e o `sftp download` de um link remoto saem com 64, enquanto o `scp upload` envia o arquivo para onde o link aponta
- Um download sobre um link local para arquivo troca o link pelo arquivo
- Um download de um servidor OpenSSH do Windows, por `scp` ou `sftp`, ignora o modo recebido e mantém o modo do arquivo local existente ou o padrão do sistema
- Nesse servidor o `scp` recusa um caminho com aspas duplas retas ou curvas, `%`, `$`, crase, `*`, `?`, `[` ou caracteres de controle, e o erro sugere o `sftp`
- O corpo de `vps export` segue o formato de saída resolvido, então um agente não TTY recebe o envelope JSON `vps-export` mesmo quando `-o` nomeia um arquivo `.toml`
- Um corpo TOML exige `--output-format text` sem `--json`, porque `--json` sempre vence
- Com `-o`, o stdout traz só o resumo `ok`, `event`, `format`, `include_secrets` e `path`, e `docs/schemas/vps-export.schema.json` aceita os dois formatos

### Obrigatório: export e import de segredos
- Um `vps export` sem segredos limpa todo segredo: `password` é texto vazio e `key_passphrase`, `sudo_password` e `su_password` são `null`, nunca texto cifrado `sshcli-enc:` de vazio (EXP-001)
- Quando o stdout não é um terminal, `--include-secrets` exige `-o` ou `--output`, ou `--i-understand-secrets-on-stdout`, senão sai com 64, e em um terminal ele imprime os segredos na tela. Um corpo JSON leva as senhas em texto claro, mesmo com `-o x.toml`, e só o TOML de `--output-format text` as mantém cifradas quando o cadastro está cifrado
- `vps import` aceita TOML (chaves em inglês e aliases legados em português na leitura) ou um `vps-export` JSON, e `--allow-incomplete` aceita hosts sem segredos ou esqueleto
- O `vps import` sai 64 quando trocaria um host existente e perderia uma credencial guardada ou as configurações de TLS dele, incluindo o próprio TLS e o SNI, mesmo com `--allow-incomplete`. Um arquivo que traz outro método de login é aceito, e substitui a senha ou a chave antiga daquele host
- Ele também sai 64 quando liberaria de novo o sudo em um host com `disable_sudo`, e nada é importado, então rode antes `vps edit <NAME> --enable-sudo` quando for isso que você quer
- Um export TOML cifrado com segredos feito antes de uma troca de chave só abre com a chave antiga
- A chave do usuário é `username` no TOML (legado `usuario`) e `user` no JSON

### Obrigatório: formato do arquivo e flags de segredos
- `added_at` é opcional no import (na falta dele vale a hora do import) e o formato do arquivo é o schema v3, que grava as chaves em inglês
- Prefira as flags de CLI de segredos `--allow-plaintext-secrets`, `--secrets-key-file` e `--use-keyring` a variáveis de ambiente, porque um comando que carrega a chave primária sai com 64 enquanto `SSH_CLI_SECRETS_KEY` ou `SSH_CLI_SECRETS_KEY_FILE` estiver definida, a menos que `--secrets-key-file` informe a chave
- Medido com `SSH_CLI_SECRETS_KEY` definida e sem `--secrets-key-file`, num registro que guarda um segredo: `vps list`, `vps show`, `vps add`, `vps edit`, `vps rename`, `vps remove`, `vps export`, `doctor`, `secrets status`, `secrets reencrypt`, `connect` e `exec` saem com 64, enquanto `vps path`, `locale show`, `schema`, `commands` e `tls provider` nunca tocam segredos e saem com 0
- Num registro sem segredo guardado `vps list` e `exec` não carregam a chave e funcionam com a variável definida, enquanto o `vps edit` sai com 64 quando grava um segredo sem `--secrets-key-file`
- Com uma das duas variáveis definida e sem `--secrets-key-file`, o `secrets init` sai com 64 e não cria chave, e com `--force` ele só sai com 64 quando o registro guarda um segredo
- `secrets init --json` e `secrets reencrypt --json` emitem `secrets-init` e `secrets-reencrypt` (`docs/schemas/secrets-init.schema.json`, `docs/schemas/secrets-reencrypt.schema.json`)
- A primeira gravação de segredo pode definir `secrets_key_auto_created: true` no mesmo JSON de sucesso, um documento
- O catálogo de schemas está em [docs/schemas/README.md](schemas/README.md)
- OBRIGATÓRIO: em `tunnel --json`, espere o objeto do stdout com `event: "tunnel_listening"` (`docs/schemas/tunnel-listening.schema.json`) antes de usar a porta local
- O processo fica vivo até o timeout ou um sinal, o prazo depois do bind termina com exit 0 (TUN-002), um SIGHUP, SIGINT ou SIGTERM imprime `tunnel_closed` com `reason` `signal` e sai com 129, 130 ou 143, e um timeout antes do bind continua 74
- Uma conexão que morreu termina com `reason` `session_closed`, `ok` `false`, exit 74 e `retryable` `true`, e uma falha fatal de quem escuta termina com `accept_error`, `ok` `false` e exit 74
- OBRIGATÓRIO: o `--bind` do tunnel assume `127.0.0.1` (loopback)

### Permitido: sobrescrever autenticação e timeout
- `tunnel` e `health-check` podem usar `--password-stdin`, `--key`, `--key-passphrase`, `--key-passphrase-stdin`, `--use-agent` e `--agent-socket` (paridade CLI-005/006 com exec e scp)
- OBRIGATÓRIO: espere que um método na linha de comando substitua os guardados, então um `--key` ou `--use-agent` recusado falha e nunca cai para a senha salva
- PROIBIDO: passar dois métodos de login a um comando que conecta, porque a chamada é aceita e tenta a chave, o agente e a senha nessa ordem, então um sucesso não diz qual deles funcionou
- PROIBIDO: passar duas flags `--*-stdin` na mesma chamada ou um segredo vazio, os dois saem 64
- Para apagar um segredo guardado use `--clear-sudo-password`, `--clear-su-password` ou `--no-key`, que também apaga a passphrase
- `health-check --timeout <ms>` quando o padrão do host é longo ou curto demais
- OBRIGATÓRIO: prefira a distribuição por vários hosts para trabalho de frota: `exec`, `sudo-exec`, `su-exec`, `scp`, `sftp` e `health-check` com `--all` ou `--hosts a,b,c` rodam sessões concorrentes limitadas (`Semaphore` e `JoinSet`), não um processo por host
- O JSON de lote vale para os dois modos de vários hosts, mesmo quando `--hosts` lista um nome
- OBRIGATÓRIO: existe um terceiro seletor só na família exec: `exec`, `sudo-exec` e `su-exec` com `--tags t1,t2` endereçam todo host que carrega qualquer uma dessas tags (`vps add --tag`)
- `--all`, `--hosts` e `--tags` são mutuamente exclusivos e o clap rejeita qualquer par
- `scp`, `sftp` e `health-check` aceitam `--all` e `--hosts` mas não `--tags`
- OBRIGATÓRIO: interprete o JSON de vários hosts com `health-check-batch`, `exec-batch`, `scp-batch` e `sftp-batch` (`docs/schemas/*-batch.schema.json`), todo envelope traz `batch_run_id` e `max_concurrency`
- `scp-batch` e `sftp-batch` também trazem `target_source` e seu alias `host_source`, com `selector` em uma frota e `argv` no `scp-batch` de vários arquivos em um host, enquanto `exec-batch` e `health-check-batch` não trazem nenhum dos dois
- PERMITIDO: limite a distribuição com o global `--max-concurrency N` (1..=64), o mesmo portão limita os encaminhamentos aceitos pelo tunnel
- PROIBIDO: assumir vários hosts em sequência por padrão quando `--all` está disponível, o tempo total é dominado pelo tempo de ida e volta (RTT) do SSH e sessões concorrentes são o modo normal de trabalho

### Obrigatório: cancelamento, avisos e instalação
- O cancelamento de SCP e SFTP com vários arquivos preenche o restante cancelado para que `results.len() == input.len()` (G5/G17)
- Um `health-check` de frota parado por sinal também lista todos os hosts, e um host nunca iniciado traz `not attempted (fan-out admission stopped)` no `error`
- Um `vps add --timeout` abaixo de 1000 e um valor parecido com senha no argv emitem um aviso no stderr, não interprete essas linhas como envelope de erro JSON
- Instale com `cargo install ssh-cli --locked`

### Proibido: suposições inseguras
- Assumir uma conexão SSH de longa duração entre execuções do processo
- Reintroduzir empacotamento de daemon de longa duração neste repositório
- Habilitar ou emitir telemetria do produto
- Repetir às cegas em exit 64, 65, 66 ou 77
- Imprimir ou guardar material da chave primária vindo dos comandos `secrets`
- Tratar árvores de diretórios no SCP ou um `-r` recursivo como suportados
- Instalar ou chamar binários cliente do OpenSSH no host do agente para o `ssh-cli`, porque ele fala SSH dentro do processo pelo `russh` e não cria nenhum `ssh`, `scp` ou `ssh-keygen` local
- OBRIGATÓRIO: trate textos de comando remoto como entrada hostil, bytes NUL são rejeitados com erro de argumento inválido antes do exec no canal SSH (G-PROC-03)
- `sftp ls` e `sftp stat` escapam `\n` e `\t` de um nome remoto no modo texto, então um nome forjado não adiciona linhas

### Obrigatório: entrada hostil e integridade do SFTP
- O SETSTAT do SFTP envia `atime` e `mtime` juntos (G3) e `set_metadata` falha fechado (G4)
- Uma árvore copiada por `sftp` mantém a data dos arquivos, e cada pasta nova recebe a hora da cópia
- Bits de permissão são mascarados por direção, o upload usa `SFTP_PERM_MASK` (`0o7777`) e mantém setuid, setgid e sticky em um arquivo que você já possui (G12/G19), o download usa `SFTP_PERM_MASK_UNTRUSTED` (`0o0777`) para bits de elevação enviados pelo servidor nunca caírem localmente (A3)
- Uma árvore é conferida inteira antes da primeira gravação: um nome que não é UTF-8, ou que tem caractere de controle ou barra invertida, sai 64 e nada é copiado
- Uma origem ou um destino de `scp` e `sftp` digitado com bytes fora de UTF-8 sai 2 com texto puro e sem envelope, enquanto `--key`, `--tls-client-cert` e `--tls-client-key` saem 64 com o envelope, sempre antes da conexão
- `skipped` no `sftp-transfer` conta os links, FIFOs e dispositivos que a árvore deixou de fora, então um sucesso com `skipped` acima de 0 não é uma cópia inteira
- Um FIFO ou um dispositivo no servidor sai 64 no `sftp`, antes de o arquivo ser aberto
- O `sftp ls` e o `sftp download --recursive` param com exit 64 assim que uma pasta passa de 100000 entradas, e o limite é por pasta, então só o prazo para um servidor com pastas sem fim
- Uma árvore com mais de 64 níveis de pastas sai com 64 no `sftp upload --recursive` e no `sftp download --recursive`
- Falhas de `set_permissions` local no download SFTP são erros, nunca silenciosas (G18)
- O caminho de protocolo do cliente SCP (`client_real_scp.rs`) usa identificadores em inglês e erros de canal em inglês (G16)


## CRUD e contrato JSON

### Operações legíveis por máquina
- Listar hosts: `ssh-cli vps list --json` devolve um array de objetos de host mascarados
- Mostrar um host: `ssh-cli vps show <name> --json` devolve um objeto de host mascarado
- Descoberta: `ssh-cli commands`, `ssh-cli schema [NAME]` e `ssh-cli doctor`
- Segredos: `ssh-cli secrets status --json` devolve `encryption_active`, `key_source`, `key_file`, `plaintext_opt_out` e `at_rest`, sem `event` e sem material de chave
- `secrets init --json` emite `event: "secrets-init"` e `secrets reencrypt --json` emite `event: "secrets-reencrypt"`
- Eventos de sucesso do CRUD quando o JSON está efetivo: `vps-added`, `vps-edited` (ou `vps-renamed` quando `vps edit --name` renomeia), `vps-removed`, `vps-connected` e `vps-import`, com `secrets_key_auto_created` no mesmo documento quando uma chave é criada sozinha
- Família exec em um host: `exec`, `sudo-exec` e `su-exec` com `--json` devolvem `target_resolved`, `target_source`, seus aliases de leitura da 0.5.5 `host_resolved` e `host_source`, `active_fallback`, `stdout`, `stderr`, `exit_code`, as flags de truncamento e `duration_ms` como um objeto (G8)
- `stdout_base64` e `stderr_base64` aparecem, em um host e em cada resultado da frota, só quando o trecho entregue tem bytes que não são UTF-8 válido, e guardam esses bytes exatos
- O `exec` envia o texto do comando como foi escrito, sem o embrulho `sh -c`, então o shell do servidor o interpreta
- PROIBIDO: mandar dados por cano ao `exec`, que não repassa o stdin, então um comando que lê a entrada espera até o prazo: dê a ele `</dev/null` e envie os dados como arquivo
- Um comando remoto encerrado por sinal tem `exit_code` 128 mais o número do sinal, como 137 para KILL e 143 para TERM, ou 255 quando o sinal não tem número portável, e a própria CLI sai com 1
- Um código de saída de um servidor Windows acima de 31 bits vem como o número negativo que as ferramentas do Windows mostram
- OBRIGATÓRIO: leia o stdout mesmo quando `exec`, `sudo-exec` ou `su-exec` falha com timeout, sessão que caiu ou sinal, porque a saída já produzida vem ali como o objeto de sempre, e o `exit_code` `null` a identifica
- Nesse objeto `truncated_stdout` e `truncated_stderr` valem `true` a menos que o servidor já tivesse avisado o fim da saída, como em um comando que fecha a própria saída e continua rodando
- Esse objeto vem antes do erro no stderr, fica ausente quando o comando não tinha produzido nada, e em uma frota o host interrompido traz a saída parcial no próprio resultado
- OBRIGATÓRIO: designe o host alvo no argv em toda superfície, incluindo `health-check`
- Um posicional solto é erro de uso (exit 64)
- O marcador gravado por `connect` só é alcançável por `--use-active` (GAP-SSH-EXEC-ARGC-001)
- Em uma chamada para um host, 64 significa que nenhum alvo foi designado e 66 significa que o alvo designado não existe
- `--use-active` sem marcador sai com 66 e `no_active_vps`
- Um seletor sai com 64 e nada roda quando um nome de `--hosts` não está registrado, quando nenhum host tem uma tag de `--tags` ou quando o registro não tem host
- Leia `target_source` (`argv`, `active_marker` ou `selector`), ou seu alias `host_source`, antes de confiar onde uma mutação caiu
- OBRIGATÓRIO: leia `target_resolved`, `target_source` e `active_fallback` também no envelope de erro
- Em uma chamada para um host eles estão presentes sempre que a falha aconteceu depois de o host ser resolvido, e ausentes, nunca vazios, no `vps_not_found`, em uma frota e no `scp` com vários arquivos ou com `--src` e `--dest`
- `host_resolved` e `host_source` vão ao lado deles como aliases de leitura da 0.5.5, escritos a partir do mesmo valor, então vincule consumidores novos à grafia canônica `target_*`
- OBRIGATÓRIO: `exec --step` aborta o lote quando o passo zero sai com 127, esse código no primeiro passo é a assinatura de um nome de host lido como comando
- Em uma frota a mesma trava vale por host: só aquele host pula os passos restantes, e o `error` dele diz que eles não rodaram
- Um 127 em qualquer índice posterior, ou outro código de falha em qualquer índice, ainda roda os passos restantes, e a CLI sai com 1 e com o código do primeiro passo que falhou em `remote_exit_code`
- Em uma frota os passos de um host vêm juntos no `stdout` dele, cada um depois de uma linha `--- step N: <command> ---`, em que N começa em 0
- A trava não protege em servidor Windows, onde um comando que não existe devolve 1
- `sudo-exec` e `su-exec` saem com 64 e `invalid_argument` em um servidor que se identifica como OpenSSH do Windows, antes de a senha de elevação ser enviada, e em uma frota só aquele host falha
- Exec de frota: `ssh-cli exec --all '<cmd>' --json`, `sudo-exec --all`, `su-exec --all` ou `--hosts a,b '<cmd>'` emitem `event: "exec-batch"` (`exec-batch.schema.json`), e uma falha parcial por host não aborta os irmãos
- Uma opção de senha na linha de comando, como `--sudo-password-stdin`, `--su-password-stdin` ou `--password-stdin`, vale para todos os hosts da chamada, até para o que não tem senha guardada
- Tunnel é de um host só, um bind e uma sessão por execução, tunnels em vários hosts são N invocações com portas ou `--bind` distintos
- Doctor: `ssh-cli vps doctor [--json]` emite um único `event: vps-doctor` raiz com `local` e `ssh_probe: null`, nunca duas raízes JSON
- Acrescente `--probe-ssh` para uma checagem de saúde em vários hosts embutida em `ssh_probe`, com um subconjunto opcional `--hosts a,b`
- Quando um host sondado falha, o stdout ainda traz o único documento `vps-doctor`, o stderr recebe um envelope `partial_failure` e o exit é 1
- SCP com vários arquivos em um host: `ssh-cli scp upload <VPS> f1 f2 … <REMOTE_DIR>` e `download <VPS> r1 r2 … <LOCAL_DIR>` usam uma sessão SSH e transferências em série (G-PAR-47)
- SCP com vários hosts e vários arquivos: `ssh-cli scp upload --all --src f1 --src f2 --dest <REMOTE_DIR>` ou `--hosts a,b`, arquivos em série em cada sessão (G-PAR-48)
- Com vários arquivos em um host, ou com `--src` e `--dest` mesmo para um arquivo, o `scp` tenta todos e responde `scp-batch` com uma linha para cada arquivo, e qualquer linha com falha faz a saída ser 1 com `partial_failure`
- Com vários arquivos em um host, o `sftp` para na primeira falha e mantém os arquivos já copiados, e um sucesso é um só `sftp-transfer` com a soma dos bytes
- O `--recursive` copia uma pasta dada por posição, e sai com 64 com várias origens ou com `--src` e `--dest`, em um host e em frota
- Um download de frota de um arquivo por `scp` grava `<local>.<vps>`, e por `sftp` ele põe o host antes da extensão, então `./app.log` vira `./app.<vps>.log`
- Um download de frota de um arquivo por `sftp` grava `<local>/<vps>` quando `<local>` é uma pasta que existe ou com `--recursive`, e um download de frota com vários arquivos, por `scp` ou `sftp`, grava em `<LOCAL_DIR>/<host>/`
- Em um nome de host escrito à mão no `config.toml`, `/`, `\` e `%` viram `%2F`, `%5C` e `%25` nesse nome local, e um nome só de pontos recebe `%2E` no lugar do primeiro ponto, então um download nunca sai da pasta que você indicou e dois hosts nunca dividem uma pasta
- OBRIGATÓRIO: com `--all` ou `--hosts`, mais de uma origem viaja pelas posições nomeadas `--src` (repetível) e `--dest`
- Um seletor mais três ou mais posicionais é exit 64, porque uma flag não posicional não pode remapear um posicional
- `--dest` é sempre um diretório, qualquer que seja a contagem de origens, e as posições nomeadas também funcionam em um host só
- Saúde em um host: `ssh-cli health-check <vps> [--timeout <ms>] --json` devolve `name`, `status` e `latency_ms` mais o eco do alvo
- Saúde em uma frota: `--all` ou `--hosts a,b` emite `event: "health-check-batch"` (`health-check-batch.schema.json`)
- SCP em um host: `ssh-cli scp upload|download <vps> <local> <remote> --json` devolve `scp-transfer` no stdout e as falhas usam o envelope de erro no stderr
- Lotes SCP de frota e com vários arquivos emitem `event: "scp-batch"`, o `name` de um resultado com vários hosts e vários arquivos pode ser `host:path`
- Fatos operacionais do SCP: use a 0.5.3 ou mais nova, o upload envia blocos de 32 KiB, o download grava `<random>.ssh-cli.partial` na pasta do destino e depois renomeia, e uma falha de `sync_data` propaga antes da renomeação (G9)
- SFTP: `ssh-cli sftp upload`, `ssh-cli sftp download`, `ssh-cli sftp ls`, `ssh-cli sftp mkdir`, `ssh-cli sftp rmdir`, `ssh-cli sftp rm`, `ssh-cli sftp stat` e `ssh-cli sftp rename` com os schemas `sftp-transfer`, `sftp-list`, `sftp-fs-op` e `sftp-batch`
- Idioma: `ssh-cli locale show`, `ssh-cli locale set` e `ssh-cli locale clear`, com o `--lang` de uma chamada
- TLS: `ssh-cli tls provider`, `ssh-cli tls paths`, `ssh-cli tls mtls list`, `ssh-cli tls mtls import`, `ssh-cli tls mtls show`, `ssh-cli tls mtls remove`, `ssh-cli tls acme account create`, `ssh-cli tls acme account show`, `ssh-cli tls acme issue`, `ssh-cli tls acme complete`, `ssh-cli tls acme status` e `ssh-cli tls acme list`
- OBRIGATÓRIO: os comandos ACME recebem o domínio por `--domain`, um posicional solto sai com 2
- Tunnel: `ssh-cli tunnel <vps> <local_port> [remote_host] [remote_port] --timeout-ms <ms> [--bind 127.0.0.1] --json` emite `tunnel_listening` no stdout depois do bind e `tunnel_closed` no encerramento
- Modos de tunnel (0.5.4): `--socks5` serve um proxy `CONNECT` RFC 1928 sem autenticação, `--remote-socket <PATH>` encaminha para um socket Unix remoto e `--reverse` pede ao servidor que escute e entregue de volta em `<local_port>`
- O caminho do `--remote-socket` precisa ser absoluto, e qualquer outro sai com 64
- Os três são mutuamente exclusivos
- `remote_host` e `remote_port` são omitidos sob `--socks5` e `--remote-socket` (passá-los é exit 64) e significam o bind do servidor sob `--reverse`, onde `remote_port 0` deixa o servidor alocar a porta
- Os dois eventos de tunnel trazem `mode` (`local`, `socks5`, `streamlocal` ou `reverse`), leia-o antes de interpretar os campos irmãos porque sob `--reverse` `local_port` é a porta que o servidor alocou, enquanto `remote_host` e `remote_port` trazem o host e a porta de entrega locais
- `--i-accept-network-exposure` protege o `--bind` local nos três modos locais e o bind remoto sob `--reverse`, a ponta exposta nessa direção
- O bind local é analisado como IP pelo clap (um erro de digitação sai com 2) e o bind remoto é comparado como texto porque a RFC 4254 admite nomes e o texto vazio (um erro de digitação sai com 64 pela guarda)
- PROIBIDO: passar `--bind` junto com `--reverse` e esperar que importe, a flag é aceita pelo clap e depois descartada em silêncio porque a entrega reversa é forçada para o loopback
- Escolha o endereço de escuta do lado do servidor pelo posicional `<remote_host>`
- Um túnel reverso pedido em loopback (`localhost`, `::1` ou qualquer endereço de 127.0.0.0/8) dispensa `--i-accept-network-exposure` e recusa conexões de fora, mesmo quando `GatewayPorts yes` faz o servidor escutar na rede
- O `tunnel_closed` conta em `forwards_served` as conexões aceitas e em `forwards_failed` as que, entre elas, nunca chegaram ao destino
- Export: o corpo de `ssh-cli vps export` é o envelope JSON `event: "vps-export"` em qualquer stdout não TTY e `--output-format text` é a única rota para TOML
- Import: `ssh-cli vps import --file <path> [--allow-incomplete]`, um host que parece um export sem segredos sai com 64 a menos que `--allow-incomplete` seja passado
- Um `--file` ausente sai com 66 com `error_code` `file_not_found`, `error_class` `permanent` e `retryable` false, na execução real e sob `--dry-run`, então corrija o caminho e nunca repita o mesmo argv
- List e show imprimem uma senha vazia como `null` em JSON e um segredo não vazio mascarado com `FIXED_MASK` (três asteriscos)
- Valide payloads contra os schemas em `docs/schemas/`, o índice é [docs/schemas/README.md](schemas/README.md)

### Campos do doctor e o diretório de configuração
- OBRIGATÓRIO: leia `ssh-cli doctor --json` como um documento com `event: "vps-doctor"`, `ok`, `local` e `ssh_probe`
- `local` traz `layer`, `config_path`, `exists`, `permissions`, `config_dir_exposed`, `config_dir_permissions`, `invalid_host_names`, `schema_version`, `hosts`, `known_hosts`, `active_file`, `active_vps`, `secrets_at_rest`, `secrets_key_source`, `secrets_key_file`, `secrets_plaintext_opt_out`, `telemetry` e `runtime`
- `local.runtime` traz `os`, `arch`, `is_wsl`, `is_container`, `is_ci`, `is_termux` e `sandbox`

### Obrigatório: campos do doctor
- Leia `local.active_vps` (o nome do host, `null` quando não definido) ao lado de `local.active_file` (o seu caminho)
- Leia `local.config_dir_exposed` (booleano, sempre presente), `local.invalid_host_names` (array de nomes escapados, sempre presente, vazio quando todo nome é válido) e `local.config_dir_permissions` (octal de quatro dígitos como `0700`, ausente fora do Unix)
- Fora do Unix só `config_dir_permissions` falta e `config_dir_exposed` lê `false`
- `permissions` continua descrevendo só o `config.toml`
- Leia-os com `ssh-cli doctor --json --select local.config_dir_exposed`, porque o `--select` projeta o objeto do `doctor` direto e `--filter` e `--count-only` não valem para um registro só
- Um diretório que a CLI cria nasce 0700 em cada nível, um diretório XDG padrão existente é apertado para 0700 quando não é link simbólico e pertence ao usuário
- Qualquer outro diretório existente nunca recebe chmod: `config_dir_exposed` é `true` e `config_dir_permissions` mostra o modo
- `--config-dir something.toml` faz do diretório pai o diretório de configuração de `secrets.key`, `known_hosts`, `active`, `lang` e dos arquivos TLS
- `known_hosts.lock` e `lang` são criados 0600 e o export cria diretórios ausentes 0700
- OBRIGATÓRIO: espere que o modo texto escape caracteres de controle, de formatação e bidirecionais como `\u{1b}`
- O conjunto escapado é todo caractere `char::is_control` mais U+00AD, U+061C, U+180E, U+200B a U+200F, U+202A a U+202E, U+2060 a U+2064, U+2066 a U+206F, U+FEFF e U+E0000 a U+E007F
- U+2065 não é atribuído e fica de fora, e o mesmo conjunto é recusado em nomes de host e de identidade mTLS
- O JSON não muda e mantém esses caracteres crus
- A saída remota do `exec` não é escapada, e UTF-8 inválido nela vira caractere de substituição
- Uma entrada de registro com caractere de controle em tag, host ou user (campos já validados desde antes) ainda sai com 65, só o NOME do host é tolerante
- Duas tabelas da configuração que normalizam para o mesmo nome saem com 65 com `config has two hosts named ...`


## Roteamento por exit code
- Exit 0 significa sucesso
- Exit 1 significa uma falha geral de execução ou uma falha parcial em vários hosts, inspecione o stderr e `remote_exit_code`
- Exit 2 significa erro de uso do clap, impresso como texto puro no stderr sem envelope, corrija as flags
- Exit 64 significa erro de uso ou de argumento (incluindo comando vazio, nome inválido, um nome de `--hosts` que não está registrado ou `--dry-run` recusado) ou validação permanente do ACME (`invalidContact`), corrija o argv e não repita
- Exit 65 (`TomlDe`, JSON, schema, `config`) significa erro de leitura ou de dados, um segredo guardado que não decifra ou segredos cifrados sem chave em lugar nenhum, então corrija a entrada ou a chave
- Exit 66 significa VPS ou arquivo ausente (`file not found: <path>` no SCP, no `vps import --file` e em uma chave privada), registre-o ou corrija o nome ou o caminho
- `connection_failed` durante a autenticação quer dizer que a conexão caiu, e não que a senha está errada, e um problema com o agente SSH sai 77 com o motivo na mensagem
- Exit 69 significa que um serviço do host não responde (o cofre do sistema ou o lock da configuração), é transitório e pode ser repetido, menos para uma chave perdida em máquina sem cofre do sistema, que precisa do `secrets.key` de volta ou de `--secrets-key-file`
- Exit 70 significa uma falha interna sem entrada corrigível pelo usuário, repetir sem mudar não ajuda
- Exit 73 significa que o diretório de configuração não pôde ser determinado (`xdg_directory`), então passe `--config-dir`
- Um disco cheio ou uma permissão negada ao salvar o registro sai com 74 e não com 73
- Exit 74 significa falha de entrada e saída ou de conexão SSH, um timeout ou uma recusa do servidor, então repita só quando `retryable` for `true`
- Exit 77 significa falha de autenticação, política de chave de host, uma linha do `known_hosts` sem impressão digital ou sudo desativado, tente `--key`, `--password-stdin` ou uma passphrase no stdin e não repita às cegas
- Quando o exit 77 vem de uma linha do `known_hosts` sem impressão digital, o `--replace-host-key` conserta a linha
- Exit 141 significa pipe interrompido: o leitor fechou o stdout, a saída está incompleta, o estado precisa ser reconferido e a chamada nunca é repetida às cegas
- Exit 129, 130 e 143 significam término por sinal (SIGHUP, SIGINT e SIGTERM), e um `tunnel` imprime antes `tunnel_closed` com `reason` `signal`
- Quando chega mais de um desses sinais, a saída segue a ordem 143, 130, 129
- Em Linux o SIGHUP chega quando o terminal fecha e para a chamada como o SIGTERM, um SIGHUP repetido não força a saída enquanto SIGINT ou SIGTERM depois dele força, e uma chamada iniciada com `nohup` o ignora
- Quando um sinal para `exec`, `sudo-exec` ou `su-exec` em um host e o servidor não confirma o fim, o stderr recebe um envelope com `error_code` `cancelled`, `exit_code` 129, 130 ou 143, `remote_process_may_be_running` `true` e `retryable` `false`
- Quando o servidor confirma o fim nesse host único, o sinal não imprime envelope, só a saída parcial se houver
- Um envio em um host que um sinal cortou depois de poder ter mudado o arquivo no servidor imprime o mesmo envelope `cancelled`, sem `remote_process_may_be_running`, menos no `scp` com vários arquivos ou com `--src` e `--dest`, que imprime só o lote
- Um sinal durante a conexão ou a autenticação vale na hora, sem esperar o `--timeout`
- Uma frota parada por sinal nunca imprime o envelope `cancelled`: ela imprime o lote, com `remote_process_may_be_running` em cada host cujo fim não foi confirmado
- Um segundo sinal, SIGINT ou SIGTERM, em um host ou em uma frota, envia KILL e volta na hora em um host e em até cerca de 2 segundos em uma frota, com o texto já recebido, `remote_process_may_be_running: true` e um processo remoto que pode continuar vivo
- Na frota em modo texto o aviso de processo vivo fica na linha `ERR` do host, no stdout, o aviso de bytes trocados vai para o stderr com uma linha por host, e `--quiet` esconde os dois
- Esses códigos batem com a seção `Exit status:` de `ssh-cli --help`


## Estratégia de nova tentativa
- Prefira o campo `retryable` do envelope de erro JSON a heurísticas só por exit e ao `error_class` (`docs/schemas/error-envelope.schema.json`)
- Repita no máximo duas vezes e somente em `retryable: true`, com espera exponencial e variação aleatória completa (base 200 ms, teto 5 s, veja `ssh_cli::retry::RetryConfig::agent_default`)
- Alguns erros têm `retryable: true` e só repetir não os resolve, então leia antes o `suggestion`: um `sftp download` de um arquivo de `/sys`, uma chave primária perdida em máquina sem cofre do sistema, um `scp upload` para um FIFO que ninguém lê e uma conexão TLS fechada por falta de certificado de cliente
- Um exit 74 com `remote_process_may_be_running: true` tem `retryable: false`, então confira o servidor em vez de repetir
- Essa também é a resposta quando a sessão cai antes de o código de saída chegar, com `error_code` `channel_failed`
- Dê ao processo de fora, por host, `--timeout` × (1 + número de comandos) + 6 segundos, em que o comando e cada `--step` contam um cada
- O 1 é a conexão com autenticação, que tem prazo próprio igual ao `--timeout`, cada comando ganha outro inteiro, e os 6 segundos são o teto para encerrar o comando remoto
- Quando só resta um processo solto com `setsid` o aviso sai na hora, sem gastar esse teto
- Com `--timeout 10000` e dois `--step` o pior caso é 10 × (1 + 3) + 6 = 46 segundos
- Essa conta deixa de fora o cofre do sistema, que não tem prazo, então uma janela que pede para desbloqueá-lo pode segurar a chamada por mais tempo
- Um `sftp rm`, `sftp rmdir`, `sftp mkdir` ou `sftp rename` ganha dois prazos inteiros depois do da conexão, um para abrir a sessão e um para a mudança
- No `scp` e no `sftp` cada arquivo ganha um `--timeout` inteiro depois do prazo da conexão, em um host e em uma frota, e uma árvore com `--recursive` conta como um arquivo
- Uma chamada `sftp` com vários arquivos ganha mais um prazo inteiro para abrir a sessão, enquanto com um arquivo, uma árvore, `sftp ls` ou `sftp stat` a abertura conta no prazo da operação
- Um servidor `sftp` que não responde enquanto a sessão abre termina em `ssh_timeout` com exit 74
- Uma conexão sem resposta do servidor por cerca de 60 segundos é encerrada com qualquer `--timeout`, enquanto um comando que só não imprime nada não é afetado, porque o servidor continua respondendo
- Nunca repita em `retryable: false` ou em exit 64, 65, 66, 77, 1 (comando remoto), 129, 130, 143 ou 141 sem mudar as entradas
- Validação permanente do ACME (`invalidContact` ou outro 4xx) é exit 64, não exit 74, então não a trate como falha de rede que pode ser repetida
- As respostas do ACME que pedem para voltar mais tarde, HTTP 408 e 429, `rateLimited`, `badNonce` e `serverInternal`, saem com 74 e `retryable: true`
- Depois de uma resposta perdida, consulte o estado em vez de repetir: a dica do 66 de `vps rename` e `vps remove` manda rodar `vps list` antes
- O binário não repete sozinho `exec`, `scp` ou `sftp` não idempotentes no processo (menor privilégio de execução única)
- O agente reinvoca o processo
- Encurte ou divida comandos quando um exit sinalizar uma rejeição de `max_command_chars`
- Confirme mudanças de chave de host com um humano antes de `--replace-host-key`


## Limites declarados
- O stdout e o stderr remotos do `exec` não são escapados, nem no modo texto, e UTF-8 inválido vira caractere de substituição nos campos de texto
- Em servidor OpenSSH em Unix o encerramento remoto alcança os processos de `exec`, `sudo-exec` e `su-exec`, e usa a mesma elevação nos dois últimos
- Quando essa elevação falha a senha não é tentada de novo, e o erro traz `remote_process_may_be_running` `true`
- Uma senha recusada é tentada uma vez só por comando, mesmo quando o prazo vence durante a recusa, mas pode contar duas vezes no `sudo-exec`, em que o `sudo` pergunta de novo, e mais quando um programa auxiliar do login vira root sem sessão própria ou o `ps` do servidor não mostra o usuário real
- Quando o `sudo` pede senha e a marca do `sudo-exec` só chega depois do prazo ou de um sinal de parada, a senha não é enviada e o comando não roda, mas o `sudo` conta uma falha de login na conta, mesmo com a senha certa, então aumente o `--timeout` antes de repetir, enquanto o `su-exec` não conta nenhuma
- Com `--step` cada passo envia a senha de novo, então uma senha errada conta uma vez por passo
- Quando um servidor carregado não lista os processos a tempo, lista só uma parte deles ou não mostra nenhum do comando, esse campo também é `true`, mesmo que o comando já tenha terminado, e em um servidor muito carregado ou com rede lenta os 6 segundos do encerramento podem acabar antes do último KILL e deixar vivo um comando elevado, então confira no servidor antes de repetir
- Um servidor que mostra parte dos processos do comando e esconde os outros ainda pode fazer a CLI informar um fim que não aconteceu
- O texto que chega depois do prazo, enquanto a CLI encerra o comando, é descartado
- Ele não alcança um comando forçado que ignora o comando pedido, por exemplo com `ForceCommand`, e a consulta de processos executa esse comando de novo
- O `sudo-exec` e o `su-exec` só enviam a senha do comando depois de uma marca que o servidor imprime antes do `sudo` ou do `su`, então um comando forçado que ignora o comando pedido não a recebe, e a chamada sai 74, com `remote_refused` quando esse comando acaba ou com `ssh_timeout` quando ele espera a entrada até o prazo
- Depois que essa marca chega, o encerramento envia a senha com cada TERM e KILL sem esperar outra, então só um comando forçado que aceita o primeiro pedido e troca um seguinte por um programa que lê a entrada a receberia
- Um comando forçado que grava a entrada e repassa o comando pedido sem terminal ainda recebe a senha
- Com um comando forçado, a saída 0 do `exec`, ou do `sudo-exec` sem senha, não prova que o comando pedido rodou, porque o código é o do comando forçado
- Um comando forçado que só aceita um texto começado por `sudo` ou `su` recusa o `sudo-exec` e o `su-exec` com senha, porque um `echo` vem antes
- Um comando forçado que roda o pedido dentro de um terminal, como o `script` e outros gravadores de sessão, não funciona com o `sudo-exec` e o `su-exec` com senha: a marca volta com outro fim de linha, então a senha não é enviada, de propósito, porque o terminal a repetiria na saída
- Essa chamada sai 74, com `ssh_timeout` no prazo quando o `sudo` ou o `su` pede a senha, ou com `remote_refused` na hora quando o `sudo` não pede, e aí o comando já rodou, então apague a senha guardada com `vps edit <NAME> --clear-sudo-password`
- Em `exec host 'sudo x'` com um `sudo` sem senha, o TERM chega ao `x` pelo `sudo`, mas um `x` que ignora o TERM pode sobrar, com o aviso
- Em um `exec` comum um processo que você pôs em outra sessão, com `setsid` por exemplo, continua vivo de propósito, e o erro traz o aviso, a menos que ele já tivesse perdido o pai, como com `setsid -f`
- Um processo da mesma sessão que perdeu o pai e tem um grupo próprio também continua vivo, e o erro traz o aviso
- Um processo que passou para uma sessão própria e perdeu o pai antes de uma listagem o ver também pode escapar, sem o aviso, e também o que perdeu o pai e tem um grupo próprio onde o `ps` do servidor não mostra a sessão, como no macOS
- Em um servidor sem `ps`, ou que não é OpenSSH, como o Dropbear, só os sinais SSH são enviados, então todo timeout depois que o comando começou sai com `retryable` `false`, e traz `remote_process_may_be_running` `true` a menos que o comando tenha terminado sozinho antes do primeiro sinal
- O `sudo-exec` põe `exec </dev/null; ` antes do comando quando envia uma senha, então uma regra do `sudoers` com o texto exato do comando precisa incluir esse prefixo, e também a linha do comentário quando você passa `--description`
- Quando o `sudo` não pede senha, o `log_input` no `sudoers` pode gravar no log do servidor a que a CLI enviou, então apague a guardada com `vps edit <NAME> --clear-sudo-password`
- O `su-exec` põe `cat >/dev/null; ` antes do comando para esvaziar a entrada, então o comando não lê a senha, mas os arquivos de login do root, como o `.bashrc`, rodam antes disso e ainda podem lê-la
- Um envio por `scp` para um FIFO no servidor fica preso até o prazo e sai 74 com `ssh_timeout`, enquanto a baixa de um FIFO do OpenSSH falha na hora com `remote_refused`
- Um envio por `scp` parado enquanto abria um FIFO que ninguém lê pode deixar o `scp` do servidor preso lá sem o erro avisar, então confira no servidor antes de repetir
- O `scp` só reconhece um arquivo remoto ausente por uma mensagem em inglês
- O `scp download` de um arquivo de `/proc` chega vazio, porque ele se anuncia com tamanho 0, e o `scp upload` de um sai 64 e deixa o arquivo do servidor como estava, então use o `sftp`, que leva o conteúdo nos dois sentidos
- Um `sftp download` de um arquivo que cresce durante a cópia para no tamanho do começo, e um envio manda o que existia no começo, os dois com saída 0
- Um log que está vazio quando a cópia começa chega vazio, com saída 0, mesmo quando cresce durante a cópia
- Um arquivo que cresce em um servidor que anuncia menos do que entrega é cortado no tamanho anunciado pelo `sftp download`, sem aviso
- Um arquivo de `/sys` tem menos conteúdo do que anuncia, então o `scp` e o `sftp` falham com saída 74 nos dois sentidos, e o `exec` com `cat` lê um remoto, enquanto o `sftp download` diz `retryable: true` ali embora a repetição falhe do mesmo jeito, e os dois envios dizem `false`
- Um envio de um arquivo de `/sys` pode deixar mudado o arquivo do servidor, por `scp`, e por `sftp` quando o arquivo já existia lá
- O `sftp upload --recursive` falha em um servidor que proíbe `lstat`, porque é essa pergunta que impede a árvore de seguir um link
- Um arquivo local somente leitura enviado a um servidor Windows deve ficar somente leitura lá
- Windows e macOS: NÃO VALIDADO, porque nada rodou em um deles de verdade, veja [CROSS_PLATFORM.pt-BR.md](CROSS_PLATFORM.pt-BR.md)
- Em objeto único, `--filter`, `--limit`, `--sort`, `--dedupe-by`, `--count-only` e `--max-output-bytes` seguem inertes e são nomeadas em `agent_shape.ignored`, enquanto `--select` e `--truncate-content` reduzem o registro
- O nome aparece mesmo quando a flag de coleção é a única passada, então `ssh-cli doctor --limit 2` responde com `agent_shape.ignored` em vez de um corpo sem esse aviso
- O JSON mantém cru todo caractere do conjunto escapado (por exemplo U+202E e o espaço de largura zero) porque é para máquinas
- Os corpos de erro em JSON ficam em inglês por desenho para os agentes receberem texto estável
- Um nome legado não gera aviso no carregamento, o `doctor` o lista
- macOS e Windows só passam pela checagem de tipos no gate `cross-targets`, então o modo 0700 e o `getuid` não foram executados lá
- Essa checagem de tipos não cobre o cliente SSH real, porque deixa a feature `ssh-real` de fora
- O Windows não tem chmod, então o diretório de configuração depende da lista de controle de acesso (ACL) do perfil
- O cofre do sistema só roda de verdade no Linux neste repositório, enquanto o Keychain e o Credential Manager passam só pela checagem de tipos do gate `cross-targets`


## Integrações de crate
- Consumidores publicados dependem do contrato da CLI, não de uma API de biblioteca instável
- Fixe experimentos de biblioteca em uma versão exata da crate ao ligar `ssh_cli` como biblioteca
- Prefira a integração por binário instalado no PATH para agentes
