# Como usar o ssh-cli


> Vá da instalação ao primeiro comando remoto.

- Leia este documento em [Inglês (en)](HOW_TO_USE.md)
- Volte ao [README.pt-BR.md](../README.pt-BR.md) para o mapa completo de comandos
- Linha de produto documentada aqui: 0.5.7
- Esta página cobre as 48 folhas de comando e as 91 flags distintas: as 27 flags globais e as 64 flags que existem só depois de um subcomando
- `-h, --help` e `-V, --version` ficam fora dessa conta, e `ssh-cli --version` imprime `ssh-cli 0.5.7` seguido do commit da compilação entre parênteses
- As saídas de "Saída esperada sem host" e "Comandos que exigem host" foram medidas no binário 0.5.7, com um diretório de configuração descartável e um `sshd` local descartável, e só a do `sudo-exec` ainda vem da 0.5.6
- A saída de sucesso do `su-exec` e os três comandos de rede do Automatic Certificate Management Environment (ACME) não foram executados, então listam campos de schema ou do código-fonte
- Nomes de host, endereços e `duration_ms` nos outros exemplos são ilustrativos, e a forma deles bate com as execuções medidas


## Pré-requisitos
- Instale o Rust 1.89 ou mais novo via rustup, a versão mínima de Rust suportada (MSRV)
- Tenha um compilador C na máquina de compilação, porque a crate `aws-lc-sys` por trás do provider `aws_lc_rs` de Transport Layer Security (TLS) compila C
- Garanta alcance de rede até o host SSH de destino
- Tenha uma senha ou uma chave privada para esse host, no formato OpenSSH ou PKCS#8, e uma chave RSA precisa de pelo menos 2048 bits
- Prefira um diretório de configuração XDG Base Directory (XDG) gravável para o armazenamento multi-host
- Rode em Linux, o sistema validado, enquanto macOS e Windows não foram validados por execução, veja [CROSS_PLATFORM.pt-BR.md](CROSS_PLATFORM.pt-BR.md)
- Instale com `cargo install ssh-cli --locked` e use a 0.5.3 ou mais nova, esse é o piso de integridade de Secure Copy Protocol (SCP) e SSH File Transfer Protocol (SFTP) e esta página documenta a 0.5.7
- Não confie na 0.3.9 do crates.io para SCP, essa versão anunciava a transferência mas o protocolo dela estava quebrado
- Prefira a 0.5.3 ou mais nova para SFTP, versões anteriores podiam truncar arquivos remotos a zero byte no envio (G1)
- Verifique com `sha256sum` depois de toda transferência


## Novidades da 0.5.7
- O `exec` envia o texto do comando como você o escreveu, sem o embrulho `sh -c`, e o shell do servidor o interpreta
- Um timeout, SIGHUP, SIGINT ou SIGTERM encerra o comando remoto, primeiro com TERM e depois com KILL, e em servidor OpenSSH em Unix alcança também os processos de `sudo-exec` e `su-exec`
- Um timeout, uma sessão que caiu ou um sinal não perde mais o texto já produzido: ele vai ao stdout antes do erro, com `exit_code` `null`, e com `truncated_stdout` e `truncated_stderr` `true` a menos que o servidor já tivesse avisado o fim da saída
- Um comando que começou e foi cortado pelo prazo ou por um sinal sai sempre com `retryable: false`, mesmo com o fim confirmado, porque parte do trabalho pode estar feita
- Quando o servidor não confirma o fim, o envelope de erro traz `remote_process_may_be_running: true` e `retryable: false`, e o modo texto imprime um aviso depois do erro, no idioma do sistema
- Depois de SIGHUP, SIGINT ou SIGTERM em um host esse envelope tem o `error_code` novo `cancelled` e `exit_code` 129, 130 ou 143, e nenhum erro é impresso quando o fim é confirmado
- A seção "Quando um comando é cortado pelo prazo ou por um sinal" trata da frota, do segundo sinal e do que pode continuar vivo no servidor
- O `sudo-exec` e o `su-exec` só enviam a senha depois de uma marca que o servidor imprime, então um comando forçado que ignora o comando pedido não a recebe e a chamada sai com 74
- O `--timeout` agora também limita a abertura da sessão SFTP, então um servidor que para de responder ali termina em `ssh_timeout`
- A saída 74 sozinha não quer mais dizer que repetir adianta, então decida por `retryable`, também em cada host de uma frota, em que um host que falhou traz `error_code` e `retryable`
- Os códigos novos são `remote_refused` (o servidor recusou), `exit_status_missing` (o comando terminou sem código de saída) e `not_attempted` (um host que o `--fail-fast` nem iniciou)
- `--password`, `--key` ou `--use-agent` na linha de comando substitui as credenciais salvas, e a CLI nunca volta a usá-las naquela chamada
- Uma chave RSA de 2048 bits ou mais agora autentica, de um arquivo ou do agente, e um servidor que só tem chave de host RSA é aceito
- O `secrets init --force` pode ser interrompido a qualquer momento sem perder uma senha guardada, mas nunca apague o `secrets.key.next`, porque ele pode ser a única chave que abre o cadastro
- No Linux e no macOS um `config.toml` que é um link seu continua sendo link, e a gravação vai para o arquivo apontado
- O `vps import` sai com 64 quando perderia uma credencial guardada ou as configurações de TLS de um host, ou liberaria o sudo de novo
- O `sftp upload` de um arquivo novo usa um nome temporário, uma árvore é conferida inteira antes da primeira gravação e `skipped` conta o que ela deixou de fora
- O `sftp download` de um arquivo que cresce agora termina no tamanho que ele tinha no começo, e o `scp upload` de um arquivo que se anuncia com 0 bytes e tem conteúdo, como em `/proc`, sai com 64 e deixa o arquivo do servidor como estava
- Um download e o `vps export -o` recusam com exit 64 gravar por cima de um arquivo do perfil em uso, como o `secrets.key`
- Um túnel cuja conexão morreu termina com `reason` `session_closed` e exit 74, e `forwards_failed` conta as conexões que nunca chegaram ao destino
- O `vps add` e o `vps edit` aceitam `--tls-ca <PATH>`, o arquivo PEM da sua própria CA, e o `vps edit --no-tls-ca` a remove
- Os comandos ACME que usam a rede obedecem ao `--timeout` e encerram no primeiro sinal
- Uma frota em modo texto mostra o erro de cada host no idioma escolhido, enquanto o JSON continua em inglês
- `stdout_base64` e `stderr_base64` aparecem no JSON do `exec` quando a saída tem bytes que não são UTF-8 válido
- A trava do exit 127 no `--step` agora vale também na frota, host por host
- Um servidor que se identifica como OpenSSH do Windows é reconhecido: `sudo-exec` e `su-exec` saem com 64, o `--description` não é enviado e um download ignora o modo recebido
- Windows e macOS: NÃO VALIDADO


## Novidades da 0.5.6
- O `russh` 0.65.1 fecha a RUSTSEC-2026-0492, a RUSTSEC-2026-0495 e dois advisories GHSA
- O `secrets init --keyring` agora grava no cofre do sistema operacional em vez de um mock no processo, então o `secrets status` seguinte responde `key_source: keyring` e `encryption_active: true`
- A entrada do cofre tem escopo do diretório de config resolvido, então um perfil criado com `--config-dir` nunca lê nem sobrescreve a chave do perfil real
- `--use-keyring` e `--keyring` valem os dois para a gravação, e um cofre indisponível sai com 69 em vez de informar sucesso
- Um perfil tem exatamente uma chave primária, então o `secrets init` recusa com exit 64 quando já existe uma em qualquer um dos dois armazenamentos, e o `--force` aposenta a outra fonte para a rotação deixar uma chave só e o inventário legível
- A versão mínima de Rust é 1.89, que o russh 0.65 exige
- `--select` e `--truncate-content` agora reduzem um objeto único, então `ssh-cli doctor --select local.config_dir_exposed` devolve esse campo
- Um array puro reduzido escreve uma linha `{"event":"agent-shape",...}` no stderr com `input_count`, `output_count` e `dropped`, e o `--quiet` a suprime
- Uma flag de coleção passada em objeto único é nomeada em `agent_shape.ignored`
- Um item reduzido de `vps list` continua validando contra `ssh-cli schema vps-list`, que publica o item completo e o item reduzido
- `vps list` em modo texto dimensiona cada coluna pela célula mais larga, e `vps show` em modo texto alinha os seus 22 rótulos
- Toda folha mostra bloco `Examples:` no `--help`
- `vps rename <NAME> <NEW_NAME>` e `vps edit <NAME> --name <NEW>` renomeiam nativamente e toda credencial continua legível
- `vps edit` troca o método de autenticação em uma chamada com `--key`, `--password-stdin` ou `--use-agent`
- Oito flags de limpeza removem um campo em vez de sobrescrevê-lo
- `--dry-run` cobre oito operações e o plano de `vps edit`, `vps rename` e `vps remove` repete o alvo
- Nomes de host novos usam o charset estrito `[A-Za-z0-9._-]`, um `config.toml` antigo continua carregando
- `vps doctor` reporta `config_dir_exposed`, `config_dir_permissions` e `invalid_host_names` em `local`
- O modo texto escapa caracteres de controle e bidi como `\u{1b}`, o JSON não muda
- `--lock-wait-ms` limita o lock do config e um lock preso sai com 69 em vez de travar
- `commands --json` publica todo argumento com `id`, `long`, `short`, `value_name`, `required`, `repeatable`, `takes_value` e `hidden`


## Primeiro comando em 60 segundos

### Instalar, registrar, executar

```bash
cargo install ssh-cli --locked
ssh-cli vps add --name demo --host 203.0.113.10 --user ubuntu --key ~/.ssh/id_ed25519 --json
ssh-cli exec demo "echo hi" --json
```

- `vps add` imprime um documento e registra o host

```json
{"ok":true,"event":"vps-added","name":"demo","secrets_key_auto_created":false}
```

- `exec` imprime um objeto JSON, o `duration_ms` varia entre execuções

```json
{"target_resolved":"demo","target_source":"argv","host_resolved":"demo","host_source":"argv","active_fallback":false,"stdout":"hi\n","stderr":"","exit_code":0,"truncated_stdout":false,"truncated_stderr":false,"duration_ms":112}
```

- Confirme o exit code 0 e leia `stdout`, `stderr`, `exit_code` e `duration_ms`
- Leia `target_resolved`, `target_source` e `active_fallback` para saber qual host respondeu, `active_fallback` é true quando o host veio do marcador ativo
- `target_source` diz de onde o host veio: `argv`, `active_marker` (de `--use-active`) ou `selector` (de `--all`, `--hosts` ou `--tags`)
- `host_resolved` e `host_source` repetem os mesmos valores como aliases de leitura mantidos por compatibilidade, então ligue parsers novos a `target_resolved` e `target_source`
- Um sucesso sem `--step` é exatamente um objeto JSON no stdout (G8), `--step` imprime um objeto por passo
- Um comando remoto vazio falha com a mensagem técnica `empty command` (sempre em inglês) e exit 64
- Registre um host de senha com `--password-stdin` para o segredo nunca ir para o argv
- A primeira gravação de senha cria o `secrets.key` e imprime `secrets_key_auto_created: true` no mesmo documento `vps-added`, junto com `key_file` e `key_source`
- Saída esperada do primeiro host de senha, `CONFIG_DIR` representa o seu diretório de configuração

```bash
printf '%s' "$PASS" | ssh-cli vps add --name web1 --host 203.0.113.11 --user ubuntu --password-stdin --json
```

```json
{"ok":true,"event":"vps-added","key_file":"CONFIG_DIR/secrets.key","key_source":"xdg_file","name":"web1","secrets_key_auto_created":true}
```

- Registre um host que usa o agente SSH com `vps add --use-agent --agent-socket "$SSH_AUTH_SOCK"`, porque no Linux e no macOS a CLI não lê essa variável sozinha
- Um host com agente guardado ali sem o socket é aceito, mas toda conexão com ele sai com 64
- Rode `ssh-cli secrets status --json` e `ssh-cli doctor --json` quando caminhos ou modo de cifragem estiverem incertos
- Descubra contratos com `ssh-cli schema` e `ssh-cli commands`


## Comandos principais

### Inventário completo de comandos
- A tabela lista as 48 folhas com o formato do JSON que elas imprimem
- `objeto` significa um objeto simples sem campo `event`, `array` significa um array JSON de registros

| Comando | Finalidade | Imprime |
| --- | --- | --- |
| `ssh-cli vps add` | Registra um host com senha, chave ou agente | `vps-added` |
| `ssh-cli vps list` | Lista os hosts registrados com segredos mascarados | array |
| `ssh-cli vps remove` | Remove um host do registro | `vps-removed` |
| `ssh-cli vps rename` | Renomeia um host sem tocar nas credenciais | `vps-renamed` |
| `ssh-cli vps edit` | Altera, troca ou limpa campos do host | `vps-edited` |
| `ssh-cli vps show` | Mostra um host com segredos mascarados | objeto |
| `ssh-cli vps path` | Imprime o caminho resolvido da configuração | `vps-path` |
| `ssh-cli vps doctor` | Diagnostica caminhos, schema, modo de segredos e o diretório de configuração | `vps-doctor` |
| `ssh-cli vps export` | Exporta o inventário, sem os segredos por padrão | `vps-export` |
| `ssh-cli vps import` | Importa um arquivo TOML ou um envelope JSON `vps-export` | `vps-import` |
| `ssh-cli connect` | Marca o host ativo | `vps-connected` |
| `ssh-cli exec` | Executa um comando remoto | objeto ou `exec-batch` |
| `ssh-cli sudo-exec` | Executa um comando remoto via `sudo` com empacotamento `sh -c` seguro, recusado em servidor OpenSSH do Windows | objeto ou `exec-batch` |
| `ssh-cli su-exec` | Executa um comando remoto via `su` quando a senha está guardada, recusado em servidor OpenSSH do Windows | objeto ou `exec-batch` |
| `ssh-cli scp upload` | Envia arquivos regulares, sem diretórios | `scp-transfer` |
| `ssh-cli scp download` | Baixa arquivos regulares com arquivo parcial e renomeação atômica | `scp-transfer` |
| `ssh-cli sftp upload` | Envia um arquivo ou uma árvore com `--recursive` | `sftp-transfer` |
| `ssh-cli sftp download` | Baixa um arquivo ou uma árvore com `--recursive` | `sftp-transfer` |
| `ssh-cli sftp ls` | Lista um diretório remoto | `sftp-list` |
| `ssh-cli sftp mkdir` | Cria um diretório remoto | `sftp-fs-op` |
| `ssh-cli sftp rmdir` | Remove um diretório remoto vazio | `sftp-fs-op` |
| `ssh-cli sftp rm` | Remove um arquivo remoto | `sftp-fs-op` |
| `ssh-cli sftp stat` | Consulta os metadados de um caminho remoto | `sftp-fs-op` |
| `ssh-cli sftp rename` | Renomeia ou move um caminho remoto | `sftp-fs-op` |
| `ssh-cli tunnel` | Encaminha porta com prazo obrigatório, quatro modos | `tunnel_listening` depois `tunnel_closed` |
| `ssh-cli health-check` | Sonda conectividade e latência | objeto ou `health-check-batch` |
| `ssh-cli secrets status` | Mostra o modo de cifragem sem a chave | objeto |
| `ssh-cli secrets init` | Cria a chave primária e nunca a imprime | `secrets-init` |
| `ssh-cli secrets reencrypt` | Recifra o inventário com a chave primária atual | `secrets-reencrypt` |
| `ssh-cli completions` | Imprime scripts de autocompletar do shell | texto de script |
| `ssh-cli commands` | Imprime a árvore de comandos com todos os argumentos | `commands` |
| `ssh-cli schema` | Lista o catálogo de schemas ou imprime um schema | `schema-catalog` ou corpo do schema |
| `ssh-cli doctor` | Alias raiz de `vps doctor` | `vps-doctor` |
| `ssh-cli locale show` | Mostra o idioma resolvido e a camada vencedora | objeto |
| `ssh-cli locale set` | Persiste a preferência de idioma no XDG | objeto |
| `ssh-cli locale clear` | Limpa a preferência de idioma guardada | objeto |
| `ssh-cli tls provider` | Mostra o status do `CryptoProvider` do rustls | `tls-provider` |
| `ssh-cli tls paths` | Mostra a estrutura TLS no XDG | `tls-paths` |
| `ssh-cli tls mtls list` | Lista as identidades de TLS mútuo (mTLS) importadas | `tls-mtls-list` |
| `ssh-cli tls mtls import` | Importa certificado e chave de cliente com um nome válido | `tls-mtls-import` |
| `ssh-cli tls mtls show` | Mostra uma identidade sem material de chave privada | `tls-mtls-show` |
| `ssh-cli tls mtls remove` | Remove uma identidade mTLS | `tls-mtls-remove` |
| `ssh-cli tls acme account create` | Cria uma conta ACME com `--contact` | `tls-acme-account-create` |
| `ssh-cli tls acme account show` | Mostra os metadados da conta ACME | `tls-acme-account-show` |
| `ssh-cli tls acme issue` | Inicia um pedido ACME com `--domain` e imprime o desafio | `tls-acme-challenge` |
| `ssh-cli tls acme complete` | Conclui o pedido ACME depois do desafio | `tls-acme-complete` |
| `ssh-cli tls acme status` | Mostra o status do pedido e do certificado | `tls-acme-status` |
| `ssh-cli tls acme list` | Lista os domínios ACME no XDG | `tls-acme-list` |

### Flags globais: 27 flags que vão antes do subcomando
- Escreva as flags globais antes do subcomando, como em `ssh-cli --config-dir DIR --json vps list`
- O binário também as aceita depois do subcomando, então exemplos antigos continuam funcionando
- O alias `--disableSudo` é aceito onde o global é aceito, antes ou depois do subcomando, e recusado por `vps add` e `vps edit`, que aceitam `--disable-sudo`
- `--timeout` e `--disable-sudo` também existem como flags locais e a local vence
- As flags de redução reduzem coleções de registros (o array de `vps list`, `results` dos envelopes em lote, `entries` do `sftp ls`)
- Em um objeto único como `vps show`, `exec` em um host, `commands` ou `doctor`, só `--select` e `--truncate-content` o reduzem, e o relatório fica em `agent_shape`
- As outras seis, `--filter`, `--limit`, `--sort`, `--dedupe-by`, `--count-only` e `--max-output-bytes`, deixam o objeto único inteiro e são nomeadas em `agent_shape.ignored`
- `--select` nomeia campos dentro de cada registro, então `--select results` devolve objetos vazios e a chamada certa é `--select name,stdout`

| Flag global | Efeito |
| --- | --- |
| `--lang LOCALE` | Idioma da interface só nesta chamada, `en` ou `pt-BR` |
| `-v, --verbose` | Nível de log `-v` info, `-vv` debug, `-vvv` trace |
| `-q, --quiet` | Silencia a saída humana de sucesso |
| `--config-dir DIR` | Isola o diretório de configuração, um caminho `.toml` usa o diretório pai |
| `--no-color` | Desliga as cores ANSI |
| `--output-format FORMAT` | Escolhe o formato de saída, JSON quando o stdout não é TTY |
| `--json` | Força JSON, alias de `--output-format json` |
| `--select PATHS` | Mantém só estes caminhos pontuados em cada registro, alias `--fields` |
| `--filter EXPR` | Mantém registros que casam com `key=value`, `key!=value` ou `key~substring` |
| `--limit N` | Emite no máximo N registros |
| `--sort PATH` | Ordena os registros de forma crescente por um caminho pontuado |
| `--dedupe-by PATH` | Descarta registros posteriores que repetem o valor de um caminho |
| `--count-only` | Troca os registros por uma contagem |
| `--truncate-content CHARS` | Encurta strings longas por caracteres |
| `--max-output-bytes BYTES` | Limita o envelope descartando registros finais |
| `--no-input` | Recusa ler o stdin e falha rápido, uma flag de stdin como `--password-stdin` sai então com 64 |
| `--dry-run` | Imprime o plano de uma operação destrutiva e para |
| `--lock-wait-ms MS` | Limita a espera pelo lock do config em milissegundos, padrão 5000, faixa de 1 a 300000, depois exit 69 |
| `--disable-sudo` | Bloqueia `sudo-exec` e `su-exec` nesta chamada, escrita antes de `vps add` ou `vps edit` ela fica gravada no registro e `--enable-sudo` desfaz |
| `--replace-host-key` | Troca uma chave de host divergente após revisão humana |
| `--allow-plaintext-secrets` | Só para testes: permite segredos em texto puro em repouso |
| `--secrets-key-file PATH` | Usa este arquivo de chave primária de 64 hex em uma chamada |
| `--use-keyring` | Prefere o keyring do SO para a chave primária, e o `secrets init` grava a chave nova nele |
| `--timeout MS` | Timeout padrão em milissegundos, 60000 no SSH e 120000 nos comandos ACME que usam a rede, um `--timeout` local vence |
| `--max-concurrency N` | Limita quantos hosts da frota e quantas conexões do túnel rodam ao mesmo tempo, de 1 a 64, automático quando omitida, qualquer outro valor sai com 2 |
| `--fail-fast` | Para de admitir hosts novos após a primeira falha |
| `--scp-file-concurrency N` | Arquivos SCP concorrentes em uma sessão, nunca acima do `MaxSessions` do servidor |

### Flags locais: depois do subcomando
- Escreva as flags locais depois do subcomando, posicionais primeiro quando a linha de uso pedir
- `[X]` marca um posicional opcional e `<X>` um obrigatório
- Todo comando também aceita as 27 flags globais acima
- Uma flag marcada com `(obrigatória)` faz o comando sair com 2 quando falta, e os posicionais entre ângulos também são obrigatórios
- `--bind`, `--i-accept-network-exposure`, `--timeout-ms` e `--probe-ssh` parecem globais mas são locais, escritas antes do subcomando elas saem com 2
- `--max-chars` é o alias legado de `--max-command-chars`, prefira `--max-command-chars` e `--max-output-chars` em `vps add` e `vps edit`

| Comando | Posicionais e flags locais |
| --- | --- |
| `ssh-cli vps add` | `--name <NAME>` (obrigatória) `--host <HOST>` (obrigatória) `--port <PORT>` `--user <USER>` (obrigatória) `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` `--max-command-chars <N>` `--max-output-chars <N>` `--max-chars <N>` `--sudo-password <SUDO_PASSWORD>` `--sudo-password-stdin` `--su-password <SU_PASSWORD>` `--su-password-stdin` `--disable-sudo` `--tag <TAG>` `--tls` `--tls-sni <NAME>` `--tls-client-cert <PATH>` `--tls-client-key <PATH>` `--tls-ca <PATH>` `--check` |
| `ssh-cli vps list` | `--tag <TAG>` |
| `ssh-cli vps remove` | `<NAME>` |
| `ssh-cli vps rename` | `<NAME>` `<NEW_NAME>` |
| `ssh-cli vps edit` | `<NAME>` `--name <NEW>` `--host <HOST>` `--port <PORT>` `--user <USER>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` `--max-command-chars <N>` `--max-output-chars <N>` `--max-chars <N>` `--sudo-password <SUDO_PASSWORD>` `--sudo-password-stdin` `--su-password <SU_PASSWORD>` `--su-password-stdin` `--disable-sudo` `--enable-sudo` `--tls` `--no-tls` `--tls-sni <NAME>` `--tls-client-cert <PATH>` `--tls-client-key <PATH>` `--tls-ca <PATH>` `--tag <TAG>` `--clear-tags` `--no-key` `--no-agent-socket` `--clear-sudo-password` `--clear-su-password` `--no-tls-sni` `--no-tls-client-cert` `--no-tls-client-key` `--no-tls-ca` |
| `ssh-cli vps show` | `<NAME>` |
| `ssh-cli vps path` | nenhuma |
| `ssh-cli vps doctor` | `--probe-ssh` `--hosts <LIST>` |
| `ssh-cli vps export` | `--include-secrets` `-o, --output <PATH>` `--i-understand-secrets-on-stdout` |
| `ssh-cli vps import` | `--file <PATH>` (obrigatória) `--allow-incomplete` |
| `ssh-cli connect` | `<NAME>` |
| `ssh-cli exec` | `<VPS> <COMMAND>` `--all` `--hosts <LIST>` `--tags <LIST>` `--use-active` `--step <CMD>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` `--description <DESCRIPTION>` |
| `ssh-cli sudo-exec` | `<VPS> <COMMAND>` `--all` `--hosts <LIST>` `--tags <LIST>` `--use-active` `--step <CMD>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--sudo-password <SUDO_PASSWORD>` `--sudo-password-stdin` `--timeout <MS>` `--description <DESCRIPTION>` |
| `ssh-cli su-exec` | `<VPS> <COMMAND>` `--all` `--hosts <LIST>` `--tags <LIST>` `--use-active` `--step <CMD>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--su-password <SU_PASSWORD>` `--su-password-stdin` `--timeout <MS>` `--description <DESCRIPTION>` |
| `ssh-cli scp upload` | `[VPS] [LOCAL] [REMOTE]...` `--all` `--hosts <LIST>` `--src <PATH>` `--dest <DIR>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` |
| `ssh-cli scp download` | `[VPS] [REMOTE] [LOCAL]...` `--all` `--hosts <LIST>` `--src <PATH>` `--dest <DIR>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` |
| `ssh-cli sftp upload` | `[VPS] [LOCAL] [REMOTE]...` `--all` `--hosts <LIST>` `--src <PATH>` `--dest <DIR>` `-r, --recursive` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` |
| `ssh-cli sftp download` | `[VPS] [REMOTE] [LOCAL]...` `--all` `--hosts <LIST>` `--src <PATH>` `--dest <DIR>` `-r, --recursive` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` |
| `ssh-cli sftp ls` | `<VPS_NAME>` `<REMOTE>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` |
| `ssh-cli sftp mkdir` | `<VPS_NAME>` `<REMOTE>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` |
| `ssh-cli sftp rmdir` | `<VPS_NAME>` `<REMOTE>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` |
| `ssh-cli sftp rm` | `<VPS_NAME>` `<REMOTE>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` |
| `ssh-cli sftp stat` | `<VPS_NAME>` `<REMOTE>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` |
| `ssh-cli sftp rename` | `<VPS_NAME>` `<FROM>` `<TO>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` |
| `ssh-cli tunnel` | `<VPS_NAME>` `<LOCAL_PORT>` `[REMOTE_HOST]` `[REMOTE_PORT]` `--socks5` `--remote-socket <PATH>` `--reverse` `--timeout-ms <MS>` (obrigatória) `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--bind <ADDR>` `--i-accept-network-exposure` |
| `ssh-cli health-check` | `[VPS_NAME]` `--all` `--hosts <LIST>` `--use-active` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` |
| `ssh-cli secrets status` | nenhuma |
| `ssh-cli secrets init` | `--keyring` `--force` |
| `ssh-cli secrets reencrypt` | nenhuma |
| `ssh-cli completions` | `<SHELL>` |
| `ssh-cli commands` | nenhuma |
| `ssh-cli schema` | `[NAME]` |
| `ssh-cli doctor` | `--probe-ssh` `--hosts <LIST>` |
| `ssh-cli locale show` | nenhuma |
| `ssh-cli locale set` | `<LOCALE>` |
| `ssh-cli locale clear` | nenhuma |
| `ssh-cli tls provider` | nenhuma |
| `ssh-cli tls paths` | nenhuma |
| `ssh-cli tls mtls list` | nenhuma |
| `ssh-cli tls mtls import` | `--name <NAME>` (obrigatória) `--cert <PATH>` (obrigatória) `--key <PATH>` (obrigatória) |
| `ssh-cli tls mtls show` | `<NAME>` |
| `ssh-cli tls mtls remove` | `<NAME>` |
| `ssh-cli tls acme account create` | `--staging` `--contact <URL>...` (obrigatória) `--force` |
| `ssh-cli tls acme account show` | nenhuma |
| `ssh-cli tls acme issue` | `--domain <DOMAIN>` (obrigatória) `--staging` `--print-challenge` |
| `ssh-cli tls acme complete` | `--domain <DOMAIN>` (obrigatória) |
| `ssh-cli tls acme status` | `--domain <DOMAIN>` |
| `ssh-cli tls acme list` | nenhuma |

### Rotina diária do operador
- Liste os hosts com `ssh-cli vps list --json`
- Mostre um host com `ssh-cli vps show demo --json`, os segredos continuam mascarados
- Altere campos com `ssh-cli vps edit demo --timeout 90000`
- Troque o método de autenticação com `ssh-cli vps edit demo --key ~/.ssh/id_ed25519`, `--password-stdin` ou `--use-agent`, cada uma limpa os outros métodos
- Marque o host ativo com `ssh-cli connect demo`, alcance-o somente com `--use-active`, como em `ssh-cli exec --use-active "uptime" --json`
- Nunca mande dados por cano ao `exec`, que não repassa o stdin: dê `</dev/null` a um comando que lê a entrada e envie os dados como arquivo
- Rode trabalho privilegiado com `ssh-cli sudo-exec demo "systemctl status nginx" --json`
- Eleve com `ssh-cli su-exec` quando a senha de `su` está guardada no registro do host
- Transfira arquivos regulares com `ssh-cli scp upload demo ./app.tgz /tmp/app.tgz`, sem diretórios e sem `-r`
- Mova árvores de diretórios com `ssh-cli sftp upload --recursive demo ./dir /tmp/dir`
- Baixe com `ssh-cli scp download demo /var/log/app.log ./app.log`
- Interprete a transferência com `--json`, o evento é `scp-transfer` (`docs/schemas/scp-transfer.schema.json`)
- As flags do SCP espelham o `exec`: `--timeout`, `--password-stdin`, `--key`, `--key-passphrase` e `--key-passphrase-stdin`
- Um arquivo local ou remoto ausente sai com 66 e `file not found: <path>` sem prefixo `SCP:` empilhado
- Um download com falha deixa o caminho final intacto, grava `<random>.ssh-cli.partial` na pasta do destino e renomeia de forma atômica
- O download SCP propaga uma falha de `sync_data` antes da renomeação (G9)
- O envio transmite em blocos de 32 KiB e nunca carrega o arquivo inteiro na RAM
- A CLI tenta preservar mtime e modo, mas sem garantia, então leia `mtime_preserved` e `durable` no evento `scp-transfer` em vez de supor
- Um download de um servidor OpenSSH do Windows ignora o modo recebido, por `scp` e por `sftp`, e mantém o modo do arquivo local existente ou o padrão do sistema
- O envio de um arquivo local somente leitura a um servidor Windows deve deixar o arquivo somente leitura lá
- Gerencie a chave primária com `ssh-cli secrets status`, `ssh-cli secrets init` e `ssh-cli secrets reencrypt`, nenhum imprime a chave
- O keyring ainda pode aceitar o alias legado `secrets-master-key` na leitura
- Eventos de sucesso quando o JSON está efetivo: `vps-added`, `vps-edited` (ou `vps-renamed` quando `--name` renomeia), `vps-removed`, `vps-connected` e `vps-import`
- O catálogo de schemas está em [docs/schemas/README.md](schemas/README.md)

### Saída esperada sem host
- Estes comandos não precisam de servidor SSH, então toda saída abaixo foi medida no binário 0.5.7 com um `--config-dir` descartável
- `CONFIG_DIR` representa esse diretório
- As saídas são JSON porque o stdout não é TTY, acrescente `--json` em um terminal
- `vps list` imprime um array, `vps show` imprime um objeto, e `vps path`, `connect` e `vps remove` imprimem um documento de evento

```bash
ssh-cli vps list --json --select name,host,user
ssh-cli vps show web1 --json
ssh-cli vps path --json
ssh-cli connect demo --json
ssh-cli vps remove web1 --json
```

```json
[{"host":"203.0.113.10","name":"demo","user":"ubuntu"},{"host":"203.0.113.11","name":"web1","user":"ubuntu"}]
{"name":"web1","host":"203.0.113.11","port":22,"user":"ubuntu","password":"***","key_path":null,"key_passphrase":null,"sudo_password":null,"su_password":null,"timeout_ms":60000,"max_command_chars":1000,"max_output_chars":100000,"disable_sudo":false,"schema_version":3,"added_at":"2026-12-24T05:18:23.700448051+00:00","tags":["prod"]}
{"ok":true,"event":"vps-path","path":"CONFIG_DIR/config.toml"}
{"ok":true,"event":"vps-connected","name":"demo"}
{"ok":true,"event":"vps-removed","name":"web1"}
```

- `vps show` mascara um segredo guardado com três asteriscos e imprime um ausente como `null`, `added_at` varia
- Com `--output-format text`, `vps list` preenche a coluna `PASSWORD` com três asteriscos para um host que guarda senha e com `(not set)` para um host que usa só chave ou o agente
- `vps show` em modo texto imprime `(not set)` em todo campo vazio, como `Key path`, `Key passphrase` e `Agent socket`, e o rótulo não é traduzido
- `doctor` e `vps doctor` imprimem o mesmo documento `vps-doctor`, `ssh_probe` fica null até o `--probe-ssh` rodar, e o `--select` o reduz aos caminhos pedidos mais `agent_shape`, que é a segunda forma que o schema publica
- O `--hosts` nesses dois comandos escolhe os hosts a sondar, e sai com 64 sem o `--probe-ssh`

```bash
ssh-cli doctor --json
```

```json
{"event":"vps-doctor","local":{"active_file":"CONFIG_DIR/active","active_vps":null,"config_dir_exposed":false,"config_dir_permissions":"0700","config_path":"CONFIG_DIR/config.toml","exists":true,"hosts":2,"invalid_host_names":[],"known_hosts":"CONFIG_DIR/known_hosts","layer":"--config-dir","permissions":"600","runtime":{"arch":"x86_64","is_ci":false,"is_container":false,"is_termux":false,"is_wsl":false,"os":"linux","sandbox":null},"schema_version":3,"secrets_at_rest":"encrypted","secrets_key_file":"CONFIG_DIR/secrets.key","secrets_key_source":"xdg_file","secrets_plaintext_opt_out":false,"telemetry":false},"ok":true,"ssh_probe":null}
```

- Um diretório novo mostra `config_dir_exposed` false, `config_dir_permissions` `0700` e `invalid_host_names` vazio
- `secrets status` imprime um objeto sem `event`, `secrets init` e `secrets reencrypt` imprimem um evento, e nenhum imprime a chave

```bash
ssh-cli secrets status --json
ssh-cli secrets init --json
ssh-cli secrets reencrypt --json
```

```json
{"at_rest":"encrypted","encryption_active":true,"key_file":"CONFIG_DIR/secrets.key","key_source":"xdg_file","plaintext_opt_out":false}
{"ok":true,"event":"secrets-init","force":false,"key_file":"CONFIG_DIR/secrets.key","key_source":"xdg_file","reencrypted_hosts":0}
{"ok":true,"event":"secrets-reencrypt","hosts":2}
```

- `secrets init` rodou em um diretório novo sem hosts, então `reencrypted_hosts` é 0
- `secrets init` recusa sobrescrever uma chave existente com exit 64 até passar `--force`, e também recusa quando o cadastro já tem segredo cifrado
- O `at_rest` e o `secrets_at_rest` do `doctor` dizem `plaintext` enquanto houver um segredo guardado em claro, mesmo quando existe chave, e o `secrets reencrypt` conserta, e sem nenhum segredo guardado dizem como o próximo seria guardado
- `commands` lista a árvore inteira, `schema` lista os 25 schemas embutidos e `locale` imprime objetos sem `event`
- `locale show` nomeia a camada vencedora em `source`, por exemplo `cli_flag`, `persisted` ou `system`
- `completions <SHELL>` imprime o script como texto puro para `bash`, `elvish`, `fish`, `powershell` ou `zsh`, qualquer outro shell sai com 2

```bash
ssh-cli commands | jaq -c '{bin,event,ok,version,top:(.tree.subcommands|map(.name))}'
ssh-cli schema | jaq -c '{event,ok,count:(.schemas|length)}'
ssh-cli locale show --json
ssh-cli locale set pt-BR --json
ssh-cli locale clear --json
```

```json
{"bin":"ssh-cli","event":"commands","ok":true,"version":"0.5.7","top":["vps","connect","exec","sudo-exec","su-exec","scp","sftp","tunnel","health-check","secrets","completions","commands","schema","doctor","locale","tls"]}
{"event":"schema-catalog","ok":true,"count":25}
{"available":["en","pt-BR"],"current":"en","direction":"ltr","persisted_raw":null,"preference_path":"CONFIG_DIR/lang","resolved":"en","script":"Latn","source":"cli_flag","system_raw":"pt-BR"}
{"applies":"next_invocation_unless_overridden","lang":"pt-BR","ok":true,"path":"CONFIG_DIR/lang"}
{"cleared":true,"ok":true}
```

- Os comandos TLS leem e gravam a árvore `tls/` sob o diretório de configuração e não tocam a rede, exceto `tls acme account create`, `tls acme issue` e `tls acme complete`

```bash
ssh-cli tls provider --json
ssh-cli tls paths --json
ssh-cli tls mtls list --json
ssh-cli tls mtls show edge --json
ssh-cli tls mtls remove edge --json
ssh-cli tls acme account show --json
ssh-cli tls acme list --json
ssh-cli tls acme status --json
```

```json
{"ok":true,"event":"tls-provider","installed":true,"min_rustls":"0.23.18","provider":"aws_lc_rs","stack":"rustls+aws_lc_rs"}
{"ok":true,"event":"tls-paths","acme_account":"CONFIG_DIR/tls/acme/account.json","acme_dir":"CONFIG_DIR/tls/acme","mtls_dir":"CONFIG_DIR/tls/mtls","tls_root":"CONFIG_DIR/tls"}
{"ok":true,"event":"tls-mtls-list","identities":[]}
{"ok":true,"event":"tls-mtls-show","cert_path":"CONFIG_DIR/tls/mtls/edge/cert.pem","key_path":"CONFIG_DIR/tls/mtls/edge/key.pem","name":"edge"}
{"ok":true,"event":"tls-mtls-remove","name":"edge"}
{"ok":true,"event":"tls-acme-account-show","directory":null,"path":"CONFIG_DIR/tls/acme/account.json","present":false}
{"ok":true,"event":"tls-acme-list","domains":[]}
{"ok":true,"event":"tls-acme-status","domains":[]}
```

- `tls mtls show` e `tls mtls remove` rodaram depois de `tls mtls import --name edge`, cuja saída está na seção TLS
- `tls acme status` sem `--domain` lista todos os domínios, e com `--domain example.com` imprime uma entrada com `has_cert`, `has_key` e `has_pending_order`

### Comandos que exigem host: o que imprimem
- Estes comandos precisam de um servidor SSH ou do servidor ACME, então a tabela lista os campos dos schemas publicados e os blocos depois dela mostram as execuções medidas
- `objeto` significa um objeto simples sem campo `event`, e `Campos` nomeia os campos que sempre aparecem
- Rode `ssh-cli schema <NAME>` para ler o contrato completo de qualquer evento

| Comando | Imprime | Campos |
| --- | --- | --- |
| `ssh-cli exec` | objeto ou `exec-batch` | `target_resolved`, `target_source`, `active_fallback`, `stdout`, `stderr`, `truncated_stdout`, `truncated_stderr`, `duration_ms` e `exit_code`, mais `stdout_base64` e `stderr_base64` só quando há bytes que não são UTF-8 válido |
| `ssh-cli sudo-exec` | objeto ou `exec-batch` | os mesmos campos do `exec` |
| `ssh-cli su-exec` | objeto ou `exec-batch` | os mesmos campos do `exec` |
| `ssh-cli scp upload` | `scp-transfer` ou `scp-batch` | `ok`, `event`, `target_resolved`, `target_source`, `direction`, `vps`, `local`, `remote`, `bytes`, `duration_ms`, mais `mtime_preserved` e `durable` |
| `ssh-cli scp download` | `scp-transfer` ou `scp-batch` | os mesmos campos do `scp upload` |
| `ssh-cli sftp upload` | `sftp-transfer` ou `sftp-batch` | `ok`, `event`, `target_resolved`, `target_source`, `direction`, `vps`, `local`, `remote`, `bytes`, `duration_ms` e `skipped`, mais `recursive` só com `--recursive` |
| `ssh-cli sftp download` | `sftp-transfer` ou `sftp-batch` | os mesmos campos do `sftp upload` |
| `ssh-cli sftp ls` | `sftp-list` | `ok`, `event`, `vps`, `path` e `entries` com `name`, `path`, `kind` e, quando existem, `size` e `mode` |
| `ssh-cli sftp mkdir` | `sftp-fs-op` | `ok`, `event`, `op`, `vps`, `path` e `duration_ms` |
| `ssh-cli sftp rmdir` | `sftp-fs-op` | os mesmos campos do `sftp mkdir` |
| `ssh-cli sftp rm` | `sftp-fs-op` | os mesmos campos do `sftp mkdir` |
| `ssh-cli sftp stat` | `sftp-fs-op` | os mesmos campos do `sftp mkdir`, mais `kind` e, quando existem, `size`, `mode` e `mtime` |
| `ssh-cli sftp rename` | `sftp-fs-op` | os mesmos campos do `sftp mkdir`, mais `to` |
| `ssh-cli tunnel` | `tunnel_listening` e depois `tunnel_closed` | `ok`, `event`, `vps`, `local_port`, `remote_host`, `remote_port`, `timeout_ms`, `bind` e `mode`, depois `reason`, `forwards_served`, `forwards_failed`, `capacity_waits` e `duration_ms` |
| `ssh-cli health-check` | objeto ou `health-check-batch` | `name`, `target_resolved`, `target_source`, `status` e `latency_ms` |
| `ssh-cli tls acme account create` | `tls-acme-account-create` | `present`, `path` e `directory` |
| `ssh-cli tls acme issue` | `tls-acme-challenge` | `domain`, `directory`, `order_url`, `dns_name`, `dns_value`, `created_at` e `next_command` |
| `ssh-cli tls acme complete` | `tls-acme-complete` | `domain`, `has_cert`, `has_key`, `has_pending_order`, `cert_path` e `key_path` |

- Os envelopes de lote trazem `batch_run_id`, `max_concurrency` e `results`, e cada resultado começa com `name` mais `ok` ou `status`
- Estas linhas rodaram contra um `sshd` descartável em 127.0.0.1 com um host chamado `lab`, os caminhos local e remoto dividem um disco sob `/tmp/lab` e `duration_ms` varia
- A saída do `sudo-exec` é da 0.5.6, em que a conta de teste tinha sudo sem senha e ele imprimiu uid 0, e o `su-exec` sem senha de su guardada sai com 64 e `su_password_missing`
- As linhas do ACME vêm das structs do código-fonte, porque nenhum servidor ACME foi contatado

```bash
ssh-cli sudo-exec lab "id -u" --json
ssh-cli exec lab "echo one" --step "echo two" --json
ssh-cli connect lab --json
ssh-cli exec --use-active "echo active" --json
ssh-cli health-check lab --json
ssh-cli health-check --use-active --json
```

```json
{"target_resolved":"lab","target_source":"argv","host_resolved":"lab","host_source":"argv","active_fallback":false,"stdout":"0\n","stderr":"","exit_code":0,"truncated_stdout":false,"truncated_stderr":false,"duration_ms":195}
{"active_fallback":false,"command":"echo one","duration_ms":5,"exit_code":0,"host_resolved":"lab","host_source":"argv","stderr":"","stdout":"one\n","step":0,"target_resolved":"lab","target_source":"argv","truncated_stderr":false,"truncated_stdout":false}
{"active_fallback":false,"command":"echo two","duration_ms":2,"exit_code":0,"host_resolved":"lab","host_source":"argv","stderr":"","stdout":"two\n","step":1,"target_resolved":"lab","target_source":"argv","truncated_stderr":false,"truncated_stdout":false}
{"ok":true,"event":"vps-connected","name":"lab"}
{"target_resolved":"lab","target_source":"active_marker","host_resolved":"lab","host_source":"active_marker","active_fallback":true,"stdout":"active\n","stderr":"","exit_code":0,"truncated_stdout":false,"truncated_stderr":false,"duration_ms":4}
{"name":"lab","target_resolved":"lab","target_source":"argv","host_resolved":"lab","host_source":"argv","status":"ok","latency_ms":37}
{"name":"lab","target_resolved":"lab","target_source":"active_marker","host_resolved":"lab","host_source":"active_marker","status":"ok","latency_ms":36}
```

- `--step` imprime um objeto por passo com `step` (base 0) e `command`, e o comando posicional é o passo 0
- `--use-active` mostra `target_source` `active_marker` e, no `exec`, `active_fallback` true

```bash
ssh-cli scp upload lab /tmp/lab/payload.bin /tmp/lab/up.bin --json
ssh-cli scp download lab /tmp/lab/up.bin /tmp/lab/down.bin --json
ssh-cli scp upload --all /tmp/lab/payload.bin /tmp/lab/up_all.bin --json
ssh-cli --scp-file-concurrency 2 scp upload lab /tmp/lab/mm1 /tmp/lab/mm2 /tmp/lab/multi --json
```

```json
{"ok":true,"event":"scp-transfer","target_resolved":"lab","target_source":"argv","host_resolved":"lab","host_source":"argv","direction":"upload","vps":"lab","local":"/tmp/lab/payload.bin","remote":"/tmp/lab/up.bin","bytes":14,"duration_ms":7,"mtime_preserved":true,"durable":true}
{"ok":true,"event":"scp-transfer","target_resolved":"lab","target_source":"argv","host_resolved":"lab","host_source":"argv","direction":"download","vps":"lab","local":"/tmp/lab/down.bin","remote":"/tmp/lab/up.bin","bytes":14,"duration_ms":13,"mtime_preserved":true,"durable":true}
{"event":"scp-batch","target_source":"selector","host_source":"selector","batch_run_id":"01a2a681-7d2c-7b53-b349-678abb3fd6b7","direction":"upload","max_concurrency":64,"results":[{"name":"lab","ok":true,"bytes":14,"duration_ms":6,"local":"/tmp/lab/payload.bin"},{"name":"lab2","ok":true,"bytes":14,"duration_ms":7,"local":"/tmp/lab/payload.bin"}]}
{"event":"scp-batch","target_source":"argv","host_source":"argv","batch_run_id":"01a2a681-7d64-7362-a8c4-787980e8903f","direction":"upload","max_concurrency":64,"results":[{"name":"/tmp/lab/mm1","ok":true,"bytes":2,"duration_ms":6,"local":"/tmp/lab/mm1"},{"name":"/tmp/lab/mm2","ok":true,"bytes":2,"duration_ms":7,"local":"/tmp/lab/mm2"}]}
```

- Um resultado de lote nomeia o host em `name`, exceto no SCP de vários arquivos, onde `name` é o arquivo local e `target_source` é `argv`
- O diretório de destino de um SCP de vários arquivos precisa existir antes, senão cada resultado informa `file not found`
- `--scp-file-concurrency N` abre N canais SCP paralelos em uma sessão para uma transferência de vários arquivos, e o padrão é 1
- Mantenha N até o `MaxSessions` do servidor, porque a CLI pede de novo um canal recusado por cerca de 1,5 segundo e então falha com `channel_failed`

```bash
ssh-cli sftp upload lab /tmp/lab/payload.bin /tmp/lab/sf.bin --json
ssh-cli sftp download lab /tmp/lab/sf.bin /tmp/lab/sf_down.bin --json
ssh-cli sftp upload --recursive lab /tmp/lab/tree /tmp/lab/tree2 --json
ssh-cli sftp ls lab /tmp/lab/tree2 --json
ssh-cli sftp mkdir lab /tmp/lab/newdir --json
ssh-cli sftp stat lab /tmp/lab/payload.bin --json
ssh-cli sftp rename lab /tmp/lab/newdir /tmp/lab/newdir2 --json
ssh-cli sftp rmdir lab /tmp/lab/newdir2 --json
ssh-cli sftp rm lab /tmp/lab/sf.bin --json
ssh-cli --max-concurrency 1 sftp upload --hosts lab,lab2 /tmp/lab/payload.bin /tmp/lab/hosts.bin --json
```

```json
{"ok":true,"event":"sftp-transfer","target_resolved":"lab","target_source":"argv","host_resolved":"lab","host_source":"argv","direction":"upload","vps":"lab","local":"/tmp/lab/payload.bin","remote":"/tmp/lab/sf.bin","bytes":14,"duration_ms":3,"skipped":0}
{"ok":true,"event":"sftp-transfer","target_resolved":"lab","target_source":"argv","host_resolved":"lab","host_source":"argv","direction":"download","vps":"lab","local":"/tmp/lab/sf_down.bin","remote":"/tmp/lab/sf.bin","bytes":14,"duration_ms":4,"skipped":0}
{"ok":true,"event":"sftp-transfer","target_resolved":"lab","target_source":"argv","host_resolved":"lab","host_source":"argv","direction":"upload","vps":"lab","local":"/tmp/lab/tree","remote":"/tmp/lab/tree2","bytes":4,"duration_ms":6,"recursive":true,"skipped":1}
{"ok":true,"event":"sftp-list","vps":"lab","path":"/tmp/lab/tree2","entries":[{"name":"a.txt","path":"/tmp/lab/tree2/a.txt","kind":"file","size":2,"mode":33188},{"name":"sub","path":"/tmp/lab/tree2/sub","kind":"dir","size":4096,"mode":16877}]}
{"ok":true,"event":"sftp-fs-op","op":"mkdir","vps":"lab","path":"/tmp/lab/newdir","duration_ms":45}
{"ok":true,"event":"sftp-fs-op","op":"stat","vps":"lab","path":"/tmp/lab/payload.bin","duration_ms":0,"kind":"file","size":14,"mode":33188,"mtime":1798089805}
{"ok":true,"event":"sftp-fs-op","op":"rename","vps":"lab","path":"/tmp/lab/newdir","to":"/tmp/lab/newdir2","duration_ms":43}
{"ok":true,"event":"sftp-fs-op","op":"rmdir","vps":"lab","path":"/tmp/lab/newdir2","duration_ms":44}
{"ok":true,"event":"sftp-fs-op","op":"rm","vps":"lab","path":"/tmp/lab/sf.bin","duration_ms":43}
{"event":"sftp-batch","target_source":"selector","host_source":"selector","batch_run_id":"01a2a681-f754-7dc0-97e0-5e1e83a3db69","direction":"upload","max_concurrency":1,"results":[{"name":"lab","ok":true,"bytes":14,"duration_ms":3,"local":"/tmp/lab/payload.bin","skipped":0},{"name":"lab2","ok":true,"bytes":14,"duration_ms":2,"local":"/tmp/lab/payload.bin","skipped":0}]}
```

- As entradas de `sftp ls` trazem `kind` (`dir`, `file`, `symlink` ou `other`), `size` e `mode` como número decimal, e `sftp stat` acrescenta `mtime` em segundos desde 1970
- Uma transferência recursiva acrescenta `recursive` true, `bytes` soma os bytes dos arquivos copiados e `skipped` é 1 aqui porque a árvore tem um link
- `lab` e `lab2` dividem um disco aqui, então `--max-concurrency 1` roda um depois do outro, porque ao mesmo tempo eles disputam o nome novo e um falha com `remote_refused`

```bash
ssh-cli tunnel lab 18081 --socks5 --timeout-ms 1500 --json
ssh-cli tunnel lab 18082 --remote-socket /run/user/1000/bus --timeout-ms 1500 --json
ssh-cli tunnel lab 18083 127.0.0.1 0 --reverse --timeout-ms 1500 --json
```

```json
{"ok":true,"event":"tunnel_listening","vps":"lab","local_port":18081,"remote_host":"*","remote_port":0,"timeout_ms":1500,"bind":"127.0.0.1","mode":"socks5"}
{"ok":true,"event":"tunnel_listening","vps":"lab","local_port":18082,"remote_host":"/run/user/1000/bus","remote_port":0,"timeout_ms":1500,"bind":"127.0.0.1","mode":"streamlocal"}
{"ok":true,"event":"tunnel_listening","vps":"lab","local_port":34791,"remote_host":"127.0.0.1","remote_port":18083,"timeout_ms":1500,"bind":"127.0.0.1","mode":"reverse"}
```

- Só o primeiro documento de cada túnel aparece, e um que fica até o prazo também imprime `tunnel_closed` com `reason` `deadline` e sai com 0
- Sob `--reverse` com `REMOTE_PORT` 0 o servidor alocou a porta e ela voltou em `local_port`, enquanto `remote_port` repete a porta local que você passou

```bash
ssh-cli health-check dead --json
ssh-cli exec badkey "id" --json
ssh-cli --fail-fast --max-concurrency 1 exec --hosts dead,lab "echo hi" --json
```

```json
{"exit_code":74,"error_code":"connection_failed","message":"ssh connection failed: TCP dial failed for 127.0.0.1:1: Connection refused (os error 111)","error_class":"transient","retryable":true,"suggestion":"check the host and the port; if the server expects TLS there, run `vps edit NAME --tls`, with --tls-client-cert and --tls-client-key if it requires mTLS; otherwise retry at most twice with exponential full-jitter backoff (exit 74)","target_resolved":"dead","target_source":"argv","host_resolved":"dead","host_source":"argv","active_fallback":false}
{"exit_code":77,"error_code":"authentication_failed","message":"ssh authentication failed; try --password-stdin, --key PATH, --key-passphrase-stdin, or verify the user","error_class":"permanent","retryable":false,"suggestion":"change credentials (--key / --password-stdin) or host-key policy; do not blind-retry","target_resolved":"badkey","target_source":"argv","host_resolved":"badkey","host_source":"argv","active_fallback":false}
{"event":"exec-batch","batch_run_id":"01a2a67a-2eb1-7172-8efd-a8be8dc63ef1","max_concurrency":1,"results":[{"name":"dead","ok":false,"stdout":"","stderr":"ssh connection failed: TCP dial failed for 127.0.0.1:1: Connection refused (os error 111)","duration_ms":0,"error":"ssh connection failed: TCP dial failed for 127.0.0.1:1: Connection refused (os error 111)","error_code":"connection_failed","retryable":true},{"name":"lab","ok":false,"stdout":"","stderr":"not attempted (fail-fast stopped admission)","duration_ms":0,"error":"not attempted (fail-fast stopped admission)","error_code":"not_attempted","retryable":true}]}
{"exit_code":1,"error_code":"partial_failure","message":"2/2 hosts failed during exec","error_class":"partial","retryable":false,"suggestion":"repeat only the rows with retryable true; the others need a fix first"}
```

- `dead` aponta para uma porta loopback fechada e `badkey` usa uma chave em que o servidor não confia, então os envelopes são exit 74 `connection_failed` (repetível) e exit 77 `authentication_failed` (permanente)
- Os erros de `health-check` e de `exec` em um host trazem `target_resolved` e `target_source`, e um host desconhecido não traz nenhum dos dois
- Com `--fail-fast` o host que nunca foi iniciado aparece em `results` com `ok` false e `not attempted (fail-fast stopped admission)`, e o processo sai com 1 e `partial_failure` no stderr


## SFTP

### Integridade, árvores e metadados
- Prefira a linha de produto 0.5.3 ou mais nova para todo trabalho SFTP
- A G1 corrigiu o truncamento no envio, versões anteriores podiam abrir o arquivo remoto com atributos que zeravam o conteúdo
- Verifique com checksum no destino e nunca confie só em contagens de bytes informadas pelo cliente (G15)
- Árvores recursivas usam `sftp upload --recursive` e `sftp download --recursive`, sem seguir link simbólico e com tetos de profundidade e listagem
- O `sftp ls` e o `sftp download --recursive` param com exit 64 assim que uma pasta passa de 100000 entradas, e o limite é por pasta
- A árvore inteira é listada e conferida antes da primeira gravação, e um nome que não é UTF-8, ou que tem caractere de controle ou barra invertida, sai com 64 sem copiar nada
- `skipped` no JSON do `sftp-transfer` conta os links, FIFOs e dispositivos que a árvore deixou de fora, então leia esse número antes de dar a cópia por completa
- Em um download, uma subpasta local que é link é recusada, enquanto a própria pasta de destino pode ser um
- O `sftp download --recursive` de uma pasta remota que é link sai com 64
- Um arquivo remoto que aparece com o nome final durante um envio fica como está, e o envio falha com `remote_refused`
- Uma pasta que a CLI cria nunca fica aberta a grupo ou outros além do que a origem permite
- Duas origens com o mesmo nome final, como `a/x b/x`, saem com 64 em vez de uma substituir a outra
- Em um download de frota esse erro fica na linha do host como `invalid_argument`, e o lote sai com 1
- Um FIFO ou um dispositivo no servidor sai com 64 no `sftp` antes de o arquivo ser aberto, e o `scp download` de um FIFO do OpenSSH falha na hora com `remote_refused`
- Um `scp upload` para um FIFO que ninguém lê fica preso até o prazo e pode deixar o `scp` do servidor esperando lá, e o erro não avisa, então confira o servidor antes de repetir
- O destino local do download de um único arquivo sai com 64 quando é uma pasta, um link para pasta, um FIFO ou um dispositivo, então escreva o nome completo do arquivo, e um link para arquivo é trocado pelo arquivo
- SETSTAT envia `atime` e `mtime` juntos (G3) e um `set_metadata` mutante falha fechado, sem aplicar nada pela metade (G4)
- Os bits de permissão são mascarados por direção: o upload usa `SFTP_PERM_MASK` (`0o7777`, G12) e o download usa `SFTP_PERM_MASK_UNTRUSTED` (`0o0777`)
- Assim um servidor hostil não consegue pôr setuid, setgid ou sticky no arquivo que você acabou de baixar (A3)
- O cancelamento de multi-arquivo e lote mantém `results.len() == input.len()` com o restante cancelado preenchido (G5/G17)
- `sftp ls` e `sftp stat` escapam `\n` e `\t` de um nome remoto no modo texto, então um nome forjado não adiciona linhas
- O JSON de agente usa os schemas `sftp-transfer`, `sftp-list`, `sftp-fs-op` e `sftp-batch` em `docs/schemas/`

### Transferência interrompida por SCP ou SFTP
- Um `sftp upload` de um arquivo novo vai para um nome temporário na mesma pasta e é renomeado no fim, então um corte pelo prazo, por SIGHUP, por SIGINT ou por SIGTERM não deixa nada com o nome final
- Um upload por `scp`, um upload por `sftp` sobre um arquivo que já existe e um upload por `sftp` para uma pasta em que o servidor proíbe renomear ou apagar gravam direto no nome final, então o mesmo corte pode deixar metade do arquivo lá
- Em uma pasta de um servidor OpenSSH que deixa criar e não deixa apagar, o `sftp upload` termina com sucesso, uma linha de erro no stderr traz o caminho do `.ssh-cli.partial` que sobrou, e os próximos arquivos da pasta vão direto para o nome final
- Um upload por `sftp` sobre um arquivo existente primeiro tira as permissões de grupo e de outros que o arquivo local não tem, e só depois envia o conteúdo
- Um envio por `scp` sobre um arquivo existente mantém a permissão antiga até o fim da cópia, então quem lia o conteúdo antigo pode ler o novo enquanto ele chega, e o `sftp` não tem esse limite
- Um envio sobre um arquivo existente termina com a permissão do arquivo local, como faz o `scp -p`, então um arquivo 644 enviado sobre um 600 o deixa em 644, por `scp` e por `sftp`
- O `scp` envia o nome real do arquivo, inclusive com barra invertida em servidor POSIX, e o `scp upload` sai com 64 para um arquivo local com quebra de linha no nome
- Em servidor POSIX o caminho remoto do `scp upload` e do `scp download` de um único arquivo pode ter quebra de linha, enquanto o `sftp` sai com 64 para um caminho remoto com caractere de controle
- Envie um arquivo com quebra de linha no nome por `sftp upload`, com um caminho remoto completo sem a quebra
- O `scp upload` de um arquivo local sem permissão de leitura falha antes de criar algo no servidor
- O `scp` de vários arquivos recusa um arquivo quando o destino já tem uma pasta com o nome dele
- O `scp download` de um arquivo de `/proc` chega vazio, porque ele se anuncia com tamanho 0, e o `scp upload` de um sai com 64 e deixa o arquivo do servidor como estava, então use o `sftp`, que leva o conteúdo nos dois sentidos
- Um `sftp download` de um arquivo que cresce durante a cópia termina no tamanho do começo, e um envio manda o que existia no começo, os dois com saída 0
- Um log que está vazio quando a cópia começa chega vazio, com saída 0, mesmo quando cresce durante a cópia
- Um arquivo de `/sys` tem menos conteúdo do que anuncia, então o `scp` e o `sftp` falham com saída 74 nos dois sentidos, e o `exec` com `cat` lê um remoto, enquanto o `sftp download` diz `retryable: true` ali embora a repetição falhe do mesmo jeito, e os dois envios dizem `false`
- O `sftp upload --recursive` falha em um servidor que proíbe `lstat`, porque é essa pergunta que impede a árvore de seguir um link
- Repita a cópia ou confira o tamanho antes de usar esse arquivo, e compare o checksum quando ele substituiu um já existente
- Quando outro programa cria o destino durante o upload, a chamada falha e não grava por cima
- Um download cortado do mesmo jeito deixa o caminho final intacto, e a CLI remove o `<random>.ssh-cli.partial` da pasta do destino
- Mais de um arquivo parcial pode sobrar depois de um SIGKILL, de uma rede morta, de um segundo sinal ou, fora do Linux, do terminal fechado, e qualquer `*.ssh-cli.partial` pode ser apagado quando nenhum download estiver rodando
- Quando o servidor não confirma a remoção de um arquivo temporário de envio, o stderr recebe um erro com o caminho dele
- Dois downloads ao mesmo tempo para o mesmo destino não se misturam, e vale o último a terminar
- Dois envios por `scp` ao mesmo tempo para o mesmo arquivo remoto podem os dois dar certo com o conteúdo misturado, então envie com um nome seu na mesma pasta e depois rode `ssh-cli exec demo "mv -f -- /srv/app.new-1 /srv/app" --json`
- Em um host, menos no `scp` com vários arquivos ou com `--src` e `--dest`, o prazo vencido sai com 74 e `retryable: true`, enquanto SIGHUP sai com 129, SIGINT com 130 e SIGTERM com 143, com envelope de erro só quando um envio pode ter mudado o arquivo no servidor
- O `message` de um envio cortado assim termina com `the file on the server may already have changed`
- Um `sftp rm`, `sftp rmdir`, `sftp mkdir` ou `sftp rename` com a resposta perdida traz `retryable: false`, então confira antes com `sftp stat`, e Ctrl+C depois do envio do pedido sai com 130 sem esse aviso
- Uma recusa do servidor, como permissão negada ou disco cheio lá, sai com 74, `error_code` `remote_refused` e `retryable: false`
- Um servidor sem o programa `scp`, ou cuja resposta não é do protocolo `scp`, como um que só aceita SFTP, sai com 74, o mesmo `remote_refused` e `retryable: false`, então use `sftp` ali
- Um caminho fora de UTF-8 é recusado antes da conexão: como origem ou destino de `scp` e `sftp` sai com 2 e texto puro, e em `--key`, `--agent-socket`, `--tls-client-cert` ou `--tls-client-key` sai com 64
- O `--timeout` vale uma vez para a conexão e de novo para cada arquivo, em um host e em uma frota, e uma árvore com `--recursive` conta como um arquivo
- Uma chamada `sftp` com vários arquivos ganha mais um prazo inteiro para abrir a sessão, enquanto com um arquivo, uma árvore, `sftp ls` ou `sftp stat` a abertura conta no prazo da operação
- O `sftp rm`, o `sftp rmdir`, o `sftp mkdir` e o `sftp rename` podem levar o dobro do prazo depois da conexão, uma vez para abrir a sessão e outra para o pedido
- Um servidor SFTP que para de responder termina em `ssh_timeout`, com exit 74
- O erro de uma cópia cortada pelo prazo não diz quanto chegou, e a repetição começa do zero, então aumente o `--timeout` antes de repetir
- Uma conexão sem resposta do servidor por cerca de 60 segundos é encerrada com qualquer `--timeout`, enquanto um comando que só não imprime nada não é afetado, porque o servidor continua respondendo
- No caso medido, um prazo vencido em um arquivo de 8 GiB, nenhum processo de `scp` ou SFTP sobrou no servidor

```bash
ssh-cli sftp upload demo ./payload.bin /tmp/payload.bin --json
ssh-cli exec demo "sha256sum /tmp/payload.bin" --json --select stdout
sha256sum ./payload.bin
```

- Saída esperada do `sftp upload`, `bytes` é o tamanho do arquivo e `duration_ms` varia

```json
{"ok":true,"event":"sftp-transfer","target_resolved":"demo","target_source":"argv","host_resolved":"demo","host_source":"argv","direction":"upload","vps":"demo","local":"./payload.bin","remote":"/tmp/payload.bin","bytes":8,"duration_ms":2,"skipped":0}
```

- Compare os dois digests, o efeito no destino é o critério de aceite


## Verbosidade
- O nível de log padrão é error, então o stderr de JSON e do `tunnel` fica limpo
- A única exceção é um array puro reduzido: `vps list --json --limit 2` escreve `{"event":"agent-shape","input_count":N,"output_count":N,"dropped":N}` no stderr, porque um array puro não tem onde levar o relatório sem mudar de tipo
- Essa linha nunca aparece numa execução sem redução, e `--quiet` a suprime como qualquer outra linha de stderr
- Verbosidade graduada (G14): `-v` é info, `-vv` é debug e `-vvv` é trace
- Os filtros são sempre restritos à crate (`warn,ssh_cli=…`) e nunca um `debug` global puro (G2)
- Esse escopo evita vazamento de senha pelos logs de `russh::client::encrypted`
- O `RUST_LOG` do ambiente é ignorado e só `-v`, `-vv` e `-vvv` controlam o tracing do produto
- `-q` silencia a saída humana de sucesso
- Diagnostique sem vazar senha com `ssh-cli -vv exec demo "true" --json`


## Idioma

```bash
ssh-cli locale show
ssh-cli locale set pt-BR
ssh-cli locale clear
ssh-cli --lang en vps list
```

- A preferência fica no XDG no arquivo `lang` e não existe `.env` nem armazenamento de idioma por variável de ambiente
- `locale show` informa o idioma resolvido e a camada vencedora
- A camada do sistema usa a primeira preferência que tem tradução, então `fr` seguido de `pt_BR` dá português
- `--lang en` sobrescreve em uma chamada e não persiste nada
- O texto dos erros em JSON fica em inglês de propósito, para o agente receber texto estável
- No modo texto a maioria dos erros e avisos segue o idioma escolhido, inclusive o erro de cada host de uma frota, enquanto o `--help` e os cabeçalhos de um lote ficam em inglês
- O prefixo de um aviso é `warning:` em inglês e `aviso:` em português


## TLS

### SSH sobre TLS, mTLS e ACME

```bash
ssh-cli tls provider
ssh-cli tls paths
ssh-cli tls mtls list
ssh-cli tls mtls import --name edge --cert ./client.pem --key ./client-key.pem
ssh-cli tls mtls show edge
ssh-cli tls mtls remove edge
ssh-cli tls acme account create --contact mailto:ops@example.com
ssh-cli tls acme account show
ssh-cli tls acme issue --domain example.com --print-challenge
ssh-cli tls acme complete --domain example.com
ssh-cli tls acme status --domain example.com
ssh-cli tls acme list
```

- Os comandos ACME informam o domínio com `--domain`, um posicional solto sai com 2
- A stack é só rustls com `aws_lc_rs`, sem caminho OpenSSL ou native-tls
- Identidades mTLS e material ACME ficam no XDG `tls/` com segredos em modo 0600
- `tls mtls import --name` recusa caracteres de controle, formatação e bidi com exit 64 e não cria diretório
- Unicode comum como `serviço-1` continua aceito
- Validação permanente do ACME como `invalidContact` sai com 64, não repita como 74
- Os três comandos ACME que usam a rede param em 120 segundos, ou no `--timeout`, com exit 74 e `error_code` `timeout`, encerram no primeiro sinal e recusam `--timeout 0` com exit 64
- Cada espera pela CA dura no máximo 30 segundos, mesmo com um `--timeout` maior, e então sai com 74 e `retryable` `true`, por isso rode o `tls acme complete` de novo
- Um pedido que a CA recusou sai com 64, e o `message` traz o motivo da CA e o registro DNS TXT que ela esperava
- Saída esperada do `tls mtls import` para o nome `edge`, os caminhos seguem o diretório de configuração

```json
{"ok":true,"event":"tls-mtls-import","cert_path":"CONFIG_DIR/tls/mtls/edge/cert.pem","key_path":"CONFIG_DIR/tls/mtls/edge/key.pem","name":"edge"}
```


## Daemon

### Não existe daemon
- Trate toda invocação como nascer, executar, morrer (one-shot)
- Nunca espere um processo SSH em segundo plano deste projeto
- Limite os túneis com o `--timeout-ms` obrigatório para o processo sempre terminar


## Padrões avançados

### Frota multi-host com concorrência limitada
- Prefira `exec`, `sudo-exec`, `su-exec`, `scp`, `sftp` e `health-check` com `--all` quando o registro tem mais de um host
- Um processo roda sessões concorrentes limitadas por `--max-concurrency N`, automático por CPUs e RAM, limitado a 1..=64
- Existem três seletores e eles são mutuamente exclusivos: `--all`, `--hosts a,b,c` e `--tags t1,t2`
- `--tags` é aceita só por `exec`, `sudo-exec` e `su-exec`, as tags vêm de `vps add --tag`
- `scp`, `sftp` e `health-check` aceitam `--all` e `--hosts`
- O marcador ativo é uma quarta rota, deliberada: `--use-active` em `exec`, `sudo-exec`, `su-exec` e `health-check`
- Interprete o JSON de lote com `health-check-batch`, `exec-batch`, `scp-batch` e `sftp-batch`, o envelope traz `max_concurrency`
- Não crie um processo da interface de linha de comando (CLI) por host quando `--all` está disponível

```bash
ssh-cli --max-concurrency 8 health-check --all --json
ssh-cli exec --tags prod,edge "echo hi" --json
```

- Saída esperada do `health-check --all`, `batch_run_id` e `latency_ms` variam

```json
{"event":"health-check-batch","batch_run_id":"00000000-0000-7000-8000-000000000000","max_concurrency":8,"results":[{"name":"demo","status":"ok","latency_ms":38},{"name":"demo2","status":"ok","latency_ms":41}]}
```

- Saída esperada do `exec --tags`, um envelope `exec-batch` e sem precisar enumerar nomes

```json
{"event":"exec-batch","batch_run_id":"00000000-0000-7000-8000-000000000000","max_concurrency":64,"results":[{"name":"demo2","ok":true,"exit_code":0,"stdout":"hi\n","stderr":"","duration_ms":147}]}
```

- Uma falha parcial sai com 1 e imprime o envelope de erro `partial_failure` no stderr

### Reduza o payload antes de ele ser escrito
- As oito flags de redução valem antes da serialização, então o envelope grande nunca é construído
- Passar o stdout por uma ferramenta JSON externa paga o custo total de tokens primeiro e reduz o payload depois
- O lote do health-check informa `status` (`ok` ou `error`), então filtre por `status` e não por `ok`
- Em um lote, `--truncate-content` marca `agent_shape.content_truncated` e `--count-only` mantém o envelope e troca `results` por `count`

```bash
ssh-cli health-check --all --json --select name,status --filter status!=ok
```

- Saída esperada, `agent_shape` diz quantos registros foram descartados e o exit code é 1 porque um host falhou

```json
{"agent_shape":{"dropped":2,"input_count":3,"output_count":1},"batch_run_id":"00000000-0000-7000-8000-000000000000","event":"health-check-batch","max_concurrency":64,"results":[{"name":"down1","status":"error"}]}
```

- O array puro de `vps list` não tem espaço para `agent_shape`, então o relatório da redução vai para o stderr em uma linha JSON com `"event":"agent-shape"` sempre que algo foi descartado ou truncado, e o `--quiet` a suprime
- `--count-only` em uma lista imprime só a contagem

```bash
ssh-cli vps list --json --count-only
```

```json
{"count":3}
```

### Troque o método de autenticação em uma chamada
- `--key` limpa `password`, `use_agent` e `agent_socket`
- `--password` e `--password-stdin` limpam `key_path`, `key_passphrase`, `use_agent` e `agent_socket`
- `--use-agent` limpa `password`, `key_path` e `key_passphrase`
- `updated` lista o método novo primeiro e depois só os campos limpos que tinham valor
- Uma `--key` diferente descarta a passphrase antiga a menos que a chamada traga uma nova, e o mesmo caminho de chave não muda nada
- `--agent-socket` sozinho implica `--use-agent` e limpa `password`, `key_path` e `key_passphrase`
- Duas flags primárias de autenticação no mesmo `vps edit`, ou `--use-agent` com senha ou chave no `vps add`, saem com 2, `--password` com `--key` no `vps add` sai com 64, e uma passphrase sem chave sai com 64 e deixa o registro intacto

```bash
ssh-cli vps edit web1 --key ~/.ssh/id_ed25519 --json
```

```json
{"ok":true,"event":"vps-edited","host_resolved":"web1","host_source":"argv","name":"web1","target_resolved":"web1","target_source":"argv","updated":["key_path","password"]}
```

### Renomeie sem digitar a credencial de novo
- `ssh-cli vps rename <NAME> <NEW_NAME>` move a chave do registro, o nome guardado e o marcador `active` vizinho quando ele aponta para este host
- `ssh-cli vps edit <NAME> --name <NEW>` chega ao mesmo caminho de código e também emite `vps-renamed`, `vps-edited` só é emitido quando nada é renomeado
- Os segredos guardados continuam legíveis porque o registro os sela sem dados associados, então o nome novo não muda nada neles
- O antigo caminho de exportar, editar e importar não é mais necessário, e ele perdia a autenticação pelo agente
- Um nome inválido, igual ao atual ou já usado sai com 64 (`vps_duplicate` para um nome já usado), uma origem desconhecida sai com 66

```bash
ssh-cli vps rename web1 web-1 --json
```

```json
{"ok":true,"event":"vps-renamed","active_rewritten":false,"host_resolved":"web1","host_source":"argv","name":"web-1","previous_name":"web1","target_resolved":"web1","target_source":"argv","updated":[]}
```

- As nove flags de limpeza são `--clear-tags`, `--clear-sudo-password`, `--clear-su-password`, `--no-tls-sni`, `--no-tls-client-cert`, `--no-tls-client-key`, `--no-tls-ca`, `--no-key` e `--no-agent-socket`

### Campos do host, SSH sobre TLS e as flags que as tabelas só listam
- `vps add` exige `--name`, `--host`, `--user` e um método de login: uma senha, `--key` ou `--use-agent`, e a porta é 22 a menos que `--port` diga outra
- O `--timeout` começa em 60000 ms, o `--max-command-chars` em 1000 e o `--max-output-chars` em 100000, e `0` ou `none` tira qualquer um dos dois limites de caracteres
- `--sudo-password` e `--su-password` guardam as senhas de elevação por host, prefira `--sudo-password-stdin` e `--su-password-stdin` para nada ir ao argv
- `--check` roda um health-check logo depois do add, e uma sonda que falha sai com o código dela, como 74 ou 77, depois de o host já estar registrado
- `--tls` liga o SSH sobre TLS (rustls) no host, e `vps edit --no-tls` desliga de novo e apaga o SNI, os caminhos mTLS e a CA
- `--tls-sni` define o nome do servidor TLS e assume `--host` quando omitida, `vps edit --no-tls-sni` a limpa
- `--tls-client-cert` e `--tls-client-key` apontam para os arquivos PEM do certificado e da chave de cliente mTLS, `vps edit --no-tls-client-cert` e `--no-tls-client-key` os limpam
- `--tls-ca` aponta para um arquivo PEM com a sua própria CA, que toma o lugar das CAs públicas naquele host, e `vps edit --no-tls-ca` volta para as públicas
- A CLI guarda o caminho absoluto e lê o arquivo de novo a cada conexão, então um arquivo ausente sai com 66 e um sem certificado válido sai com 64
- Um certificado de servidor autoassinado que é ele mesmo uma CA (`CA:TRUE`) segue recusado até quando você o passa em `--tls-ca`, então assine o certificado do servidor com a CA
- `--tls-sni`, `--tls-client-cert`, `--tls-client-key` e `--tls-ca` saem com 64 em um host com o TLS desligado, então passe `--tls` junto, e um host guardado assim por uma versão antiga continua conectando sem TLS
- Um host antigo assim aceita as outras edições, mas o `vps import` recusa o export dele com 64 até você rodar `vps edit` com `--tls` ou `--no-tls` e exportar de novo

```bash
ssh-cli vps add --name t1 --host 127.0.0.1 --user u --key KEY_PATH --tls --tls-sni sni.example.com --tls-client-cert ./client.pem --tls-client-key ./client-key.pem --json
ssh-cli vps edit t1 --no-tls --json
```

```json
{"ok":true,"event":"vps-added","name":"t1","secrets_key_auto_created":false}
{"ok":true,"event":"vps-edited","host_resolved":"t1","host_source":"argv","name":"t1","target_resolved":"t1","target_source":"argv","updated":["tls_sni","tls_client_cert","tls_client_key","tls"]}
```

- `vps show --json` não imprime mais `tls` nem `tls_sni`
- `scp` e `sftp` aceitam `--src` (repetível) com `--dest` (um diretório) quando uma transferência tem várias origens
- `secrets init --keyring` guarda a chave primária no keyring do SO em vez de `secrets.key`
- `tls mtls import` exige `--name`, `--cert` (PEM da cadeia de certificados) e `--key` (PEM da chave privada)
- `tls acme account create` exige uma ou mais URLs em `--contact` como `mailto:ops@example.com`, `--staging` escolhe o diretório de staging do Let's Encrypt e `--force` substitui uma conta existente
- `tls acme issue --staging` também usa o diretório de staging, e `--print-challenge` é obrigatória na prática porque sem ela a chamada sai com 64
- O JSON dele traz `next_command`, a chamada `tls acme complete` a rodar, e `dns_name` e `dns_value` vazios querem dizer que não há desafio pendente e só falta esse comando
- O `tls acme complete` pode ser repetido depois de uma queda ou de uma resposta perdida, porque a chave privada é salva antes de o pedido ser enviado
- Um `tls acme account create` cortado no meio pode deixar uma conta órfã na CA, e cada repetição cria outra

### Ensaie com --dry-run
- `--dry-run` é aceita só por `vps remove`, `vps import`, `vps edit`, `vps rename`, `sftp rm`, `sftp rmdir`, `secrets init` e `secrets reencrypt`
- Em qualquer outro lugar ela é rejeitada com exit 64 em vez de aceita e ignorada, então um ensaio nunca é confundido com uma operação que já rodou
- O plano de `vps remove`, `vps edit` e `vps rename` traz `target_resolved`, `target_source` (`argv`), `host_resolved` e `host_source` depois que a busca dá certo
- Um host ausente ainda sai com 66 e não cria diretório nem arquivo de lock
- A prévia de `vps import` lista cada host em `hosts` com `name`, `replaces_existing` e `incomplete`, então leia `replaces_existing` antes do import real
- A prévia de `secrets init --force` informa `hosts_to_reencrypt`, o número de hosts que a troca recifra com a chave nova
- As prévias de `sftp rm` e `sftp rmdir` nunca conectam e nunca conferem se o caminho existe, elas repetem `vps` e `remote`

```bash
ssh-cli vps remove web1 --dry-run --json
```

```json
{"ok":true,"event":"dry-run","config_path":"CONFIG_DIR/config.toml","dry_run":true,"executed":false,"host_resolved":"web1","host_source":"argv","name":"web1","operation":"vps-remove","target_resolved":"web1","target_source":"argv"}
```

- Saída esperada de outras três prévias, `CONFIG_DIR` representa o seu diretório de configuração

```bash
ssh-cli --json --dry-run vps import --file hosts.json
ssh-cli --json --dry-run secrets init --force
ssh-cli --json --dry-run sftp rm demo /tmp/old.log
```

```json
{"ok":true,"event":"dry-run","config_path":"CONFIG_DIR/config.toml","dry_run":true,"executed":false,"hosts":[{"incomplete":false,"name":"demo","replaces_existing":true},{"incomplete":false,"name":"edge","replaces_existing":true}],"imported":2,"operation":"vps-import","source":"CONFIG_DIR/hosts.json"}
{"ok":true,"event":"dry-run","config_path":"CONFIG_DIR/config.toml","dry_run":true,"executed":false,"force":true,"hosts_to_reencrypt":2,"keyring":false,"operation":"secrets-init"}
{"ok":true,"event":"dry-run","dry_run":true,"executed":false,"operation":"sftp-rm","remote":"/tmp/old.log","vps":"demo"}
```

### Troque a chave e mantenha o cadastro seguro
- O `secrets init --force` cria uma chave primária nova e recifra com ela todos os segredos guardados
- A troca mantém a chave nova em `secrets.key.next` até o cadastro ser salvo, então a todo momento existe uma chave que o abre, e nunca apague esse arquivo, porque depois de uma interrupção ele pode ser o único
- `kill -9` durante uma gravação do cadastro pode deixar o `config.toml.tmp` na pasta de configuração, e a próxima gravação o substitui sozinha
- No Linux e no macOS, quando o `config.toml` é um link seu, a gravação vai para o arquivo apontado e mantém o link, e sai com 74 sem mudar nada quando esse arquivo não pode ser gravado ou é de outro usuário
- Essa gravação reescreve o arquivo inteiro, então os comentários dele somem e só o dono consegue lê-lo, como em qualquer cadastro
- Uma gravação pelo link também trava a pasta do arquivo verdadeiro, então um `config.toml.lock` aparece lá também, e chamadas por qualquer uma das pastas esperam uma pela outra
- `kill -9` durante a gravação da chave, de um export, de um arquivo TLS ou de um cadastro salvo por um link pode deixar um arquivo `.tmpXXXXXX` ao lado do arquivo gravado, com acesso só do dono, e nada o apaga, então apague-o à mão quando nenhum `ssh-cli` estiver rodando
- Um arquivo desses pode guardar uma chave, ou os hosts e usuários legíveis com as senhas cifradas, e as senhas ficam em claro quando já estavam assim no cadastro ou em um export JSON com `--include-secrets`
- Depois de uma interrupção o cadastro continua abrindo, mas a troca só termina quando você roda `secrets init --force` de novo
- Com `--secrets-key-file` o arquivo só é lido como a chave antiga e a chave nova vai para o perfil, e a chamada sai com 64 quando outro `.toml` da mesma pasta usa essa chave
- O `secrets init --force` sai com 64 quando o `secrets.key` é um link, ou quando o `config.toml` é um link e a pasta do arquivo verdadeiro tem outro `secrets.key`, então ponha o próprio arquivo da chave no lugar do link dele, ou apague essa outra chave, e só depois faça a troca
- Guardar a primeira senha por um link do `config.toml` também sai com 64 quando a pasta do arquivo verdadeiro tem outro `secrets.key`, porque o cadastro deixaria de abrir por lá
- Um export TOML cifrado com segredos feito antes da troca só abre com a chave antiga, então exporte de novo
- Faça uma cópia nova do `secrets.key` depois de cada troca, porque a antiga não abre o cadastro novo

### Repare um nome de host legado e confira o diretório de configuração
- Um `config.toml` antigo com um nome fora de `[A-Za-z0-9._-]` ainda carrega, lista e resolve
- O `doctor` lista esses nomes, escapados, em `local.invalid_host_names`
- `vps rename '<legacy name>' <new name>` repara um nome porque a origem não é validada
- Um nome com caractere de controle é recusado como alvo por `exec`, `health-check`, `--hosts` e `connect` com exit 64
- O `doctor` também reporta `config_dir_exposed` e `config_dir_permissions` do diretório de configuração
- O `--select` também alcança o objeto do `doctor`, como em `ssh-cli doctor --select local.invalid_host_names`, e os blocos abaixo usam `jaq` só para imprimir o valor puro

```bash
ssh-cli doctor --json | jaq -c '.local.invalid_host_names'
ssh-cli vps rename 'legacy host' legacy-host --json
ssh-cli doctor --json | jaq -c '.local | {invalid_host_names,config_dir_exposed,config_dir_permissions}'
```

```json
["legacy host"]
{"ok":true,"event":"vps-renamed","active_rewritten":false,"host_resolved":"legacy host","host_source":"argv","name":"legacy-host","previous_name":"legacy host","target_resolved":"legacy host","target_source":"argv","updated":[]}
{"invalid_host_names":[],"config_dir_exposed":false,"config_dir_permissions":"0700"}
```

### Automação de agente mais segura
- Passe segredos por flags de stdin (`--password-stdin`, `--sudo-password-stdin`, `--su-password-stdin`, `--key-passphrase-stdin`) em vez do argv
- Anexe comentários de shell com `--description` para um histórico remoto fácil de auditar, que vai em uma linha própria antes do comando, então o número da linha nos erros do shell sobe 1
- O texto do `--description` não é enviado a um servidor OpenSSH do Windows, porque `#` não é comentário no `cmd`
- Desative a elevação em tarefas não confiáveis com `--disable-sudo`, por chamada como flag global, exceto antes de `vps add` ou `vps edit`, onde ela fica gravada no registro
- Persista o bloqueio no registro com `vps edit <NAME> --disable-sudo` e libere-o com `--enable-sudo`
- Troque uma chave de host legítima só após confirmação humana, com `--replace-host-key` (confiança no primeiro uso, TOFU)
- Passe `--no-input` em execuções sem operador para que um stdin ausente falhe rápido
- `--no-input` com uma flag de stdin como `--password-stdin` sai com 64, porque uma proíbe o que a outra lê
- O `stdout` e o `stderr` remotos do `exec` não são escapados, então remova os bytes de controle de terminal antes de mostrá-los a uma pessoa
- Decodifique `stdout_base64` ou `stderr_base64` quando precisar dos bytes exatos, porque UTF-8 inválido vira caractere de substituição nos campos de texto
- Leia o `retryable` de cada host que falhou em uma frota e repita só os hosts em que ele é `true`
- Trate `truncated_stdout` ou `truncated_stderr` `true` como saída que pode estar incompleta: ela passou do limite, ou um timeout, uma sessão que caiu ou um sinal veio antes de a saída terminar de chegar
- Só o `vps add --timeout` abaixo de 1000 ms avisa no stderr, enquanto `vps edit`, `exec` e `health-check` o aceitam em silêncio
- Em uma frota cada resultado de host traz `truncated_stdout` e `truncated_stderr` só quando eles valem `true`
- Uma senha no argv (`--password` e as irmãs) gera um aviso no stderr em todo comando que aceita senha, então não interprete essa linha como envelope de erro
- Passe uma flag `--*-stdin` por chamada e nunca um segredo vazio, porque os dois erros saem com 64
- Para apagar um segredo guardado use `--clear-sudo-password`, `--clear-su-password` ou `--no-key`, que também apaga a passphrase
- Espere que `--password`, `--key` ou `--use-agent` substitua as credenciais salvas do host naquela chamada, sem volta para a senha salva quando o método é recusado
- Uma opção de senha na linha de comando, como `--sudo-password-stdin`, `--su-password-stdin` ou `--password-stdin`, vale para todos os hosts da chamada, até para o que não tem senha guardada
- Em falha de `scp --json` ou `sftp --json`, interprete o envelope de erro JSON no stderr (`exit_code`, `message`)

### Quando um comando é cortado pelo prazo ou por um sinal
- Depois de um sinal, uma chamada a um host só imprime um envelope de erro quando o fim não foi confirmado, enquanto uma frota imprime o lote, com `remote_process_may_be_running: true` só no host cujo fim não foi confirmado
- Um segundo sinal envia KILL e volta na hora em um host e em até cerca de 2 segundos em uma frota, e pode deixar o processo remoto vivo
- Só um servidor OpenSSH em Unix que lista os processos confirma o fim, então um timeout depois que o comando começou em qualquer outro servidor traz sempre `remote_process_may_be_running: true`, a menos que o comando tenha terminado sozinho antes do primeiro sinal
- Confira o servidor antes de repetir um comando cujo erro traz `remote_process_may_be_running: true`
- Leia o stdout também depois de um timeout, porque o `exit_code` `null` identifica a saída parcial do comando interrompido, mesmo com `truncated_stdout` e `truncated_stderr` `false` quando o servidor já tinha avisado o fim da saída
- O texto que chega depois do prazo, enquanto a CLI encerra o comando, é descartado
- Dê ao processo que chama a CLI, por host, `--timeout` × (1 + número de comandos) + 6 segundos, porque a conexão, o comando e cada `--step` têm um prazo inteiro cada
- Um processo que um `exec` comum passou para uma sessão própria, por exemplo com `setsid`, continua vivo de propósito, e o erro então traz `remote_process_may_be_running: true`, a menos que o processo já tivesse perdido o pai, como com `setsid -f`, e aí o aviso pode não vir
- Em `exec host 'sudo x'` com um `sudo` que não pede senha, um `x` que ignora o TERM pode continuar vivo, com o aviso, então use o `sudo-exec` para um comando que precisa ser encerrado
- Espere que um servidor com `ForceCommand` rode o comando forçado de novo quando a CLI lista os processos para encerrar um comando
- Os outros limites estão em [CROSS_PLATFORM.pt-BR.md](CROSS_PLATFORM.pt-BR.md)

### Rode comandos com sudo-exec e su-exec
- O `sudo-exec` usa a senha de sudo guardada no host ou a da chamada, como em `--sudo-password-stdin`, e sem nenhuma das duas só funciona onde o `sudo` não pede senha
- O `su-exec` precisa da senha de su guardada no host ou da senha da chamada, como em `--su-password-stdin`, e sem ela a chamada sai com 64
- Inclua o prefixo `exec </dev/null; ` em uma regra do `sudoers` que lista o texto exato do comando, porque o `sudo-exec` o acrescenta quando envia uma senha, e também a linha do comentário quando você passa `--description`
- Espere que os arquivos de login do root, como o `.bashrc`, possam ler a senha do `su-exec`, porque eles rodam antes de ele esvaziar a entrada do comando
- Com um login csh ou tcsh, o `--description` no `sudo-exec` e no `su-exec` pode falhar, porque esse shell não aceita quebra de linha entre aspas
- O `sudo-exec` e o `su-exec` só enviam a senha depois de uma marca que o servidor imprime antes do `sudo` ou do `su`, então um comando forçado que ignora o comando pedido não a recebe, e a chamada sai com 74, com `remote_refused` quando esse comando acaba ou com `ssh_timeout` quando ele espera a entrada até o prazo
- Um comando forçado que grava a entrada e repassa o comando pedido sem terminal ainda recebe a senha
- Com um comando forçado, a saída 0 do `exec`, ou do `sudo-exec` sem senha, não prova que o comando pedido rodou, porque o código é o do comando forçado
- Um comando forçado que só aceita um texto começado por `sudo` ou `su` recusa o `sudo-exec` e o `su-exec` com senha, porque um `echo` vem antes
- Um comando forçado que roda o comando pedido dentro de um terminal, como fazem o `script` e outros gravadores de sessão, não funciona com o `sudo-exec` e o `su-exec` com senha: a senha não é enviada e a chamada sai com 74, e quando o `sudo` não pede senha o comando já rodou
- Onde o `sudo` não pede senha, apague a guardada com `vps edit <NAME> --clear-sudo-password`, porque o `log_input` no `sudoers` pode gravar a que a CLI enviou
- Quando o `sudo` pede senha e a marca do `sudo-exec` só chega depois do prazo ou de um sinal de parada, a senha não é enviada e o comando não roda, mas o `sudo` conta uma falha de login na conta, mesmo com a senha certa, então aumente o `--timeout` antes de repetir, enquanto o `su-exec` não conta nenhuma
- Uma senha errada no `sudo-exec` pode contar como duas falhas na conta, porque o `sudo` pergunta de novo e encontra o fim da entrada

### Export e import
- Exporte um inventário sem segredos com `ssh-cli --output-format text vps export -o hosts.toml`
- O corpo segue o formato resolvido, então sem `--output-format text` ou com `--json` ele sai em JSON, porque o stdout de um agente nunca é TTY e `--json` sempre vence
- Sem `--include-secrets`, o export limpa todo segredo: `password` é `""` e `key_passphrase`, `sudo_password` e `su_password` são `null`
- O `vps export -o` sai com 64 quando o caminho é um arquivo do próprio perfil, como `config.toml`, `secrets.key` ou `known_hosts`, e um download de `scp` ou `sftp` também
- Essa recusa vale também para um caminho por pasta inexistente seguida de `..`, e para `<perfil>/tls` antes de a pasta existir
- O `vps export -o` grava por cima de qualquer outro arquivo existente, inclusive outro cadastro `.toml` da mesma pasta que não está em uso
- Com `--allow-plaintext-secrets` em um perfil sem chave, um segredo que começa com `sshcli-enc:` sai com 64, porque é assim que o cadastro marca um valor cifrado
- Um falso texto cifrado `sshcli-enc:` vazio nunca é gravado
- `vps list` e `vps show` mascaram segredos não vazios com `FIXED_MASK` (três asteriscos)
- O export JSON de agente é `ssh-cli vps export --json`, que imprime o envelope `vps-export`
- Quando o stdout não é um terminal, `--include-secrets` exige `-o` ou `--output`, ou `--i-understand-secrets-on-stdout`, senão sai com 64, e em um terminal ele imprime os segredos na tela. Um corpo JSON leva as senhas em texto claro, mesmo com `-o x.toml`, e só o TOML de `--output-format text` as mantém cifradas quando o cadastro está cifrado
- Importe com `ssh-cli vps import --file hosts.toml` (TOML com chaves em inglês ou aliases legados em português) ou um envelope JSON `vps-export`
- A chave do usuário é `username` no TOML (legado `usuario`) e `user` no JSON
- `vps import` confere todos os nomes primeiro e lista todos os inválidos de uma vez com exit 64 e nada gravado, também sob `--dry-run`
- O evento de sucesso traz `imported` e `replaced`, os nomes ordenados dos hosts que ele sobrescreveu
- Um import que trocaria um host existente e perderia uma credencial guardada ou as configurações de TLS dele, ou liberaria de novo o sudo onde `disable_sudo` está ligado, sai com 64, mesmo com `--allow-incomplete`
- Um arquivo que traz outro método de login para um host existente é aceito, e ele substitui a senha ou a chave antiga daquele host
- Um `key_path` que não existe nesta máquina faz o import inteiro parar com exit 66, então ponha antes o arquivo da chave no lugar
- Use `--allow-incomplete` para hosts sem segredos ou esqueleto sem autenticação completa
- `vps import --file` com um arquivo que não existe sai com 66 e `file_not_found`, `error_class` permanent e `retryable` false, então confira o caminho em vez de repetir
- `added_at` é opcional no import e assume agora por padrão
- O formato do inventário é o schema v3, gravações novas usam chaves em inglês e as leituras ainda aceitam os aliases legados em português
- Recifre um inventário em texto puro após uma atualização com `ssh-cli secrets reencrypt`
- O export de um host legado cujo nome falha no charset estrito só restaura depois de `vps rename`
- O export cria os diretórios de saída ausentes com modo 0700 e nunca altera um existente
- `vps list` e `vps show` imprimem uma senha vazia como `null` em JSON, um caminho diferente do export
- Com `-o` o stdout é um resumo curto do arquivo gravado, e o corpo fica no arquivo
- As duas chamadas abaixo rodaram em um perfil cujos hosts não guardam nenhum segredo, só o caminho de uma chave ou o agente, porque um export sem `--include-secrets` deixa todo segredo de fora

```bash
ssh-cli vps export -o hosts.json --json
ssh-cli vps import --file hosts.json --json
```

```json
{"ok":true,"event":"vps-export","format":"json","include_secrets":false,"path":"CONFIG_DIR/hosts.json"}
{"ok":true,"event":"vps-import","imported":2,"replaced":["demo","edge"]}
```

- Quando um host dali guarda um segredo, como a senha de sudo, o mesmo import sai com 64 e `error_code` `invalid_argument`, e nada é importado
- O `message` diz o que se perderia: `import would replace host 'demo' and lose what the file does not bring: sudo password, su password; use an export made with --include-secrets, or remove the host first; nothing was imported`
- Para levar os segredos, exporte com `ssh-cli --output-format text vps export --include-secrets -o hosts.toml` e importe esse arquivo, cujos segredos continuam cifrados quando o cadastro está cifrado e só abrem com a mesma chave
- Um export sem segredos de um host que entra com senha também é recusado com exit 64, e o `--allow-incomplete` só o aceita onde esse host ainda não existe, então complete-o depois com `vps edit`


## Modos de túnel

### Um bind, uma sessão SSH, quatro formas
- `tunnel` abre um bind local e uma sessão SSH por invocação (G-PAR-30)
- Vários túneis significam vários one-shots com portas distintas
- Todo modo exige `--timeout-ms`, um túnel sem prazo é um daemon e esta CLI não entrega um
- Leia o campo JSON `mode` para saber a forma: `local`, `reverse`, `socks5` ou `streamlocal`
- O forward local padrão alcança um endereço remoto fixo

```bash
ssh-cli tunnel prod 15432 10.0.0.5 5432 --timeout-ms 60000 --json
```

- Saída esperada de um túnel local de 3 segundos na porta 18080, dois documentos e exit 0

```json
{"ok":true,"event":"tunnel_listening","vps":"demo","local_port":18080,"remote_host":"127.0.0.1","remote_port":22922,"timeout_ms":3000,"bind":"127.0.0.1","mode":"local"}
{"ok":true,"event":"tunnel_closed","vps":"demo","reason":"deadline","bind":"127.0.0.1","local_port":18080,"forwards_served":0,"forwards_failed":0,"capacity_waits":0,"duration_ms":3001,"mode":"local"}
```

- Espere o `tunnel_listening` antes de usar a porta local
- `tunnel_closed` traz `reason`, `forwards_served`, `forwards_failed` e `capacity_waits`, que conta as conexões que esperaram uma vaga livre do `--max-concurrency`
- `forwards_failed` conta as conexões aceitas que nunca chegaram ao destino, então um valor igual ao de `forwards_served` aponta para uma porta fechada ou um endereço errado do outro lado
- `reason` é `deadline` (exit 0), `signal` (exit 129, 130 ou 143), `accept_error` (exit 74) ou `session_closed` (exit 74), então leia-o junto com o exit code
- `session_closed` quer dizer que a conexão morreu com o túnel aberto, `ok` é `false` e o erro é repetível
- Excesso de arquivos abertos não encerra o túnel, que espera e volta a aceitar, e um cliente SOCKS calado é solto no prazo de conexão do host
- Um SIGTERM depois do `tunnel_listening` imprimiu este documento e saiu com 143, e um SIGINT imprimiu o mesmo documento e saiu com 130

```json
{"ok":true,"event":"tunnel_closed","vps":"lab","reason":"signal","bind":"127.0.0.1","local_port":34439,"forwards_served":0,"forwards_failed":0,"capacity_waits":0,"duration_ms":239,"mode":"local"}
```

- Um túnel sem `--timeout-ms` não vira daemon, é um erro de uso que sai com 2
- `--socks5` serve um proxy SOCKS5 local (RFC 1928, sem autenticação mais CONNECT) e escolhe o destino por conexão, então `REMOTE_HOST` e `REMOTE_PORT` são omitidos (G-TUN-R02)
- O proxy recusa BIND e UDP ASSOCIATE e envia nomes de host ao servidor sem resolver, então a resolução de nomes acontece no lado remoto
- Sob `--socks5` os eventos informam `remote_host` `*` e `remote_port` 0, e sob `--remote-socket` informam o caminho do socket em `remote_host` e `remote_port` 0

```bash
ssh-cli tunnel prod 1080 --socks5 --timeout-ms 300000 --json
```

- `--remote-socket` alcança um socket Unix no servidor por `direct-streamlocal@openssh.com`, que é como Docker, PostgreSQL e systemd ficam alcançáveis (G-TUN-R03)
- O caminho do socket precisa ser absoluto ou a chamada sai com 64, e a existência local nunca é consultada
- O cliente não precisa de socket Unix local porque localmente só fala TCP, o servidor é que precisa suportar a extensão
- Um cliente Windows não foi validado

```bash
ssh-cli tunnel prod 2375 --remote-socket /var/run/docker.sock --timeout-ms 60000 --json
```

- `--reverse` deixa o servidor escutar e entregar de volta na sua porta local, para um webhook de retorno, um depurador remoto ou um bastião invertido (G-TUN-R01)
- `REMOTE_PORT` pode ser `0` sob `--reverse`, o servidor aloca a porta e a informa em `local_port`
- Um forward local não aceita `0` porque não haveria nada para conectar

```bash
ssh-cli tunnel prod 8080 0.0.0.0 9000 --reverse --i-accept-network-exposure --timeout-ms 120000 --json
```

### Segurança do bind e encerramento
- O `--bind` local assume `127.0.0.1` e o clap o valida como IP, então um erro de digitação como `127.0.0..1` sai com 2 na análise (G-TUN-R08)
- O bind remoto sob `--reverse` é o posicional `<remote_host>` e de propósito não é analisado como IP, porque a RFC 4254 dá sentido a nomes e à string vazia
- Um erro de digitação ali sai com 64 pelo guarda de exposição e não com 2 pelo clap
- Sob `--reverse` a flag `--bind` é aceita e depois ignorada, a entrega é forçada para o loopback e nada avisa
- Defina o endereço do lado do servidor por `<remote_host>`
- Qualquer bind roteável exige `--i-accept-network-exposure` (G-TUN-R13), sem ela o serviço encaminhado alcançaria toda a rede local em silêncio
- Sob `--reverse` essa flag protege o endereço de bind do servidor, já que essa é a ponta exposta
- Um túnel reverso pedido em loopback (`localhost`, `::1` ou qualquer endereço de 127.0.0.0/8) a dispensa e recusa conexões de fora, mesmo quando `GatewayPorts yes` faz o servidor escutar na rede
- Um timeout antes do bind ainda sai com 74 e um prazo depois do bind sai com 0 (TUN-002)
- `tunnel` aceita as mesmas flags de autenticação do `exec`: `--password-stdin`, `--key`, `--key-passphrase` e `--key-passphrase-stdin` (CLI-005)


## Configuração

### Registro multi-host no XDG
- Resolva o caminho da configuração com `ssh-cli vps path`
- As gravações em `config.toml` são atômicas com modo 0600 (tempfile, fsync e flock)
- Os arquivos vizinhos `active`, `known_hosts`, `lang` e `secrets.key` ficam ao lado da configuração
- `config.toml.lock` é o lock do registro pelo qual o `--lock-wait-ms` espera, e um escritor que perde a corrida sai com 69 e `retryable` true
- Um diretório que a CLI cria nasce 0700, um diretório XDG padrão existente é apertado para 0700 quando não é link simbólico e é seu
- Qualquer outro diretório existente nunca recebe chmod, o `doctor` mostra `config_dir_exposed` e `config_dir_permissions` no lugar
- `--config-dir something.toml` usa o diretório pai para tudo: `secrets.key`, `known_hosts`, `active`, `lang` e os arquivos TLS
- Duas tabelas do config que dão no mesmo nome depois de normalizadas saem com 65 e a mensagem `config has two hosts named ...`, então nenhum host se perde em silêncio
- `known_hosts.lock` e `lang` são criados 0600 sem janela antes do chmod, e `vps export -o new/deep/e.json` cria os níveis ausentes 0700
- O Windows não tem chmod, então o diretório depende da ACL do perfil
- Guarde timeout, `max_command_chars`, `max_output_chars`, segredos de sudo e su por host
- A cifragem em repouso padrão é ChaCha20-Poly1305 e os segredos viram blobs `sshcli-enc:v2:…`, e os blobs legados `v1` ainda são lidos
- O controle da chave primária é só CLI e XDG, resolvido nesta ordem: `--secrets-key-file <PATH>`, o keyring do SO sob `--use-keyring`, o `secrets.key` do XDG e, por fim, a entrada de keyring de um `secrets init --keyring` anterior
- Com `--use-keyring`, um cofre que não responde sai com 69 na gravação e nunca cria `secrets.key`, enquanto uma leitura abre os segredos guardados com o `secrets.key` e sai com 69 quando não consegue
- Quando os segredos guardados estão cifrados e nenhum lugar tem a chave, o exit 65 quer dizer que o cofre respondeu sem ela e o exit 69 quer dizer que o cofre não respondeu, e em nenhum dos casos nasce uma segunda chave
- Em uma máquina sem cofre do SO, o primeiro segredo continua criando a chave em `secrets.key`
- Quando o cofre do sistema trava sem responder, um SIGINT, SIGTERM ou SIGHUP faz a CLI esperar até 4 segundos por ele e sair com o código do sinal, sem envelope JSON, e as senhas guardadas continuam abrindo
- `SSH_CLI_SECRETS_KEY` e `SSH_CLI_SECRETS_KEY_FILE` nunca são usadas como chave, e um comando que carrega a chave primária sai com 64 e `are not supported` enquanto uma delas estiver definida, a menos que `--secrets-key-file` informe a chave
- Isso vale para `doctor`, `secrets status` e `secrets reencrypt`, para `vps add` e `vps edit` quando gravam um segredo, e para `vps list`, `vps show`, `vps export`, `vps edit` e `exec` assim que o registro guarda um segredo
- Comandos que nunca tocam segredos, como `vps path`, `locale show`, `schema`, `commands` e `tls provider`, saem com 0 com a variável definida, e as outras variáveis `SSH_CLI_*` são ignoradas
- A exceção de texto puro só para testes é `--allow-plaintext-secrets`
- `vps doctor --json` reporta caminhos, schema, contagem de hosts, `secrets_at_rest`, `secrets_key_source`, `secrets_key_file` e `secrets_plaintext_opt_out`
- Também reporta `active_vps`, `config_dir_exposed`, `invalid_host_names` e `config_dir_permissions` em `local`
- `config_dir_permissions` é uma string octal de quatro dígitos como `0700` e fica ausente fora do Unix
- `permissions` continua descrevendo só o `config.toml`
- Não existe armazenamento `.env` de execução do produto


## Erros comuns
- Um erro de uso do clap (exit 2) e um `--filter` malformado (exit 64) imprimem texto puro no stderr mesmo com `--json`, só erros de execução trazem o envelope JSON
- Erros de execução imprimem um envelope JSON no stderr e deixam o stdout vazio, exceto pelo resultado de um comando remoto que rodou e por lote, `doctor --probe-ssh` e túnel aberto, que imprimem o próprio documento
- Linhas de log em nível de erro podem sair antes do envelope no stderr, então leia como envelope a última linha que abre como objeto JSON
- O envelope sempre traz `exit_code`, `error_code`, `message`, `error_class` e `retryable`, e pode acrescentar `suggestion`, `remote_exit_code`, `remote_process_may_be_running`, `target_resolved`, `target_source` e `active_fallback`
- Decida uma repetição por `retryable` e nunca por `error_class`, porque um timeout depois que o comando começou é `transient` e não pode ser repetido
- Também nunca decida pelo exit 74, porque disco cheio, permissão negada e recusa do servidor usam o mesmo código e não são repetíveis
- Um `--step` concluído, ou um comando que já tinha terminado sozinho, também deixa `retryable` false, porque repetir faria ele rodar duas vezes
- No modo texto um erro desses em um host vem com o aviso `parte do trabalho pode ter sido feita; confira antes de repetir o comando` no stderr
- Leia `retryable` antes de qualquer repetição, o exemplo abaixo é um erro permanente que o stderr imprimiu em uma linha

```bash
ssh-cli vps rename ghost new --json
```

```json
{"exit_code":66,"error_code":"vps_not_found","message":"vps 'ghost' not found in registry","error_class":"permanent","retryable":false,"suggestion":"the host is not in the registry; if an earlier `vps rename` or `vps remove` may have succeeded, run `vps list` before repeating"}
```

- Leia os exit codes e exemplos copiáveis offline com `ssh-cli --help`, eles ficam sob `Examples:` e `Exit status:` e não custam rede
- O `--help` de cada uma das 48 folhas acrescenta um bloco `Examples:`, e o `-h` continua curto
- Uma falha antes do despacho, como um `--filter` inválido, sai com 64 em prosa sem envelope, e a prosa segue o idioma do sistema, então passe `--lang en` quando um script compara o texto
- Um `--filter` sem operador e um com chave vazia como `=prod` saem com 64, enquanto `name~~prod` e um valor vazio como em `name=` são aceitos

| Sintoma | Exit | Correção |
| --- | --- | --- |
| `exec demo --step "cmd"` sem comando | 64 | Um posicional solto é erro de uso, passe `exec demo "cmd"` ou `exec --use-active "cmd"` |
| `vps edit --key K --password-stdin` | 2 | Escolha uma flag de autenticação, o clap recusa dois métodos primários |
| `vps edit --key K` com arquivo ausente | 66 | O caminho da chave precisa existir, confira com `ls` |
| `vps edit --no-key` em um host só com chave | 64 | Acrescente outro método antes, o host não autenticaria em lugar nenhum |
| `vps edit demo` sem campo | 64 | Passe ao menos um campo, `--name`, `--tag` ou uma flag de limpeza |
| `vps add --name 'bad name'` | 64 | Use letras ASCII, dígitos, ponto, hífen e sublinhado |
| `exec` com um comando maior que o limite do host | 64 | Aumente o limite com `vps edit NAME --max-command-chars N`, o código de erro é `command_too_long` e o limite começa em 1000 |
| `--tls-ca`, `--tls-sni` ou certificado de cliente em um host com o TLS desligado | 64 | Passe `--tls` na mesma chamada |
| `vps import` lista nomes inválidos | 64 | Corrija os nomes no arquivo, nada foi importado |
| `vps rename ghost new` | 66 | A origem não existe, rode `vps list` |
| `tls acme issue example.com` | 2 | Use `--domain example.com` |
| `health-check --all` com um host fora do ar | 1 | Leia `results[].status` e `error`, os outros hosts são sondados do mesmo jeito |
| `tls acme issue --domain example.com` sem `--print-challenge` | 64 | Acrescente `--print-challenge`, o fluxo tem dois passos e nunca espera |
| `tls acme complete --domain example.com` sem pedido pendente | 66 | Rode antes `tls acme issue --domain example.com --print-challenge` |
| `vps import` de um export sem segredos | 64 | Exporte de novo com `--include-secrets`, ou passe `--allow-incomplete` para hosts que ainda não existem e complete-os com `vps edit` |
| `vps import` sobre um host existente | 64 | Ele perderia uma credencial guardada ou as configurações de TLS desse host, então exporte com `--include-secrets` ou remova o host antes, mas um arquivo com outro método de login é aceito e substitui a senha ou a chave antiga |
| `vps import` sobre um host com `disable_sudo` | 64 | O arquivo libera o sudo de novo e nada foi importado, então rode antes `vps edit NAME --enable-sudo` se for isso que você quer |
| Duas flags `--*-stdin`, ou um segredo vazio | 64 | Passe um segredo pelo stdin por chamada e guarde o outro com `vps edit` |
| `sftp upload a/x b/x` para uma pasta só | 64 | Renomeie uma origem ou envie cada uma para a sua pasta |
| `scp download` ou `sftp download` de um arquivo para uma pasta | 64 | Escreva o nome completo do arquivo local, como em `./app.log` |
| `scp upload` de um arquivo de `/proc` | 64 | Use `sftp upload`, o arquivo do servidor ficou como estava |
| Um download ou `vps export -o` por cima de um arquivo do perfil, como o `config.toml` | 64 | Escolha outro caminho local |
| `tls acme issue --staging` com conta de produção | 64 | Rode antes `tls acme account create --staging --force` |
| `tls mtls import` com a chave de outro certificado | 64 | Passe a chave que é par do certificado |
| `--no-input` com `--password-stdin` | 64 | Tire o `--no-input` quando um segredo chega pelo stdin de propósito |
| `tunnel` sem `--timeout-ms` | 2 | Passe `--timeout-ms`, um túnel sem prazo não existe |
| `--max-concurrency 0` ou acima de 64 | 2 | Escolha de 1 a 64 ou omita a flag para o valor automático |
| `--dry-run` em um comando sem prévia | 64 | Tire o `--dry-run`, só existem as oito prévias listadas acima |
| `sudo-exec` em um host com sudo desativado | 77 | Rode `vps edit NAME --enable-sudo` quando o bloqueio é persistente |
| `su-exec` sem senha de su guardada | 64 | Rode `vps edit NAME --su-password-stdin`, o código de erro é `su_password_missing` |
| `--filter nameprod` ou `--filter =prod` | 64 | Escreva `key=value`, `key!=value` ou `key~substring` com chave não vazia, a resposta é prosa e não um envelope |
| `exec --use-active demo "cmd"` com um nome de host | 64 | Passe só o comando, o `--use-active` já nomeia o host |
| `exec --use-active --all "cmd"` | 2 | Escolha uma rota só, o marcador ativo e um seletor se excluem |
| `exec --use-active` sem marcador ativo | 66 | Rode antes `ssh-cli connect NAME`, o código de erro é `no_active_vps` |
| `SSH_CLI_SECRETS_KEY` ou `SSH_CLI_SECRETS_KEY_FILE` definida no ambiente, em um comando que carrega a chave primária sem `--secrets-key-file` | 64 | Remova a variável, a chave vem de `secrets.key`, `--secrets-key-file` ou `--use-keyring` |
| `secrets init` em um perfil que já tem chave | 64 | Fique com a chave, ou passe `--force` para trocá-la |
| `secrets init --force` quando o `secrets.key` é um link | 64 | Ponha o próprio arquivo da chave no lugar do link e faça a troca de novo |
| `config.toml` é um link para um arquivo que você não pode gravar ou que é de outro usuário | 74 | Corrija o dono ou a permissão desse arquivo, nada foi mudado |
| Lock do config preso por outro processo | 69 | Tente de novo, o erro é repetível, ajuste `--lock-wait-ms` |
| Segredos cifrados e nenhuma chave no perfil | 65, ou 69 em máquina sem cofre do SO | Restaure o `secrets.key` ou passe `--secrets-key-file`, uma chave nova não os abre |
| Cofre do SO que não responde, em uma chamada que precisa da chave dele | 69 | Destranque ou inicie o cofre e repita, ou use o `secrets.key` sem `--use-keyring` |
| Certificado do servidor assinado por uma CA particular | 74 | Rode `vps edit NAME --tls-ca PATH` com o certificado da CA que o dono dela lhe deu, `retryable` é false |
| TLS ligado para um servidor que não fala TLS | 74 | Confira o endereço e a porta, e rode `vps edit NAME --no-tls` só quando esse servidor não usa mesmo TLS |
| `ssh_timeout` em um comando `sftp` | 74 | O servidor pode ter parado de responder na abertura da sessão SFTP, então confira-o e aumente o `--timeout` |
| `channel_failed` com vários arquivos SCP ao mesmo tempo | 74 | O servidor limita os canais com `MaxSessions`, então diminua o `--scp-file-concurrency` |
| Conexão recusada ou timeout | 74 | Confira host, porta e rede, repita no máximo duas vezes e só quando `retryable` for true |
| Timeout depois que o comando começou | 74 | Confira antes o efeito dele no servidor, `retryable` é false |
| `remote_refused` | 74 | Confira o caminho remoto, a permissão, o espaço livre e a configuração do servidor, `retryable` é false |
| `remote_refused` no `sudo-exec` ou no `su-exec` com senha | 74 | O servidor não confirmou o início e não recebeu a senha, então procure um `ForceCommand` lá e confira o efeito, porque o comando pode ter rodado |
| `exit_status_missing` | 74 | O comando pode ter rodado, confira o efeito dele no servidor, `retryable` é false |
| Disco cheio ou permissão negada nesta máquina | 74 | Conserte isso antes, `retryable` é false |
| Timeout ou sessão que caiu, com `remote_process_may_be_running` true | 74 | Procure o processo no servidor primeiro, `retryable` é false porque ele ainda pode estar rodando |
| `cancelled` depois de SIGINT, SIGTERM ou terminal fechado | 130, 143 ou 129 | Confira antes o servidor, porque o comando remoto ainda pode estar rodando ou o envio pode ter mudado o arquivo |
| `command_failed` com `remote_exit_code` 127 | 1 | O programa não existe no servidor, e quando é o primeiro comando que dá 127 os `--step` não rodam |
| `sudo-exec` ou `su-exec` em servidor OpenSSH do Windows | 64 | Use `exec` com um login que já tenha os direitos necessários |
| Login pelo agente SSH sem o socket, no Linux ou no macOS | 64 | Rode `vps edit NAME --agent-socket "$SSH_AUTH_SOCK"` |
| Autenticação falhou ou chave de host divergente | 77 | Mude as credenciais, nunca repita às cegas, confirme mudanças de chave com um humano |
| Linha do `known_hosts` sem impressão digital | 77 | Confirme a chave com um humano e conserte a linha com `--replace-host-key`, os outros hosts continuam funcionando |


## Códigos de saída (sysexits)
- Esta tabela bate com a seção `Exit status:` impressa por `ssh-cli --help`, as duas listam os mesmos 15 códigos

| Código | Significado |
| --- | --- |
| 0 | Sucesso |
| 1 | Falha geral de execução, por exemplo um exit remoto diferente de zero (o stdout mantém o objeto do `exec` e o stderr recebe `command_failed` com `remote_exit_code`) ou uma falha parcial multi-host |
| 2 | Erro de uso do clap (flags inválidas), o stderr traz prosa com linhas `error:`, `tip:` e `Usage:` e nenhum envelope JSON |
| 64 (`EX_USAGE`) | Argumento inválido ou uso de domínio, incluindo comando vazio, `--include-secrets` recusado sem `-o` ou ack, `--dry-run` recusado e validação permanente do ACME |
| 65 (`EX_DATAERR`) | Dado TOML ou JSON inválido, incompatibilidade de schema, dois hosts com o mesmo nome normalizado, um segredo guardado que não decifra, ou segredos cifrados sem chave em lugar nenhum |
| 66 (`EX_NOINPUT`) | VPS não encontrado, nenhum VPS ativo ou arquivo ausente, como uma chave, uma origem local de transferência ou um `vps import --file` (`file not found: <path>`), permanente e nunca repetido |
| 69 (`EX_UNAVAILABLE`) | Um serviço desta máquina não responde (cofre do SO ou lock do config), transitório e repetível |
| 70 (`EX_SOFTWARE`) | Falha interna sem entrada corrigível pelo usuário, permanente |
| 73 (`EX_CANTCREAT`) | Nenhuma pasta pessoal foi achada para a configuração, enquanto uma falha ao gravar a configuração sai com 74 |
| 74 (`EX_IOERR`) | Falha de conexão, IO ou timeout, ou recusa do servidor, e só `retryable` diz se vale repetir |
| 77 (`EX_NOPERM`) | Autenticação falhou, política de chave de host, permissão ou sudo desativado |
| 129 | SIGHUP, o terminal fechou, e o `nohup` protege o processo dele |
| 130 | SIGINT |
| 141 | Pipe quebrado no stdout, o leitor fechou o pipe e a saída está incompleta, nunca repita às cegas |
| 143 | SIGTERM |

- Linha de produto: 0.5.7


## Próximos passos
- Copie receitas prontas do [COOKBOOK.pt-BR.md](COOKBOOK.pt-BR.md)
- Siga o contrato de agente em [AGENTS.pt-BR.md](AGENTS.pt-BR.md)
- Veja as notas de plataforma em [CROSS_PLATFORM.pt-BR.md](CROSS_PLATFORM.pt-BR.md)
- Atualize com [MIGRATION.pt-BR.md](MIGRATION.pt-BR.md)


## Integração com agentes de IA
- Carregue o pacote de skill em `skills/ssh-cli-pt/`
- Prefira a saída JSON para interpretação por ferramentas
- Siga o roteamento por exit code antes de repetir, veja [AGENTS.pt-BR.md](AGENTS.pt-BR.md)
- Leia [AGENTS.pt-BR.md](AGENTS.pt-BR.md) e [../INTEGRATIONS.pt-BR.md](../INTEGRATIONS.pt-BR.md)
- Os formatos de evento e payload estão em [docs/schemas/README.md](schemas/README.md)
- O binário embute os mesmos 25 schemas, liste-os com `ssh-cli schema` e imprima um com `ssh-cli schema <NAME>`
- Nunca registre em log a chave primária, senhas de host ou segredos decifrados
