# Integrações


> Conecte 9 agentes de IA e qualquer shell a servidores com 48 comandos one-shot

- Leia este documento em [Inglês (en)](INTEGRATIONS.md)
- Combine este catálogo com [docs/AGENTS.pt-BR.md](docs/AGENTS.pt-BR.md) e [skills/ssh-cli-pt/SKILL.md](skills/ssh-cli-pt/SKILL.md)
- Contrato de integração: a ssh-cli roda como subprocesso, então o contrato inteiro é argv, stdin, stdout, stderr e o exit code
- Todo comando ssh-cli dos exemplos abaixo foi rodado com o build da 0.5.7 no Linux, enquanto a configuração do lado do agente não é testada por este projeto e segue a documentação oficial de cada um
- Versão atual: 0.5.7, com as mudanças mais novas no topo da seção de novas flags


## Aliases de flags
### Aliases camelCase implementados no clap (não invente outros)
- Use `--sudoPassword` como alias de `--sudo-password`
- Use `--suPassword` como alias de `--su-password`
- Use `--maxChars` ou `--max-chars` como aliases legados que mapeiam para `max_command_chars`, e prefira `--max-command-chars`
- Use `--disableSudo` como alias do global `--disable-sudo`, aceito antes do subcomando e depois de todos menos `vps add` e `vps edit`, que ali o recusam com exit 2 e têm o próprio `--disable-sudo`, que persiste o bloqueio no cadastro
- Use `--fields` como alias de `--select`
- Use `--json` como alias de `--output-format json`
- Não há aliases camelCase para `--config-dir`, `--output-format` ou `--no-color`: use exatamente o kebab-case


## Novas flags por versão
### Acompanhe o crescimento da superfície sem ler o código
- `0.5.7` traz duas flags: `--tls-ca <PATH>` no `vps add` e no `vps edit` substitui as CAs públicas daquele host pelas de um arquivo PEM, e `--no-tls-ca` no `vps edit` volta às públicas
- `0.5.7` muda como o `exec` chega ao servidor: o comando vai como foi escrito para o shell de login do usuário remoto, sem o embrulho `sh -c`, e o `--description` vai como um comentário em uma linha própria antes dele
- `0.5.7` timeout, SIGINT e SIGTERM, e no Linux também o SIGHUP, encerram o comando remoto, primeiro com TERM e depois com KILL, e em servidor OpenSSH em Unix alcançam também o `sudo-exec` e o `su-exec`
- `0.5.7` um timeout, uma sessão que caiu ou um sinal mantém a saída já produzida, no stdout antes do erro, com `exit_code` `null`, e com `truncated_stdout` e `truncated_stderr` true a menos que o servidor já tivesse avisado o fim da saída
- `0.5.7` campo opcional novo `remote_process_may_be_running` no envelope de erro e no resultado de um host da frota, presente só quando o fim não foi confirmado, e o envelope então traz `retryable` false
- `0.5.7` um comando que começou e foi cortado pelo prazo, por uma sessão que caiu ou por um sinal sai sempre com `retryable` false, mesmo com o fim confirmado, porque parte do trabalho pode estar feita
- `0.5.7` um processo solto com `setsid -f`, ou um que o servidor esconde da lista, pode continuar vivo sem esse campo
- `0.5.7` o modo texto, sem `--json`, imprime um aviso no stderr quando um erro em um host pode ter deixado parte do trabalho remoto feita
- `0.5.7` campos opcionais novos `stdout_base64` e `stderr_base64` com os bytes exatos, só quando a saída não é UTF-8 válido
- `0.5.7` reconhece um servidor que se identifica como OpenSSH do Windows: `sudo-exec` e `su-exec` saem 64, o `--description` não é enviado e um download ignora o modo recebido
- `0.5.7` o `sudo-exec` e o `su-exec` só enviam a senha depois de uma marca que o servidor imprime antes do `sudo` ou do `su`, então um `ForceCommand` que ignora o comando pedido não a recebe, e a chamada sai 74 com `remote_refused` ou `ssh_timeout`
- Um `ForceCommand` que grava a entrada e repassa o comando sem terminal ainda recebe a senha, e um que só aceita texto começado por `sudo` ou `su`, ou que roda o comando dentro de um terminal, não funciona com senha. Dentro de um terminal a chamada sai 74 mesmo quando o `sudo` não pede senha e o comando já rodou, então confira o efeito antes de repetir
- Sob um `ForceCommand`, o exit 0 do `exec`, ou do `sudo-exec` sem senha, não prova que o seu comando rodou, porque o código é o do comando forçado, então confira a saída ou o efeito
- Uma regra do `sudoers` que lista o texto exato do comando precisa incluir o prefixo `exec </dev/null; `, que o `sudo-exec` acrescenta quando envia uma senha, e a linha de comentário do `--description`
- Uma senha errada no `sudo-exec` pode contar como duas falhas de login, e a certa conta como uma falha quando o prazo ou um sinal chega antes da marca, então aumente o `--timeout` antes de repetir, e veja em [SECURITY.pt-BR.md](SECURITY.pt-BR.md) os casos mais raros
- Com a `0.5.7`, decida uma repetição por `retryable` e nunca pelo exit 74, porque disco cheio, permissão negada e recusa do servidor também saem 74
- Linhas de log no nível de erro podem vir antes do envelope de erro no stderr, então leia como envelope a última linha que é um objeto JSON válido
- Dê ao processo que chama um `exec`, para cada host, `--timeout` × (1 + número de comandos) + 6 segundos, porque a conexão, o comando e cada `--step` têm um prazo inteiro cada
- `0.5.7` valores novos de `error_code`: `remote_refused`, `exit_status_missing`, `cancelled` e `not_attempted`, e cada host que falha em uma frota traz `error_code` e `retryable`
- `0.5.7` um comando remoto encerrado por um sinal traz `exit_code` 128 mais o número do sinal, como 137 para KILL, ou 255 quando o sinal não tem número portável, quando antes parecia um sucesso
- `0.5.7` o `--fail-fast` também interrompe `scp`, `sftp`, `health-check` e `vps doctor --probe-ssh`, e um host que não começou vem com `not_attempted` e `retryable` true
- `0.5.7` o modo texto mostra o erro de cada host de uma frota no idioma escolhido, enquanto o JSON continua em inglês
- `0.5.7` um `rm`, `rmdir`, `mkdir` ou `rename` do `sftp` com a resposta perdida sai com `retryable` false, então confira com `sftp stat` antes de repetir
- `0.5.7` um upload por `scp` que foi cortado, ou um por `sftp` sobre um arquivo existente, avisa no erro que o arquivo no servidor já pode ter mudado, também depois de um sinal
- Dois uploads para o mesmo arquivo remoto ao mesmo tempo podem sair os dois com sucesso e o conteúdo misturado, então envie com um nome próprio e troque com `ssh-cli exec <NAME> "mv -f -- <TMP> <FINAL>" --json`
- `0.5.7` o `scp upload` de um arquivo de `/proc` sai 64 e deixa o arquivo do servidor como estava, e o `scp download` de um chega vazio, porque ele se anuncia com tamanho 0, então use o `sftp`, que leva o conteúdo nos dois sentidos
- Um arquivo de `/sys` falha com exit 74 por `scp` e por `sftp` nos dois sentidos, e o `exec` com `cat` lê um remoto. Os dois envios dizem `retryable` false, enquanto o `sftp download` diz true embora a repetição falhe do mesmo jeito
- `0.5.7` um log que cresce durante a cópia chega com o que existia no começo, com exit 0, e um que está vazio no começo chega vazio
- Um `scp upload` para um FIFO que ninguém lê termina em `ssh_timeout` e pode deixar o `scp` do servidor esperando, o que o erro não diz, então confira no servidor antes de repetir
- `0.5.7` o `--timeout` também limita a abertura da sessão `sftp`, onde antes valia um limite fixo de 10 segundos, e um servidor `sftp` que para de responder termina em `ssh_timeout` com exit 74
- `0.5.7` o `sftp ls` e o download de uma árvore param com exit 64 assim que uma pasta passa de 100000 entradas
- `0.5.7` estas chamadas saem 64: duas origens com o mesmo nome final, um segredo vazio, duas flags `--*-stdin` juntas, e um download ou um export por cima de um arquivo do perfil, como `config.toml` ou `secrets.key`
- `0.5.7` uma chave primária que falta sai 69 quando o keyring do SO não respondeu e 65 quando ele respondeu que não tem a chave, e nunca nasce uma segunda chave. Em máquina sem keyring esse 69 diz `retryable` true e nunca se resolve repetindo, então traga de volta o `secrets.key` ou passe `--secrets-key-file`
- `0.5.7` no Linux e no macOS um `config.toml` que é um link seu continua link: a gravação vai para o arquivo apontado e trava as duas pastas. Ela sai 74 sem mudar nada quando esse arquivo é de outro usuário ou não pode ser gravado
- `0.5.7` o `secrets init --force` sai 64 quando o `secrets.key` é um link, ou quando o `config.toml` é um link e a pasta do arquivo verdadeiro tem outra `secrets.key`
- `0.5.7` nunca apague o `secrets.key.next`: depois de um `secrets init --force` interrompido ele pode ser a única chave que abre o cadastro, então rode `secrets init --force` de novo para terminar a troca
- `0.5.7` o `secrets status` e o `doctor` dizem `plaintext` enquanto houver uma senha guardada em claro, até o `secrets reencrypt` cifrá-la
- `0.5.7` o `vps import` sai 64 e não grava nada quando substituiria um host e perderia uma credencial guardada ou a configuração de TLS dele, ou liberaria o `sudo` de novo num host que o tem desligado. Um arquivo que traz outro método de login é aceito, e ele substitui a senha ou a chave antiga daquele host
- `0.5.7` o `sftp-transfer` traz `skipped`, o número de links, FIFOs e dispositivos que uma árvore deixou de fora
- `0.5.7` o `tunnel_closed` ganha `forwards_failed` e o `reason` `session_closed`, e ele e o `accept_error` saem 74 com `ok: false`
- `0.5.7` um `tunnel --reverse` pedido em loopback recusa um cliente de fora da máquina do servidor, mesmo com `GatewayPorts yes`, então peça um `REMOTE_HOST` roteável com `--i-accept-network-exposure` quando quiser esses clientes
- `0.5.7` os comandos `tls acme` que usam a rede obedecem ao `--timeout`, 120000 ms sem ele, e param no primeiro sinal, e o `tls acme issue` ganha `next_command`, a chamada `tls acme complete` a rodar em seguida
- `0.5.7` chaves RSA funcionam em arquivo de 2048 bits ou mais ou em agente, e chaves PKCS#8 com senha são aceitas
- `0.5.7` um `--password`, `--key` ou `--use-agent` na linha de comando nunca cai para as credenciais salvas
- `0.5.7` Windows e macOS: NÃO VALIDADO, veja [docs/CROSS_PLATFORM.pt-BR.md](docs/CROSS_PLATFORM.pt-BR.md)
- `0.5.6` rename e edição completa (GAP-RENAME-001): `vps rename <NAME> <NEW_NAME>` e `vps edit <NAME> --name <NEW>` trocam o nome do host no registro e mantêm toda credencial. A cifra não usa dado associado, então o valor cifrado não fica preso ao nome do host e a credencial continua legível com o nome novo
- Oito flags de limpeza removem o campo em vez de sobrescrevê-lo, e a `0.5.7` traz a nona, `--no-tls-ca`: `--clear-tags`, `--clear-sudo-password`, `--clear-su-password`, `--no-tls-sni`, `--no-tls-client-cert`, `--no-tls-client-key`, `--no-key` (caminho da chave mais passphrase), `--no-agent-socket`
- Cada uma, menos a `--clear-tags`, conflita com a flag de valor do próprio campo, e limpar o último método de autenticação sai 64
- `0.5.6` troca de autenticação: `vps edit --key`, `--password`, `--password-stdin` e `--use-agent` trocam o método guardado e limpam os campos opostos em uma chamada
- `updated` lista o método novo e só os campos limpos que tinham valor
- Duas flags de autenticação primária no mesmo `vps edit`, ou `--use-agent` com senha ou chave no `vps add`, saem 2, e `--password` com `--key` no `vps add` sai 64. Os comandos que conectam aceitam o par e tentam a chave, depois o agente e por fim a senha, e uma passphrase sem nenhuma chave no `vps edit` sai 64 com o registro intacto
- Um `--key` diferente descarta a passphrase antiga, salvo se vier uma nova, e `--agent-socket` sozinho implica `--use-agent`
- `0.5.6` nomes de host e segurança do terminal: nomes novos são letras ASCII, dígitos, ponto, hífen e sublinhado, de 1 a 255 bytes, começando por letra ou dígito
- `vps import` lista todos os nomes inválidos de uma vez com exit 64 e não grava nada, também sob `--dry-run`
- Nomes guardados antes da 0.5.6 continuam carregando, o `doctor` os lista em `local.invalid_host_names`, e `vps rename` os repara
- O modo texto escreve caracteres de controle e bidi como escapes tipo `\u{1b}`, e `sftp ls` e `sftp stat` também escapam `\n` e `\t` em nomes remotos
- `tls mtls import --name` recusa caracteres de controle, formatação e bidi com exit 64 e não cria diretório
- Duas tabelas `[hosts]` que normalizam para o mesmo nome NFC saem 65 em vez de perder um host em silêncio
- `0.5.6` diretório de configuração: um diretório criado pela interface de linha de comando (CLI) nasce 0700, um diretório existente fora do padrão nunca recebe chmod, e o `doctor` mostra `local.config_dir_permissions` e `local.config_dir_exposed`
- `--config-dir <path>.toml` usa o pai como diretório de todos os arquivos, `vps export -o` cria diretórios que faltam com 0700, e `known_hosts.lock` e `lang` nascem 0600
- `0.5.6` eco do dry-run: os planos de `vps edit`, `vps rename` e `vps remove` trazem `target_resolved`, `target_source`, `host_resolved` e `host_source`
- `vps edit`, `vps rename` e `vps remove` num registro ausente saem 66 e não criam diretório nem lock
- `0.5.6` eventos e prévias: `vps edit <NAME> --name <NEW>` e `vps rename <NAME> <NEW_NAME>` emitem `vps-renamed` com `name`, `previous_name`, `active_rewritten`, `updated`, `target_resolved` e `target_source`
- `vps-edited` é emitido só quando nada foi renomeado e não traz `previous_name`
- `updated` está sempre presente: os campos cujo valor guardado mudou, na ordem de aplicação, cada um no máximo uma vez
- Vazio quando todo valor pedido já coincidia ou quando a invocação só renomeou o host
- Uma edição que não muda nada é no-op idempotente (exit 0, `vps-edited`, `updated: []`, `config.toml` não regravado), e uma invocação sem flag de campo, rename ou limpeza sai 64
- `--dry-run` passa a cobrir oito operações: `vps remove`, `vps import`, `vps edit`, `vps rename`, `sftp rm`, `sftp rmdir`, `secrets init` e `secrets reencrypt`
- O lock do config honra o global `--lock-wait-ms` (padrão 5000, máximo 300000) e sai 69 `unavailable` em vez de bloquear para sempre, e `commands --json` publica os `args` de cada comando com `id`, `long`, `short`, `value_name`, `required`, `repeatable`, `takes_value` e `hidden`
- `0.5.6` semântica do rename e comportamento do lock: `vps rename ghost ghost` sai 66 (a pré-condição de host existente vence)
- Nome idêntico de host existente sai 64 e o erro carrega `target_resolved`
- Um destino que já existe sai 64 com `vps_duplicate`
- O rename grava o marcador `active` primeiro e o `config.toml` depois, restaura o marcador antigo se o save falhar e não renomeia nada se a gravação do marcador falhar
- Um crash entre os dois passos deixa marcador órfão, que é fail-closed (`--use-active` sai 66)
- `vps rename` não é idempotente: repetir depois de sucesso sai 66, e `vps show <NEW>` confirma o resultado
- A espera do lock roda em fatias de 100 ms que checam o sinal, então SIGINT/SIGTERM saem 130/143 em até uma fatia
- `config.toml.lock` nasce com modo 0600
- A gravação do marcador faz fsync do diretório
- A dica do exit 69 agora manda repetir o argv ou subir `--lock-wait-ms`
- `0.5.6` modo texto, import e versão: um erro de escrita no stdout agora aparece em todo verbo no modo texto (pipe quebrado sai 141, disco cheio vira erro de I/O, antes o exit era 0), e no `exec` com stdout fechado o erro de escrita vence a falha do comando remoto
- `vps import` valida Transport Layer Security (TLS) como o `vps edit` (certificado sem chave sai 64), e o evento de sucesso `vps-import` ganha `replaced` (nomes sobrescritos, ordenado, sempre presente, o dry-run mantém `replaces_existing`)
- `--version` lê `.commit_hash` como `<short hash> <version>` e resolve env, depois git, depois o arquivo, depois `unknown`
- Sem env e sem git o arquivo responde, e um hash gravado para outra versão sai com o sufixo `-dirty`
- `0.5.6` BREAKING (biblioteca) e scripts: `SshCliError::Unavailable { service: UnavailableService }` e `SshCliError::unavailable(UnavailableService)` substituem o serviço em string (`UnavailableService` é `#[non_exhaustive]` com `Keyring` e `ConfigLock`)
- O texto que sai no JSON não muda (`service unavailable: config_lock`)
- Os nove scripts de release viraram `scripts/*.py` (Python 3.9+, só stdlib, no Windows `py -3 scripts/<name>.py`) e suas variáveis de ambiente viraram flags
- Ver [docs/MIGRATION.pt-BR.md](docs/MIGRATION.pt-BR.md)
- `0.5.5` BREAKING + segurança: designação explícita de alvo (GAP-SSH-EXEC-ARGC-001, CWE-441): a família exec inferia o host pela contagem de posicionais, então `exec <HOST> --step <CMD>` rodava o nome do host como binário remoto no host que o `connect` marcou por último
- Um posicional solitário agora é erro de uso e `health-check` sem nome sai 64
- Use o marcador com `--use-active`, que sai 66 quando não há marcador
- `0.5.5` origem do alvo (GAP-SSH-EXEC-ENVELOPE-002): `target_resolved` e `target_source` (`argv` | `active_marker`) no resultado de uma transferência, do `exec` e do `health-check` em um host, `active_fallback` no `exec`, e os três no envelope de erro assim que o alvo é resolvido, ausentes em vez de vazios antes disso
- Use esses nomes canônicos em todo programa novo que lê a saída
- `host_resolved` e `host_source` vêm junto como aliases de leitura da 0.5.5
- O `doctor` mostra `local.active_vps`
- `0.5.4` modos de tunnel (G-TUN-R01/R02/R03): `tunnel --reverse` (servidor escuta e entrega de volta, `REMOTE_PORT 0` = servidor aloca), `tunnel --socks5` (proxy SOCKS5 local, RFC 1928 no-auth + CONNECT, destino por conexão, `REMOTE_HOST`/`REMOTE_PORT` omitidos), `tunnel --remote-socket <PATH>` (socket Unix remoto via `direct-streamlocal@openssh.com`, caminho absoluto ou exit 64)
- O `mode` no JSON é `local` | `reverse` | `socks5` | `streamlocal`
- `0.5.4` redução da saída para agentes: globais `--select` (alias `--fields`), `--filter` (`key=value` | `key!=value` | `key~substring`, repetível com AND), `--limit`, `--sort`, `--dedupe-by`, `--count-only` (→ `{"count": N}`), `--truncate-content` (caracteres, nunca bytes), `--max-output-bytes` (descarta registros do fim, nunca corta o texto JSON), todas aplicadas antes da serialização
- Mais as globais `--no-input` e `--dry-run` (honrada pelas oito operações listadas na 0.5.6, e nas demais sai 64)
- `0.5.4` BREAKING + segurança: falha parcial multi-host sai com exit 1 (era 65, G-ERR-R02)
- `tunnel --bind` fora do loopback exige `--i-accept-network-exposure` (G-TUN-R13)
- Novo evento `tunnel_closed` (`reason`, `forwards_served`, `capacity_waits`)
- `schema dry-run` / `schema tunnel-closed` agora saem com exit 0
- A1 aplica o limite de log `AUTH_BANNER_MAX_CHARS` (512), que já existia, em fronteira de caractere e não por índice de byte, o que remove uma queda do programa que o servidor podia provocar, A2 cria chaves Automatic Certificate Management Environment (ACME) e TLS mútuo (mTLS) em `0600` em vez de restringir depois de criar, A3 mascara os modos recebidos com `SFTP_PERM_MASK_UNTRUSTED` (`0o0777`) para que setuid/setgid/sticky não venham junto num download
- `0.5.3` integridade do SSH File Transfer Protocol (SFTP) + segurança para agentes (G1–G19): o upload SFTP não trunca mais o destino para 0 bytes (`FileAttributes::empty`)
- O SETSTAT envia atime e mtime juntos
- O `set_metadata` recusa em caso de erro, em vez de seguir (fail-closed)
- Bits de permissão via `SFTP_PERM_MASK` (`0o7777`)
- O download avisa quando o `set_permissions` local falha
- O download SCP faz `sync_data` antes do rename
- O cancelamento de um lote preenche o resto como cancelado ou `not attempted` (`results.len() == input.len()`)
- O `exec --json` emite um único objeto NDJSON
- Checksums de SFTP na matriz E2E, casos E17/E18
- Prefira 0.5.3+ para qualquer transferência SFTP
- `0.5.3` verbosidade graduada (G2/G14): `-v` info / `-vv` debug / `-vvv` trace via `ArgAction::Count`, sempre restrita ao crate com `warn,ssh_cli=*`, nunca um debug global (sem mostrar senha pelo log do russh)
- O `RUST_LOG` do ambiente continua ignorado
- Nem o `-vvv` liga o log do canal cifrado do russh
- `0.5.2+` subsistema SFTP (G-SFTP): `ssh-cli sftp upload|download|ls|mkdir|rmdir|rm|stat|rename` via `russh-sftp` (SFTP v3), 2.3 até a 0.5.6 e 4.0.0 desde a 0.5.7
- Upload e download aceitam árvores com `--recursive` (sem seguir links), vários hosts com `--all`/`--hosts`, e os eventos JSON `sftp-transfer` / `sftp-list` / `sftp-fs-op` / `sftp-batch`
- Somente I/O em stream (sem pôr o arquivo inteiro na memória)
- O SCP continua só para arquivos regulares
- Use 0.5.3+ para as correções de integridade SFTP acima
- `0.5.2+` execução em vários hosts com concorrência limitada: `exec|sudo-exec|su-exec|scp|sftp|health-check --all` roda sessões SSH concorrentes limitadas pela global `--max-concurrency N` (1..=64, e sem ela o menor valor entre CPUs×4 e metade da RAM livre dividida por 16 MiB)
- Envelopes de lote: `health-check-batch` / `exec-batch` / `scp-batch` / `sftp-batch` (`docs/schemas/*-batch.schema.json`, campo `max_concurrency`)
- Em uma frota, prefira um processo com `--all` a N processos de um host só
- As conexões aceitas pelo tunnel dividem o mesmo limite
- `0.5.2` E2E residual, export e import pensados para agentes e formato v3: `schema`/`doctor` na raiz
- Um único `vps-added` + `secrets_key_auto_created`
- O `RUST_LOG` do ambiente é ignorado
- Erro permanente do ACME sai 64
- `vps add --use-agent`
- O export sem segredos grava `password` como string vazia e os demais segredos como `null`, enquanto `FIXED_MASK` mascara só `vps list` e `vps show`
- O corpo de `vps export` segue o formato de saída resolvido (JSON em qualquer stdout que não é TTY, TOML somente com `--output-format text`)
- `vps import` aceita TOML (chaves EN + aliases PT) ou envelopes JSON `vps-export`
- Grava as chaves em inglês e lê também os aliases em português
- Schema de host v3
- Flags CLI `--allow-plaintext-secrets`, `--secrets-key-file`, `--use-keyring` (nunca variáveis de ambiente)
- `secrets init|reencrypt --json` emite os eventos `secrets-init` / `secrets-reencrypt`
- A primeira gravação de um segredo põe `secrets_key_auto_created` no mesmo documento `vps-added`
- Os sucessos do cadastro saem como eventos JSON por `emit_success`
- `--include-secrets` para um pipe ou outra saída que não é TTY exige `-o`/`--output` ou `--i-understand-secrets-on-stdout`. O corpo JSON, que é o padrão ali, leva as senhas em texto claro, enquanto o TOML de `--output-format text` as mantém cifradas quando o cadastro está cifrado
- Tunnel com `--bind` (padrão `127.0.0.1`)
- Erro `TomlDe` no import → exit 65
- `SshAuthentication` → 77
- Arquivo ausente no SCP mostra `file not found: <path>` (exit 66)
- Aviso no `vps add` quando o timeout é `<1000` ms
- Aviso no stderr quando a senha vem no argv
- No `doctor`, `secrets_plaintext_opt_out` é booleano
- `0.4.2` tunnel com porta efêmera `local_port=0` informa a porta que o SO atribuiu depois do bind (TUN-003)
- Arquivo remoto ausente no SCP → exit 66 (IO-010)
- Envelope `vps export --json` com `event: "vps-export"`
- Casos E2E E15/E16
- Suíte `gaps_v042`
- `0.4.1` paridade de autenticação do SCP, o evento `scp-transfer` e as correções do export e do tunnel, ainda só para arquivos regulares (herda o protocolo da 0.4.0, sem `-r` / sem SFTP)
- Protocolo SCP sólido (evite a 0.3.9 do crates.io, com o SCP quebrado)
- Flags do scp `--timeout`, `--password-stdin`, `--key`, `--key-passphrase` / `--key-passphrase-stdin`, `--json` → `docs/schemas/scp-transfer.schema.json` com `event: "scp-transfer"` obrigatório (IO-009)
- O download grava `<random>.ssh-cli.partial` na pasta do destino e depois renomeia
- Mantém mtime e modo nos dois sentidos, menos o modo de um download de servidor OpenSSH do Windows, que é ignorado
- O upload vai em blocos de 32 KiB
- `tunnel --json` emite `tunnel_listening` depois do bind
- Envelope JSON de erro do scp no stderr com `--json`
- EXP-001 export sem segredos: segredos vazios ficam `""` (nunca `sshcli-enc:` de vazio)
- TUN-002 prazo do tunnel vencido depois do bind sai 0 após `tunnel_listening` (prazo vencido antes do bind continua 74)
- CLI-005 paridade de autenticação do tunnel por stdin e passphrase
- CLI-006 paridade de autenticação do health-check
- `0.4.0` protocolo SCP sólido (corrige o SCP quebrado da 0.3.9 do crates.io)
- Transferências só de arquivo
- `tunnel --json` / `tunnel_listening`
- `0.3.9` filtro de tracing padrão `error` (pensado para agentes)
- Senha vazia sai como JSON `null` em hosts que só têm chave
- `health-check --timeout <ms>`
- Auditoria dos documentos da linha de produto
- `0.3.8` russh 0.62.2
- Stdout do tunnel limpo para agentes
- Sem VPS ativo sai com `66` (`EX_NOINPUT`)
- `cargo deny` com `yanked=deny`
- `0.3.7` `--output-format` nos comandos de cadastro de VPS
- `health-check --json`
- `--quiet`
- Envelope JSON de erro
- O timeout do tunnel cobre a conexão
- `0.3.6` adiciona a cifragem em repouso por padrão, `secrets status|init|reencrypt`, os campos `secrets_key_file` / `secrets_plaintext_opt_out` do doctor, `scripts/e2e_real_ssh.py`
- `0.3.5` adiciona os caminhos de `--key-passphrase-stdin`, JSON automático fora de um TTY, `secrets_at_rest` no doctor, export atômico residual e AEAD (na época opcional)
- `0.3.4` adiciona `--key`, `--key-passphrase`, `--password-stdin`, `--sudo-password-stdin`, `--su-password-stdin`, `--timeout-ms` (tunnel), `--disable-sudo`, `--description`, `--replace-host-key`, `max_command_chars`, `max_output_chars`, `vps doctor`, `vps export`, `vps import`, `su-exec`
- `0.2.0` adiciona `--password`, `--sudo-password`, `--timeout` por chamada e os aliases camelCase
- Prefira 0.5.3+ para integridade SFTP (G1–G19), verbosidade graduada restrita ao crate, ida e volta de export e import, schema v3, SCP funcional + `tunnel --json` / `--bind`, automação SSH completa, segredos cifrados por padrão e cadeia de dependências limpa


## Descoberta para agentes
- `ssh-cli commands`: árvore completa com os 48 comandos finais, e `--json` publica todo argumento com `id`, `long`, `short`, `value_name`, `required`, `repeatable`, `takes_value` e `hidden`
- `ssh-cli --help`: termina com uma seção `Exit status:` que lista os 15 exit codes, e todos os 48 comandos finais trazem uma seção `Examples:` no próprio `--help`
- `ssh-cli schema [NAME]`: catálogo de JSON Schema embutido com 25 schemas, ou o corpo de um schema
- `ssh-cli doctor`: alias raiz de `vps doctor`, com o relatório local e um teste SSH opcional
- `ssh-cli locale show|set|clear`: preferência de locale da UI sob XDG, nunca uma variável de ambiente de produto
- `ssh-cli tls provider|paths|mtls|acme`: material opcional de SSH-over-TLS sob XDG `tls/`


## Tabela resumo

| Agente / Plataforma | Estilo de integração | JSON | Notas | Documentação oficial |
| --- | --- | --- | --- | --- |
| Claude Code | CLI em subprocesso + skill | sim | Prefira o pacote de skill | [docs](https://code.claude.com/docs/en/overview) |
| Cursor | ferramentas de shell e de agente | sim | Use `--json` | [docs](https://cursor.com/docs) |
| Windsurf | ferramenta de shell | sim | One-shot por tarefa | [docs](https://docs.windsurf.com) |
| Codex CLI | ferramenta de shell | sim | Trate os sysexits | [docs](https://github.com/openai/codex) |
| OpenCode | ferramenta de shell | sim | Somente one-shot | [docs](https://opencode.ai/docs) |
| Aider | comandos de shell | sim | Cadastre os hosts uma vez | [docs](https://aider.chat/docs/) |
| Continue | comando personalizado | sim | Vários hosts no XDG | [docs](https://docs.continue.dev) |
| Gemini CLI | ferramenta de shell | sim | Prefira segredos por stdin | [docs](https://github.com/google-gemini/gemini-cli) |
| OpenHands | shell em sandbox | sim | Limite os timeouts de tunnel | [docs](https://docs.openhands.dev/overview/introduction) |
| Generic Shell | instalação direta em bash, zsh, fish, elvish ou PowerShell | sim | Completions disponíveis | [docs](https://www.gnu.org/software/bash/manual/) |


## Claude Code
- Documentação oficial: [Claude Code](https://code.claude.com/docs/en/overview)
- Estilo de integração: a ferramenta Bash roda `ssh-cli` como subprocesso, e o pacote de skill ensina a superfície inteira
- Instale o binário no PATH do host com `cargo install ssh-cli --locked`
- Carregue [skills/ssh-cli-pt/SKILL.md](skills/ssh-cli-pt/SKILL.md) ou o pacote en
- Cadastre hosts uma vez com `vps add --password-stdin` e chame `exec` por tarefa
- Prefira envelopes `--json`, leia o resultado no stdout e o envelope de falha no stderr
- O stderr padrão fica em silêncio no nível de tracing `error`, e `-v`, `-vv` ou `-vvv` aumentam o log só deste crate, enquanto o `RUST_LOG` do ambiente é ignorado
- Rode `ssh-cli secrets status`, `ssh-cli doctor --json` e `ssh-cli commands --json` antes de começar, para conferir a cifragem, os caminhos e os comandos disponíveis

```bash
printf '%s' "$PASS" | ssh-cli vps add --name prod --host h.example --user deploy --password-stdin --json
ssh-cli exec prod 'hostname' --json
ssh-cli doctor --json
```


## Cursor
- Documentação oficial: [Cursor](https://cursor.com/docs)
- Estilo de integração: a ferramenta de terminal do agente roda `ssh-cli`, com `--json` para resultados estruturados
- Adicione uma regra de projeto que prefere `ssh-cli` a processos Node SSH de longa duração
- Mantenha credenciais fora do chat usando hosts salvos e flags de segredo por stdin
- Interprete só o JSON do stdout e leia o exit code primeiro
- O stderr padrão fica em silêncio no nível de tracing `error`, então ignore o tracing, salvo se passar `-v`, `-vv` ou `-vvv`
- Use `--select name,stdout,exit_code` em execuções de frota para manter cada resultado pequeno, e acrescente `ok,error_code,retryable` quando for decidir quais hosts repetir

```bash
ssh-cli exec --hosts web1,web2 'uptime' --json --select name,stdout,exit_code
```


## Windsurf
- Documentação oficial: [Windsurf](https://docs.windsurf.com)
- Estilo de integração: a ferramenta de shell roda um comando `ssh-cli` por tarefa
- Chame comandos one-shot depois do cadastro dos hosts
- Nunca mantenha um tunnel aberto sem `--timeout-ms`, que o `tunnel` exige de qualquer forma
- Espere o evento `tunnel_listening` antes de usar a porta local
- Leia `tunnel_closed` para saber por que o tunnel terminou
- Um prazo vencido depois do bind sai 0, então trate o exit 0 como o fim normal de um tunnel
- `session_closed` quer dizer que a conexão morreu, com exit 74 e `retryable` true, então abra o tunnel de novo

```bash
ssh-cli tunnel prod 8080 127.0.0.1 80 --timeout-ms 60000 --json
```


## Codex CLI
- Documentação oficial: [Codex CLI](https://github.com/openai/codex)
- Estilo de integração: a ferramenta de shell roda `ssh-cli` e o agente lê o exit code
- Trate todo exit diferente de zero como falha tipada usando a tabela `Exit status:` no fim do `ssh-cli --help`
- Confira o exit code antes de qualquer repetição: 77 é autenticação, 64 é uso, 65 é dados e 66 é não encontrado
- Repita só quando `retryable` for true no envelope de falha, nunca só por causa do exit 74 e nunca em erros de autenticação ou de uso
- Em uma frota leia o `retryable` de cada host que falhou e repita só esses hosts
- Confira o servidor antes de repetir quando `remote_process_may_be_running` for true, porque o comando remoto ainda pode estar rodando
- Passe o comando como um único argumento entre aspas, para o shell remoto recebê-lo intacto
- Um comando remoto que falhou sai com 1, e o envelope no stderr traz `remote_exit_code` enquanto o JSON no stdout tem `exit_code`

```bash
ssh-cli exec prod 'systemctl is-active nginx' --json
echo "exit=$?"
```


## OpenCode
- Documentação oficial: [OpenCode](https://opencode.ai/docs)
- Estilo de integração: a ferramenta de shell roda `ssh-cli` com argv explícito
- Use a ferramenta de shell com listas de argv explícitas
- Evite pôr senhas no texto do prompt
- Prefira o registro ou segredos por stdin
- Somente one-shot: não existe sessão para manter entre chamadas
- Rode `ssh-cli commands --json` uma vez para descobrir toda flag de todo comando

```bash
ssh-cli exec prod 'df -h /' --json
```


## Aider
- Documentação oficial: [Aider](https://aider.chat/docs/)
- Estilo de integração: comandos de shell rodados da sessão
- Documente nomes de host no repositório sem segredos
- Chame `ssh-cli exec <name> "..."` para operações remotas durante os loops de edição
- Cadastre o host uma vez com `vps add`, para o repositório nunca carregar credencial
- Reduza `max_output_chars` no host com `vps edit` para limitar a saída remota, e leia `truncated_stdout` para saber do corte
- Use `vps list --select name,host` para mostrar o registro sem nenhum segredo

```bash
ssh-cli vps list --select name,host --json
ssh-cli exec prod 'journalctl -u app -n 20 --no-pager' --json
```


## Continue
- Documentação oficial: [Continue](https://docs.continue.dev)
- Estilo de integração: um comando personalizado chama um subcomando de `ssh-cli`
- Ligue cada comando personalizado a um subcomando de `ssh-cli` com `--json`
- Use `vps doctor --json` como conferência inicial de cada sessão de agente
- Leia `local.config_dir_exposed` nessa conferência e avise quando for true
- Teste o registro inteiro com `health-check --all --json` e liste as falhas com `--filter status!=ok`
- O registro XDG é compartilhado por toda sessão do mesmo usuário

```bash
ssh-cli doctor --json --select local.config_dir_exposed
ssh-cli health-check --all --json
```


## Gemini CLI
- Documentação oficial: [Gemini CLI](https://github.com/google-gemini/gemini-cli)
- Estilo de integração: a ferramenta de shell roda `ssh-cli` e lê o JSON
- Prefira autenticação por chave e o `vps show` mascarado para verificação
- Mantenha a elevação desligada com `vps edit <name> --disable-sudo` salvo se a tarefa exigir root
- Religue a elevação depois com `vps edit <name> --enable-sudo`
- Prefira segredos por stdin, porque senha no argv aparece na lista de processos
- Use `--use-agent` com `--agent-socket <PATH>`, que o Unix exige, para autenticar por um agente SSH sem arquivo de chave

```bash
ssh-cli vps show prod --json
ssh-cli vps edit prod --disable-sudo --json
```


## OpenHands
- Documentação oficial: [OpenHands](https://docs.openhands.dev/overview/introduction)
- Estilo de integração: o shell do sandbox roda `ssh-cli` dentro do container
- Instale o binário na imagem com `cargo install ssh-cli --locked`
- Rode dentro do sandbox com uma política de rede que permita só os hosts alvo
- Use sempre tunnels com prazo e timeouts curtos
- Limite as sessões simultâneas com `--max-concurrency`, de 1 a 64, quando o sandbox for pequeno
- Use `--fail-fast` para parar de admitir hosts depois da primeira falha, e leia `not_attempted` nos hosts que não começaram

```bash
ssh-cli tunnel prod 8080 127.0.0.1 80 --timeout-ms 30000 --json
ssh-cli health-check prod --timeout 5000 --json
```


## Shell genérico
- Documentação oficial: [Shell genérico](https://www.gnu.org/software/bash/manual/)
- Estilo de integração: instalação direta, sem agente no meio
- Instale completions com `ssh-cli completions <SHELL>` para bash, zsh, fish, elvish ou powershell
- Use `--config-dir` só em sandboxes de teste isolados, porque o produto não lê variável de ambiente para isso
- Passe o JSON do stdout para o `jaq` para escolher um campo
- Leia o exit code com `$?` antes de interpretar qualquer saída
- Redirecione o stderr para um arquivo quando quiser guardar o envelope de falha

```bash
ssh-cli completions bash > ssh-cli.bash
ssh-cli commands --json | jaq '.tree.subcommands | length'
```


## Referência de comandos
- Os 48 comandos finais de `ssh-cli commands`, um bullet para cada
- `ssh-cli vps add`: Adiciona um VPS novo ao registro
- `ssh-cli vps list`: Lista todos os hosts VPS (senhas mascaradas)
- `ssh-cli vps remove`: Remove um VPS do registro
- `ssh-cli vps rename`: Renomeia um VPS registrado sem tocar nas credenciais
- `ssh-cli vps edit`: Edita campos de um VPS existente
- `ssh-cli vps show`: Mostra os detalhes de um VPS (senhas mascaradas)
- `ssh-cli vps path`: Mostra o caminho do arquivo de configuração
- `ssh-cli vps doctor`: Diagnóstico das camadas XDG, do caminho e do schema
- `ssh-cli vps export`: Exporta hosts (sem as senhas por padrão)
- `ssh-cli vps import`: Importa hosts de um arquivo TOML ou de um envelope JSON `vps-export` (chaves EN e PT legadas)
- `ssh-cli connect`: Define o VPS ativo (grava o arquivo irmão `active` no diretório de configuração)
- `ssh-cli exec`: Roda um comando no VPS por SSH (stdout e stderr capturados)
- `ssh-cli sudo-exec`: Roda um comando com `sudo` (empacotamento seguro com `sh -c`), recusado com exit 64 em servidor OpenSSH do Windows
- `ssh-cli su-exec`: Roda um comando com elevação `su -` de uso único, recusado com exit 64 em servidor OpenSSH do Windows
- `ssh-cli scp upload`: Envia um arquivo local ao host remoto (somente arquivos regulares)
- `ssh-cli scp download`: Baixa um arquivo remoto para o host local (somente arquivos regulares)
- `ssh-cli sftp upload`: Envia um arquivo ou árvore local ao host remoto por SFTP
- `ssh-cli sftp download`: Baixa um arquivo ou árvore remota ao host local por SFTP
- `ssh-cli sftp ls`: Lista um diretório remoto
- `ssh-cli sftp mkdir`: Cria um diretório remoto
- `ssh-cli sftp rmdir`: Remove um diretório remoto vazio
- `ssh-cli sftp rm`: Remove um arquivo remoto
- `ssh-cli sftp stat`: Mostra os metadados de um caminho remoto
- `ssh-cli sftp rename`: Renomeia um caminho remoto
- `ssh-cli tunnel`: Túnel SSH com prazo obrigatório (one-shot limitado)
- `ssh-cli health-check`: Verifica a conectividade SSH com um VPS (`--all`, `--hosts` ou `--use-active`)
- `ssh-cli secrets status`: Mostra o estado da cifragem (sem material sensível)
- `ssh-cli secrets init`: Gera e guarda a chave primária (`secrets.key` ou keyring) e nunca a imprime
- `ssh-cli secrets reencrypt`: Regrava o `config.toml` recifrando os segredos com a chave atual
- `ssh-cli completions`: Gera scripts de completion para o shell
- `ssh-cli commands`: Emite a árvore completa de comandos em JSON (descoberta por agente, regras `mycli commands`)
- `ssh-cli schema`: Emite o catálogo de JSON Schema embarcado ou o corpo de um schema
- `ssh-cli doctor`: Alias raiz de `vps doctor` (diagnóstico de XDG e schema)
- `ssh-cli locale show`: Mostra o idioma resolvido, a camada vencedora e os idiomas disponíveis (padrão)
- `ssh-cli locale set`: Grava o idioma preferido no diretório de configuração (arquivo `lang`, modo 0600)
- `ssh-cli locale clear`: Remove a preferência de idioma gravada
- `ssh-cli tls provider`: Mostra o estado do CryptoProvider do rustls (`aws_lc_rs`)
- `ssh-cli tls paths`: Imprime os caminhos do layout XDG de TLS
- `ssh-cli tls mtls list`: Lista os nomes das identidades importadas
- `ssh-cli tls mtls import`: Importa certificado e chave PEM como identidade nomeada
- `ssh-cli tls mtls show`: Mostra os caminhos de uma identidade
- `ssh-cli tls mtls remove`: Remove o diretório de uma identidade
- `ssh-cli tls acme account create`: Cria uma conta ACME (credenciais em `tls/acme/account.json` no XDG, modo 0600)
- `ssh-cli tls acme account show`: Mostra se existe conta e o caminho dela
- `ssh-cli tls acme issue`: Inicia o pedido DNS-01 e imprime o desafio TXT (grava a URL do pedido no XDG), e sai 64 sem `--print-challenge`
- `ssh-cli tls acme complete`: Conclui um pedido pendente depois que o TXT de DNS é publicado
- `ssh-cli tls acme status`: Mostra o estado do certificado ou do pedido de um domínio ou de todos
- `ssh-cli tls acme list`: Lista os diretórios de domínios ACME no XDG


## Flags por folha
- As flags que uma integração precisa passar em cada folha, no mesmo conjunto que `ssh-cli commands --json` publica
- Conjunto de autenticação: `--password`, `--password-stdin`, `--key`, `--key-passphrase`, `--key-passphrase-stdin`, `--use-agent`, `--agent-socket`
- `ssh-cli vps add`: `--name`, `--host`, `--port`, `--user`, `--timeout`, `--max-command-chars`, `--max-output-chars`, `--max-chars`, `--sudo-password`, `--sudo-password-stdin`, `--su-password`, `--su-password-stdin`, `--disable-sudo`, `--tag`, `--tls`, `--tls-sni`, `--tls-client-cert`, `--tls-client-key`, `--tls-ca`, `--check`, conjunto de autenticação
- `ssh-cli vps list`: `--tag`
- `ssh-cli vps remove`: `<NAME>`
- `ssh-cli vps rename`: `<NAME> <NEW_NAME>`
- `ssh-cli vps edit`: `<NAME>`, `--name`, `--host`, `--port`, `--user`, `--timeout`, `--max-command-chars`, `--max-output-chars`, `--max-chars`, `--sudo-password`, `--sudo-password-stdin`, `--su-password`, `--su-password-stdin`, `--disable-sudo`, `--enable-sudo`, `--tls`, `--no-tls`, `--tls-sni`, `--tls-client-cert`, `--tls-client-key`, `--tls-ca`, `--tag`, `--clear-tags`, `--no-key`, `--no-agent-socket`, `--clear-sudo-password`, `--clear-su-password`, `--no-tls-sni`, `--no-tls-client-cert`, `--no-tls-client-key`, `--no-tls-ca`, conjunto de autenticação
- `ssh-cli vps show`: `<NAME>`
- `ssh-cli vps doctor`: `--probe-ssh`, `--hosts`
- `ssh-cli vps export`: `--include-secrets`, `--output`, `--i-understand-secrets-on-stdout`
- `ssh-cli vps import`: `--file`, `--allow-incomplete`
- `ssh-cli connect`: `<NAME>`
- `ssh-cli exec`: `<VPS> <COMMAND>`, `--all`, `--hosts`, `--tags`, `--use-active`, `--step`, `--timeout`, `--description`, conjunto de autenticação
- `ssh-cli sudo-exec`: `<VPS> <COMMAND>`, `--all`, `--hosts`, `--tags`, `--use-active`, `--step`, `--sudo-password`, `--sudo-password-stdin`, `--timeout`, `--description`, conjunto de autenticação
- `ssh-cli su-exec`: `<VPS> <COMMAND>`, `--all`, `--hosts`, `--tags`, `--use-active`, `--step`, `--su-password`, `--su-password-stdin`, `--timeout`, `--description`, conjunto de autenticação
- `ssh-cli scp upload`: `[<VPS>] [<LOCAL>] [<REMOTE>]...`, `--all`, `--hosts`, `--src`, `--dest`, `--timeout`, conjunto de autenticação
- `ssh-cli scp download`: `[<VPS>] [<REMOTE>] [<LOCAL>]...`, `--all`, `--hosts`, `--src`, `--dest`, `--timeout`, conjunto de autenticação
- `ssh-cli sftp upload`: `[<VPS>] [<LOCAL>] [<REMOTE>]...`, `--all`, `--hosts`, `--src`, `--dest`, `--recursive`, `--timeout`, conjunto de autenticação
- `ssh-cli sftp download`: `[<VPS>] [<REMOTE>] [<LOCAL>]...`, `--all`, `--hosts`, `--src`, `--dest`, `--recursive`, `--timeout`, conjunto de autenticação
- `ssh-cli sftp ls`: `<VPS_NAME> <REMOTE>`, `--timeout`, conjunto de autenticação
- `ssh-cli sftp mkdir`: `<VPS_NAME> <REMOTE>`, `--timeout`, conjunto de autenticação
- `ssh-cli sftp rmdir`: `<VPS_NAME> <REMOTE>`, `--timeout`, conjunto de autenticação
- `ssh-cli sftp rm`: `<VPS_NAME> <REMOTE>`, `--timeout`, conjunto de autenticação
- `ssh-cli sftp stat`: `<VPS_NAME> <REMOTE>`, `--timeout`, conjunto de autenticação
- `ssh-cli sftp rename`: `<VPS_NAME> <FROM> <TO>`, `--timeout`, conjunto de autenticação
- `ssh-cli tunnel`: `<VPS_NAME> <LOCAL_PORT> [<REMOTE_HOST>] [<REMOTE_PORT>]`, `--socks5`, `--remote-socket`, `--reverse`, `--timeout-ms`, `--bind`, `--i-accept-network-exposure`, conjunto de autenticação
- `ssh-cli health-check`: `[<VPS_NAME>]`, `--all`, `--hosts`, `--use-active`, `--timeout`, conjunto de autenticação
- `ssh-cli secrets init`: `--keyring`, `--force`
- `ssh-cli completions`: `<SHELL>`
- `ssh-cli schema`: `[<NAME>]`
- `ssh-cli doctor`: `--probe-ssh`, `--hosts`
- `ssh-cli locale set`: `<LOCALE>`
- `ssh-cli tls mtls import`: `--name`, `--cert`, `--key`
- `ssh-cli tls mtls show`: `<NAME>`
- `ssh-cli tls mtls remove`: `<NAME>`
- `ssh-cli tls acme account create`: `--staging`, `--contact`, `--force`
- `ssh-cli tls acme issue`: `--domain`, `--staging`, `--print-challenge`
- `ssh-cli tls acme complete`: `--domain`
- `ssh-cli tls acme status`: `--domain`
- Sem argumento e sem flag local: `ssh-cli vps path`, `ssh-cli secrets status`, `ssh-cli secrets reencrypt`, `ssh-cli commands`, `ssh-cli locale show`, `ssh-cli locale clear`, `ssh-cli tls provider`, `ssh-cli tls paths`, `ssh-cli tls mtls list`, `ssh-cli tls acme account show`, `ssh-cli tls acme list`


## Flags globais
- As 27 flags globais, válidas antes ou depois do subcomando
- `--lang <LOCALE>`: Força o idioma da CLI (`en` ou `pt-BR`, e tags BCP47 negociam para eles)
- `-v, --verbose`: Aumenta a verbosidade dos logs no stderr (`-v` info, `-vv` debug, `-vvv` trace), sempre restrita a este crate
- `-q, --quiet`: Suprime a saída que não é JSON
- `--config-dir <DIR>`: Substitui o diretório de configuração, e um caminho terminado em `.toml` faz do pai dele o diretório
- `--no-color`: Desliga a saída colorida
- `--output-format <text|json>`: Escolhe `text` ou `json`, e o padrão é JSON quando o stdout não é um TTY
- `--json`: Força a saída JSON, alias de `--output-format json`
- `--select <PATHS>`: Mantém só estes caminhos com pontos em cada registro (CSV, alias `--fields`)
- `--filter <EXPR>`: Mantém registros que casam com `key=value`, `key!=value` ou `key~substring`, repetível com AND
- `--limit <N>`: Emite no máximo N registros
- `--sort <PATH>`: Ordena os registros de forma crescente pelo caminho com pontos, comparando números como números
- `--dedupe-by <PATH>`: Descarta os registros seguintes que repetem o valor deste caminho com pontos
- `--count-only`: Troca a coleção de registros por `{"count": N}`, contado depois do filtro
- `--truncate-content <CHARS>`: Encurta strings maiores que N caracteres, nunca em bytes
- `--max-output-bytes <BYTES>`: Limita o tamanho do envelope descartando registros do fim, nunca cortando o texto JSON
- `--no-input`: Recusa ler o stdin e falha na hora em vez de bloquear
- `--dry-run`: Imprime o plano e sai sem executar, aceita só por oito operações e rejeitada com exit 64 nas demais
- `--lock-wait-ms <MS>`: Limita a espera pelo lock do config (padrão 5000, máximo 300000) antes do exit 69
- `--disable-sudo`: Desliga `sudo-exec` e `su-exec` nesta invocação (alias `--disableSudo`), e antes de `vps add` ou `vps edit` também grava `disable_sudo` no host
- `--replace-host-key`: Substitui uma chave de host divergente no `known_hosts` TOFU
- `--allow-plaintext-secrets`: Permite segredos em texto puro em repouso, só para testes
- `--secrets-key-file <PATH>`: Lê a chave primária de 64 hex deste arquivo em uma invocação
- `--use-keyring`: Prefere o keyring do SO para a chave primária
- `--timeout <MS>`: Define o timeout global de SSH e ACME em milissegundos, e um `--timeout` local vence, enquanto o `tunnel` ainda exige `--timeout-ms`
- `--max-concurrency <N>`: Limita as sessões multi-host e os forwards de tunnel concorrentes, de 1 a 64
- `--fail-fast`: Para de admitir unidades multi-host novas depois da primeira falha
- `--scp-file-concurrency <N>`: Define as transferências SCP concorrentes em uma sessão SSH (padrão 1), no máximo o `MaxSessions` do servidor, porque um canal recusado é tentado por cerca de 1,5 segundo e então falha
