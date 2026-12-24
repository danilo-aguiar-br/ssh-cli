# Multiplataforma


> Troque os remendos de SSH de cada sistema por um único binário Rust portátil.

- Leia este documento em [Inglês (en)](CROSS_PLATFORM.md)
- Linha de produto: 0.5.7


## A dor que você já conhece
- Invólucros de daemon em Node mudam conforme o gerenciador de pacotes e a versão do ambiente de execução do host
- Scripts SSH feitos só em shell vazam segredos no histórico e na lista de processos
- As convenções de caminho divergem entre as pastas de configuração do Linux, do macOS e do Windows
- Agentes precisam de uma superfície de comando que termina depois de cada execução, em qualquer sistema


## Matriz de suporte
### Alvos
- Seis dos oito alvos abaixo são nomeados por `Cross.toml`, `scripts/dist_multiarch.py` ou `scripts/check_cross_targets.py`, `x86_64-unknown-linux-gnu` é a compilação do host e `aarch64-apple-darwin` está listado só para dizer que nada o cobre
- Cada linha afirma só o que um script deste repositório cobre
- Reconfira as linhas de checagem de tipos com `python3 scripts/check_cross_targets.py`

| Alvo | Plataforma | Situação | Coberto por | Tamanho do binário de release |
| --- | --- | --- | --- | --- |
| `x86_64-unknown-linux-gnu` | Linux x86_64 gnu | Suportado, alvo principal | Compilação do host, suíte completa de testes e `scripts/check_all_gates.py` | 9048976 bytes |
| `x86_64-unknown-linux-musl` | Linux x86_64 musl | Suportado (compilação cruzada) | Imagem do `Cross.toml` e `scripts/dist_multiarch.py`, mais `--features musl-allocator` quando necessário | Não medido |
| `aarch64-unknown-linux-musl` | Linux arm64 musl | Suportado (compilação cruzada) | Imagem do `Cross.toml` e `scripts/dist_multiarch.py` | Não medido |
| `aarch64-unknown-linux-gnu` | Linux arm64 gnu | Suportado (compilação cruzada) | Imagem do `Cross.toml` e `scripts/dist_multiarch.py` | Não medido |
| `x86_64-pc-windows-msvc` | Windows x86_64 | Suportado (checagem de tipos) | Gate `cross-targets` com `--no-default-features` | Não medido |
| `aarch64-pc-windows-msvc` | Windows arm64 | Suportado (checagem de tipos) | Gate `cross-targets` com `--no-default-features` | Não medido |
| `x86_64-apple-darwin` | macOS Intel | Suportado (checagem de tipos) | Gate `cross-targets` com `--no-default-features` | Não medido |
| `aarch64-apple-darwin` | macOS Apple Silicon | Não coberto por nenhum gate | Nada neste repositório compila nem checa este alvo | Não medido |

- Tamanho do binário: os 9048976 bytes foram medidos com `stat` no binário instalado de uma compilação intermediária da 0.5.6 do alvo principal, feita com o perfil `release` de tamanho mínimo, com sha256 `a4c2079731cbbd8dc4a0d212baa87e904d5d507ff458f6726de96599cd728536`
- A medição vale só para este host e esta compilação
- Nada nesta árvore compila os outros sete alvos, então o tamanho deles não foi medido e nenhum é afirmado
- Checagem de tipos significa que `cargo check` passa, e os binários de Windows e macOS nunca foram executados por esses gates
- A compilação com `--no-default-features` deixa de fora as features `ssh-real` e `tls`, então checa os tipos sem `russh`, `rustls` e `aws-lc-sys`, a crate que compila C e exigiria um compilador C cruzado
- Nenhuma execução nativa em Windows ou macOS é registrada por esses gates

### Ambientes

| Ambiente | Situação | Notas |
| --- | --- | --- |
| WSL1 / WSL2 | Suportado | Detectado por `WSL_DISTRO_NAME`, `WSL_INTEROP` ou `/proc/version`, então trate como Linux |
| Contêineres | Suportado | Monte a pasta de configuração ou passe `--config-dir`, e o `doctor` informa `local.runtime.is_container` |
| Termux (Android) | Melhor esforço | Detectado por `TERMUX_VERSION` ou `TERMUX_APK_RELEASE` como `local.runtime.is_termux`, e nenhum gate compila um alvo Android |
| WASM / WASI | Não distribuído | O `russh` precisa de sockets reais, então não é alvo do produto |
| Automação de navegador | Não se aplica | Sem descoberta de Chrome ou chromedriver, porque o produto é só SSH |


## Dois sistemas em toda chamada
### Máquina onde a CLI roda
- A matriz de suporte acima fala só desta máquina, nunca do servidor acessado
- A checagem para outros sistemas usa `--no-default-features`, então não cobre o cliente SSH real, que fica atrás da feature `ssh-real`
- Windows e macOS: NÃO VALIDADO, porque a CLI nunca rodou em nenhum dos dois

### Comportamento conforme o sistema dessa máquina
- Só a coluna do Linux é de um sistema onde a CLI rodou, e as outras duas foram lidas no código: NÃO VALIDADO

| Comportamento | Linux | macOS | Windows |
| --- | --- | --- | --- |
| `config.toml` que é um link seu | A gravação vai para o arquivo apontado, mantém o link e trava as duas pastas | Mesmo código do Linux | Nenhum link é seguido, e a gravação põe um arquivo comum no lugar dele |
| `secrets.key` que é um link | O `secrets init --force` sai 64 | Mesmo código do Linux | Mesmo código do Linux |
| Modo do que a CLI grava no perfil | `0600` para arquivo e `0700` para pasta | Mesmo código do Linux | Não existe modo, então quem decide é a ACL do perfil |
| Arquivo do `--key` que o grupo ou outros podem acessar | Exit 64 | Mesmo código do Linux | Não é conferido |
| Modo de um arquivo transferido | Enviado no upload e aplicado no download | Mesmo código do Linux | O `scp upload` anuncia `0644`, o `sftp upload` não envia nenhum e o download ignora o recebido |
| Download ou export por cima de um link físico para um arquivo do perfil | Exit 64 | Mesmo código do Linux | Não é percebido |
| Ctrl+C | Exit 130 | Mesmo código do Linux | Mesmo código do Linux |
| SIGTERM | Exit 143 | Mesmo código do Linux | O sinal não existe |
| Terminal fechado (SIGHUP) | Exit 129 depois de encerrar o comando remoto, e o `nohup` protege a chamada | Não é tratado: a CLI termina na hora e o comando remoto continua rodando | O sinal não existe, e o código não faz nada quando o console fecha |
| Agente SSH | Socket Unix passado em `--agent-socket` ou guardado no host | Mesmo código do Linux | Named pipe, `\\.\pipe\openssh-ssh-agent` quando nenhum é passado |
| Cofre do sistema | Secret Service | Keychain | Credential Manager |
| FIFO local como destino de um download | Exit 64 | Mesmo código do Linux | Uma pasta de lá não guarda FIFO |
| Envio de um arquivo local de `/proc` ou `/sys` | O `scp upload` sai com 64 para `/proc`, o `sftp upload` o envia, e os dois saem com 74 para `/sys` | Essas pastas não existem | Essas pastas não existem |
| `durable` de um `scp download` | `true` quando a pasta foi gravada em disco | Mesmo código do Linux | Sempre `false` |

- Os BSD seguem a coluna do macOS, com o Secret Service como cofre
- O SIGHUP só é tratado onde o `/proc/self/status` informa que a chamada não começou com esse sinal ignorado, então um Linux sem `/proc` segue a coluna do macOS nessa linha
- A lista de processos feita com o `ps`, o socket Unix do `--remote-socket`, e um FIFO ou um arquivo de `/proc` do outro lado dependem do servidor e não desta máquina

### Servidor acessado
- A CLI lê a identificação que o servidor envia quando a sessão SSH abre, e separa o OpenSSH do Windows, qualquer outro OpenSSH e qualquer outro servidor
- Só o prefixo `SSH-2.0-OpenSSH_for_Windows` marca um servidor Windows, então outro servidor SSH no Windows recebe as regras de Unix
- O `exec` envia o texto do comando como foi escrito em todo servidor, e o shell do servidor o interpreta
- `sudo-exec` e `su-exec` são recusados em servidor Windows com exit 64, antes de a senha de elevação ser enviada, e em uma frota só aquele host falha
- O `--description` não é enviado a um servidor Windows, porque `#` não é comentário no `cmd`
- Em qualquer outro servidor esse comentário vai em uma linha própria antes do comando, então o número da linha nos erros do shell sobe 1
- O `scp` põe o caminho em servidor Windows entre aspas duplas, e recusa um caminho com aspas duplas retas ou curvas, `%`, `$`, crase, `*`, `?`, `[` ou caracteres de controle, então use `sftp` para ele
- O nome local de um arquivo baixado de um servidor Windows vem do texto depois da última `/` ou `\`
- Um download de um servidor Windows ignora o modo recebido, por `scp` e por `sftp`, e mantém o modo do arquivo local existente ou o padrão do sistema
- Um envio para um servidor Windows continua mandando o modo, e o servidor só liga ou desliga o atributo somente leitura, então um arquivo local somente leitura deve ficar somente leitura lá
- A trava do exit 127 no `--step` não protege em servidor Windows, onde um comando que não existe devolve 1
- O `scp` só reconhece um arquivo remoto ausente por uma mensagem em inglês, em qualquer servidor
- Nenhuma regra de Windows acima rodou em servidor Windows real, no máximo contra um servidor simulado que envia a identificação do Windows, e nenhum servidor macOS foi acessado

### Fim do comando remoto
- Em timeout, SIGHUP, SIGINT ou SIGTERM a CLI encerra o comando remoto com TERM e depois KILL, com até 2 segundos para cada um, e um processo conhecido que continua vivo recebe um último KILL com mais 2 segundos
- Depois de um timeout a resposta pode então chegar até 6 segundos além do prazo daquele comando
- Um comando que obedece ao TERM em um servidor com carga normal responde em décimos de segundo depois do prazo
- Quando só resta um processo solto com `setsid`, o aviso sai na hora e o resto desse tempo não é gasto
- O texto que chega depois do prazo, enquanto a CLI encerra o comando, é descartado
- O texto que o comando já tinha produzido não se perde: ele vai ao stdout como um resultado normal, com `exit_code` `null`, e o erro vem depois
- Nesse resultado `truncated_stdout` e `truncated_stderr` valem `true` a menos que o servidor já tivesse avisado o fim da saída, como em um comando que fecha a própria saída e continua rodando
- Em uma frota o host interrompido traz essa saída parcial no próprio resultado
- A conexão com autenticação tem prazo próprio igual ao `--timeout`, e o comando e cada `--step` ganham outro inteiro
- Uma conexão sem resposta do servidor por cerca de 60 segundos é encerrada com qualquer `--timeout`, enquanto um comando que só não imprime nada não é afetado, porque o servidor continua respondendo
- Então o pior caso do processo de fora, por host, é `--timeout` × (1 + número de comandos) + 6 segundos
- SIGHUP, SIGINT e SIGTERM começam isso na hora, sem esperar o prazo, e saem com 129, 130 e 143, e uma chamada iniciada com `nohup` ignora o SIGHUP
- Para o SIGHUP isso vale só no Linux: no macOS e nos BSD o terminal fechado encerra a CLI na hora, sem encerrar o comando remoto, e um arquivo temporário pode sobrar
- Esses sinais também valem na hora durante a conexão e a autenticação, quando ainda não há comando remoto para encerrar
- Uma sessão que cai antes de o código de saída chegar é exit 74 com `error_code` `channel_failed`, `retryable: false` e `remote_process_may_be_running: true`
- Em servidor Unix que se identifica como OpenSSH a CLI abre outros canais da mesma conexão, lista os processos do comando remoto com `ps`, e envia TERM e KILL a eles pelo número
- Em `sudo-exec` e `su-exec` ela envia esses sinais com a mesma elevação, com a senha no stdin do canal, então o encerramento alcança os processos elevados
- Quando essa elevação falha a CLI não tenta a senha de novo, e o erro traz `remote_process_may_be_running: true`
- Uma senha recusada é tentada uma vez só por comando, mesmo quando o prazo vence durante a recusa, porque o encerramento só a envia de novo depois que o servidor a aceitou
- Ela ainda pode contar como duas falhas no `sudo-exec`, porque o `sudo` pergunta de novo e encontra o fim da entrada, e como mais quando um programa auxiliar do login vira root sem sessão própria ou o `ps` do servidor não mostra o usuário real
- Quando o `sudo` pede senha e a marca do `sudo-exec` só chega depois do prazo ou de um sinal de parada, a senha não é enviada e o comando não roda, mas o `sudo` conta uma falha de login na conta, mesmo com a senha certa, então aumente o `--timeout` antes de repetir, enquanto o `su-exec` não conta nenhuma
- Com `--step` cada passo envia a senha de novo, então uma senha errada conta uma vez por passo
- Nesse servidor o fim só é confirmado quando o canal fechou e mais uma listagem do servidor inteiro não mostra processo do comando, então um processo criado durante o encerramento também é encerrado
- Um comando que termina sozinho antes do primeiro sinal conta como encerrado, o que ele deixou em segundo plano não é conferido, e o erro tem `retryable: false`, porque repetir faria ele rodar duas vezes
- Quando o servidor não lista os processos a tempo, lista só uma parte deles ou não mostra nenhum do comando, o erro traz `remote_process_may_be_running: true` mesmo que o comando já tenha terminado, porque não há prova, e em um servidor muito carregado ou com rede lenta os 6 segundos do encerramento podem acabar antes do último KILL e deixar vivo um comando elevado, então confira no servidor antes de repetir
- Um servidor que mostra parte dos processos do comando e esconde os outros ainda pode fazer a CLI informar um fim que não aconteceu
- Em qualquer outro servidor a CLI envia só os sinais SSH, e um canal que fecha depois deles nunca confirma o fim, então um timeout traz sempre `remote_process_may_be_running: true`, a menos que o comando tenha terminado sozinho antes do primeiro sinal
- Sem essa confirmação o erro traz `remote_process_may_be_running: true` e `retryable: false`, e o modo texto imprime um aviso
- Um comando que começou e foi cortado pelo prazo ou por um sinal sai sempre com `retryable: false`, mesmo com o fim confirmado, porque parte do trabalho pode estar feita
- Depois de um sinal em um host o envelope tem `error_code` `cancelled`, e um fim confirmado não imprime erro, só a saída parcial se houver
- Uma frota parada por sinal imprime o lote em vez disso, com o aviso em cada host cujo fim não foi confirmado
- Um segundo sinal, SIGINT ou SIGTERM, envia KILL e volta na hora em um host e em até cerca de 2 segundos na frota: o texto já recebido é mantido, o erro traz `remote_process_may_be_running: true` e o processo remoto pode continuar vivo
- O encerramento não alcança um comando forçado que ignora o comando pedido, por exemplo com `ForceCommand`, e a consulta de processos executa esse comando forçado de novo
- O `sudo-exec` e o `su-exec` só enviam a senha depois de uma marca que o servidor imprime antes do `sudo` ou do `su`, então um comando forçado que ignora o comando pedido não a recebe, e a chamada sai 74, com `remote_refused` quando esse comando acaba ou com `ssh_timeout` quando ele espera a entrada até o prazo
- Um comando forçado que grava a entrada e repassa o comando pedido sem terminal ainda recebe a senha
- Com um comando forçado, a saída 0 do `exec`, ou do `sudo-exec` sem senha, não prova que o comando pedido rodou, porque o código é o do comando forçado
- Um comando forçado que só aceita um texto começado por `sudo` ou `su` recusa o `sudo-exec` e o `su-exec` com senha, porque um `echo` vem antes
- Um comando forçado que roda o pedido dentro de um terminal, como o `script` e outros gravadores de sessão, não funciona com o `sudo-exec` e o `su-exec` com senha: a marca volta com outro fim de linha, então a senha não é enviada, de propósito, porque o terminal a repetiria na saída
- Essa chamada sai 74, com `ssh_timeout` no prazo quando o `sudo` ou o `su` pede a senha, ou com `remote_refused` na hora quando o `sudo` não pede, e aí o comando já rodou, então apague a senha guardada com `vps edit <NAME> --clear-sudo-password`
- Sem um `ps` que aceite `-A` e `-o` no servidor só os sinais SSH são enviados, então o erro traz sempre o aviso, a menos que o comando tenha terminado sozinho antes do primeiro sinal
- Um servidor que não é OpenSSH dá a mesma resposta, e um servidor Dropbear encerra um único processo, então filhos de um comando composto podem sobrar
- Em um `exec` comum com um `sudo` sem senha dentro, como em `exec host 'sudo x'`, o TERM chega ao `x` pelo próprio `sudo`, mas se o `x` ignorar o TERM ele pode sobrar, com o aviso, então prefira `sudo-exec`
- O encerramento alcança também um processo com grupo de processos próprio na mesma sessão, como em `exec host 'cd /x && timeout 100 y'`
- Em um `exec` comum um processo que você pôs em outra sessão, com `setsid` por exemplo, continua vivo de propósito, e o erro traz o aviso, a menos que ele já tivesse perdido o pai, como com `setsid -f`
- Em `sudo-exec` e `su-exec` o encerramento alcança também um processo assim enquanto ele ainda descende do comando
- Um processo da mesma sessão que perdeu o pai e tem um grupo próprio também continua vivo, e o erro traz o aviso
- Um processo que passou para uma sessão própria e perdeu o pai antes de uma listagem o ver também pode escapar, sem o aviso, e também o que perdeu o pai e tem um grupo próprio onde o `ps` do servidor não mostra a sessão, como no macOS

### Elevação e transferências no servidor
- O `sudo-exec` põe `exec </dev/null; ` antes do comando quando envia uma senha, então o comando nunca a lê, e uma regra do `sudoers` com o texto exato do comando precisa incluir esse prefixo, e também a linha do comentário quando você passa `--description`
- Quando o `sudo` não pede senha, o `log_input` no `sudoers` pode gravar no log do servidor a que a CLI enviou, então apague a guardada com `vps edit <NAME> --clear-sudo-password`
- O `su-exec` põe `cat >/dev/null; ` antes do comando para esvaziar a entrada, então o comando não lê a senha, mas os arquivos de login do root, como o `.bashrc`, rodam antes disso e ainda podem lê-la
- `sudo-rs`, BusyBox, o `su` do shadow, csh e fish no servidor: NÃO VALIDADO, porque nenhum comando desta versão rodou neles
- Um equipamento que nunca envia código de saída dá `exit_status_missing`, com exit 74 e `retryable: false`
- O `sftp upload` de um arquivo novo precisa de um servidor que aceite rename, e uma pasta que o recusa recebe a gravação direta, que pode deixar metade do arquivo depois de uma interrupção
- O `scp` sempre grava direto no nome final, e um envio para um FIFO lá fica preso até o prazo
- Depois desse prazo o `scp` do servidor ainda pode estar esperando no FIFO, e o erro não avisa, então confira no servidor antes de repetir
- O `sftp` recusa com exit 64 um FIFO ou um dispositivo no servidor, e um servidor `sftp` que para de responder termina em `ssh_timeout`, porque o `--timeout` também limita a abertura da sessão
- Dois envios por `scp` ao mesmo tempo para o mesmo arquivo podem os dois dar certo com o conteúdo misturado, então envie com outro nome e depois rode `exec` com `mv -f`
- Cada transferência ou comando usa um canal, então o `--scp-file-concurrency` não pode passar do `MaxSessions` do servidor


## Criptografia e transporte (G-TLS)
- A mesma pilha criptográfica em todo sistema suportado: SSH-2 pelo `russh` 0.67 sobre TCP simples com o backend `aws-lc-rs`
- Chaves RSA funcionam em arquivo e em agente, com 2048 bits ou mais e assinatura SHA-512 ou SHA-256, e o SHA-1 é recusado
- O caminho opcional SSH-over-TLS, em que TLS é Transport Layer Security, cobre o TLS mútuo (mTLS) e o Automatic Certificate Management Environment (ACME), e usa `rustls` só com o provider `aws_lc_rs`
- O SSH-over-TLS confia nas CAs públicas embutidas no binário e não no cofre de certificados do sistema, em todo sistema, e o `--tls-ca <PATH>` as troca pela sua própria CA naquele host
- O `Cargo.toml` pede `rustls` 0.23.25, e `ssh-cli tls provider` imprime o piso de segurança como `min_rustls` 0.23.18
- Compilar a partir do código-fonte exige um compilador C em todo sistema, porque o `aws-lc-sys` 0.47 compila os fontes C e assembly do AWS-LC
- No Windows x86 e x86_64 essa compilação também exige o NASM, a menos que `AWS_LC_SYS_PREBUILT_NASM=1` escolha os objetos pré-compilados que vêm dentro do `aws-lc-sys`
- A troca por um backend criptográfico em Rust puro foi tentada na 0.5.6 e revertida, porque o crates.io não tinha backend em Rust puro para o `russh` 0.65 daquele release nem para o `instant-acme` 0.8
- Pilhas proibidas: OpenSSL, `native-tls`, `libssh2-sys` e `ring`
- Chaves de host: arquivo de confiança no primeiro uso (TOFU) na pasta de configuração da plataforma (`directories`, e XDG Base Directory ou XDG no Linux)
- A compressão do canal SSH é só `none` (sem zlib) em todas as plataformas
- Os gates de release desta política são scripts locais: `cargo deny` e `scripts/check_advisory_hits.py`


## Linux
- Prefira `cargo install ssh-cli --locked` em `~/.cargo/bin`
- Espere a configuração XDG em `~/.config/ssh-cli/` por padrão
- A interface de linha de comando (CLI) cria uma pasta de configuração nova com modo `0700` e grava `config.toml` e `secrets.key` com modo `0600`
- A cifragem em repouso padrão guarda os blocos cifrados no `config.toml`
- Mantenha uma cópia offline de `secrets.key`, e faça uma cópia nova depois de cada `secrets init --force`
- Com `--use-keyring` ou `secrets init --keyring` a chave primária vai para o Secret Service pelo zbus, que precisa de um barramento de sessão, e um cofre que não responde sai 69 em uma gravação, e em uma leitura que o `secrets.key` não consegue atender
- Em uma máquina sem barramento de sessão e sem essas flags, a chave é criada no `secrets.key` como antes
- Informe o socket do agente SSH com `--agent-socket <PATH>`, na chamada ou no registro do host, porque a CLI não lê o `SSH_AUTH_SOCK`
- Quando o cofre do sistema trava sem responder, um SIGINT, SIGTERM ou SIGHUP faz a CLI esperar até 4 segundos por ele e sair com o código do sinal, sem envelope JSON, e as senhas guardadas continuam abrindo


## macOS
- O mesmo caminho de instalação pelo cargo do Linux
- Limpe a quarentena com `xattr -d com.apple.quarantine` quando o Gatekeeper bloquear o binário
- Espere a configuração nas pastas de suporte a aplicativos do macOS resolvidas pelo `directories` 6
- O cofre do sistema para a chave primária é o Keychain, escolhido por `--use-keyring` ou por `secrets init --keyring`, e os dois gravam na mesma entrada, que é só daquele perfil
- O agente SSH precisa do `--agent-socket <PATH>`, como no Linux
- Só o `x86_64-apple-darwin` passa pela checagem de tipos de um gate, e o `aarch64-apple-darwin` não é coberto (veja a tabela de alvos)


## Windows
- Instale pelo Rustup e pelo cargo numa toolchain suportada (versão mínima suportada do Rust, ou MSRV, 1.89, que o `russh` 0.67 exige)
- O cofre do sistema para a chave primária é o Credential Manager, alcançado pelos mesmos `--use-keyring` e `secrets init --keyring`
- O agente SSH é alcançado por um named pipe, `\\.\pipe\openssh-ssh-agent` quando o `--agent-socket` não informa outro
- Ao iniciar, o binário define a code page 65001 (UTF-8) e habilita `ENABLE_VIRTUAL_TERMINAL_PROCESSING` para as cores ANSI no conhost e no PowerShell 5.1
- Use o autocompletar do PowerShell gerado por `ssh-cli completions powershell`
- Um `~/` no início do caminho da chave vira a pasta de `HOME` ou, se ela não existir, a de `USERPROFILE`, mas caminhos explícitos são mais seguros
- As pastas de configuração e de projeto vêm do `directories`
- Use `ssh-cli vps doctor --json` para ver qual pasta de configuração venceu (`local.config_path` e `local.layer`)
- A CLI não recusa um caminho local longo: só o `ssh-cli doctor` confere o caminho do `config.toml`, e grava um aviso de log, visível com `-v`, quando um componente passa de 255 bytes
- No Windows o mesmo aviso vem quando esse caminho inteiro chega perto do legado `MAX_PATH` (260) sem o prefixo estendido `\\?\`, e nenhum comando é recusado por isso
- Nomes novos no registro de VPS são ASCII estrito: letras, dígitos, ponto, hífen e sublinhado, começando por alfanumérico, com no máximo 255 bytes
- Os dispositivos reservados do Windows (`CON`, `NUL`, `COM1`, …) também são recusados, enquanto a leitura de um `config.toml` antigo continua tolerante
- O Windows não tem chmod, então o modo `0700` não existe ali e a pasta de configuração depende da lista de controle de acesso (ACL) do perfil
- O `doctor` omite `local.config_dir_permissions` no Windows e informa `local.config_dir_exposed` como `false`
- Lá a CLI não confere quem pode ler o arquivo de chave privada do `--key`
- O modo `0700` e a checagem de `getuid` só passaram pela checagem de tipos para Windows e macOS e nunca foram executados lá
- Rode os scripts como `py -3 scripts/<name>.py`, porque os scripts `.sh` não existem mais


## Modos da pasta de configuração
- No Unix uma única função cria a pasta de configuração, e cada nível novo nasce com modo `0700`
- Uma pasta XDG padrão existente é apertada para `0700` só quando não é link simbólico e pertence ao usuário atual
- Qualquer outra pasta existente, como um `--config-dir` que você criou, nunca recebe chmod
- Essa pasta grava um aviso de log (visível com `-v`) e aparece como `local.config_dir_exposed` em `ssh-cli doctor --json`
- Leia com `ssh-cli doctor --json --select local.config_dir_exposed`, porque o `--select` também reduz o objeto único do `doctor`
- `local.config_dir_permissions` guarda o modo octal de quatro dígitos, como `0700`, e fica ausente fora do Unix
- `--config-dir something.toml` faz da pasta pai a pasta de configuração de todos os arquivos: `secrets.key`, `known_hosts`, `active`, `lang` e os arquivos TLS ficam ao lado do `config.toml`
- Quando essa pasta pai não existe, a CLI cria a pasta pai e nunca uma pasta chamada `something.toml`
- `vps export -o new/deep/e.json` cria as pastas que faltam com modo `0700` e nunca altera uma pasta existente
- `known_hosts.lock`, `config.toml.lock` e `lang` nascem com modo `0600`, sem janela antes de um chmod
- Chaves privadas ACME e mTLS são criadas com modo `0600`


## Texto, nomes e UTF-8
- O modo texto escapa caracteres de controle e bidirecionais como texto no estilo `\u{1b}` em todo sistema: mensagens, erros, `list`, `show`, `health-check`, `doctor` e saídas em lote
- `sftp ls` e `sftp stat` também escapam `\n` e `\t` em nomes remotos
- O JSON mantém os caracteres originais porque é para máquina, e a saída remota do `exec` não é escapada
- Bytes remotos que não são UTF-8 válido viram caractere de substituição em `stdout` e `stderr`, e os bytes exatos vêm em `stdout_base64` e `stderr_base64`
- O modo texto não tem campo para esses bytes, então imprime um aviso de que eles foram substituídos
- Nomes novos de host aceitam só letras ASCII, dígitos, ponto, hífen e sublinhado em todo sistema
- Um nome antigo com espaço, acento ou caractere de controle ainda carrega, e `vps rename '<old name>' <new name>` o repara
- O `doctor` lista em `local.invalid_host_names` os nomes antigos que falham no conjunto estrito de caracteres
- `tls mtls import --name` recusa caracteres de controle, de formatação e bidirecionais com exit 64, enquanto `serviço-1` continua aceito
- Arquivos e configuração usam UTF-8, e o console do Windows muda para a code page 65001 quando a CLI inicia
- Desligue as cores com `--no-color` em todo sistema, porque ele vence qualquer detecção de terminal


## Contêineres
- Copie o binário para imagens distroless ou de distribuição sem Node
- Persista a pasta de configuração (ou passe `--config-dir`) para guardar os hosts entre execuções (`config.toml`, `known_hosts`, `secrets.key`, `active`)
- Mantenha uma execução por chamada
- Não use a CLI como processo auxiliar de longa duração sem um timeout no tunnel
- Nunca embuta segredos reais ou `secrets.key` nas camadas da imagem
- Os marcadores de ambiente (`/.dockerenv`, `/run/.containerenv`, `KUBERNETES_SERVICE_HOST`, `container=`) aparecem como `local.runtime.is_container` em `vps doctor --json`


## Diagnóstico do ambiente
- `ssh-cli vps doctor --json` embute `local.runtime`: `os`, `arch`, `is_wsl`, `is_container`, `is_ci`, `is_termux`, `sandbox` (`flatpak` | `snap` | null)
- Uma execução sob Flatpak ou Snap grava um aviso de log, visível com `-v`, porque ali o sistema de arquivos e o cofre podem ser outros, e o `local.runtime.sandbox` diz o mesmo em JSON
- A detecção nunca chama o shell (`uname` e `systemd-detect-virt` não são usados)


## Processos externos (G-PROC)
- O código do produto nunca cria processos filhos locais: SSH, Secure Copy Protocol (SCP) e tunnels rodam dentro do processo pelo `russh`, então o host do agente não precisa de `ssh`, `scp` nem `ssh-keygen` do OpenSSH
- A elevação remota empacota `sudo`/`su` + `sh -c` no host alvo só pelo canal SSH, com aspas e com as senhas no stdin do canal
- Essa elevação é recusada quando o servidor se identifica como OpenSSH do Windows, porque esse empacotamento exige um servidor Unix
- Isso não é `Command` local
- Opcional na compilação: `git` em `build.rs` para o HEAD curto
- O hash resolve na ordem env, git, `.commit_hash`, `unknown`
- O arquivo guarda `<short hash> <version>`, e quando essa versão não é a do pacote o hash sai como `<short hash>-dirty`
- `unknown` só aparece quando não há env, nem git, nem arquivo válido
- `Stdio` explícito null ou piped
- Sem shell
- Opcional nos testes: fixtures `ssh-keygen` para chaves OpenSSH reais
- Pule quando ausente
- Toolchain MSRV 1.89 ≥ 1.77.2 (CVE-2024-24576 BatBadBut)
- O produto não invoca `.bat` nem `.cmd`
- Job Objects e grupos de processos para árvores locais: não se aplica
- Comandos remotos recusam bytes NUL antes do empacotamento
- CR e LF em várias linhas são aceitos


## Suporte a shell
- Autocompletar pelo `clap_complete`: Bash, Zsh, Fish, PowerShell, Elvish (`ssh-cli completions <shell>`)
- O Nushell não está no enum padrão `clap_complete::Shell`
- Gere por ferramenta externa se precisar
- Prefira listas argv explícitas nos ambientes de agente a avaliar texto de shell
- Prefira as flags de segredo por stdin a embutir senhas no histórico do shell


## Caminhos de arquivo e XDG
- Descubra o vencedor com `ssh-cli vps doctor --json` (inclui os campos `secrets_*`)
- Sobrescreva com `--config-dir` (o produto não lê `SSH_CLI_HOME`)
- Mantenha `known_hosts`, `active` e `secrets.key` na mesma pasta do `config.toml`
- Fora do Windows um `config.toml` que é um link seu continua link: a gravação vai para o arquivo apontado, deixa um `config.toml.lock` naquela pasta também, e sai 74 sem mudar nada quando esse arquivo é de outro usuário ou não pode ser gravado
- O `secrets init --force` sai 64 quando o `secrets.key` é um link, ou quando o `config.toml` é um link e a pasta do arquivo verdadeiro tem outra `secrets.key`
- O `secrets.key.next` é a chave nova de uma troca interrompida e pode ser a única que abre o cadastro, então nunca o apague, e rode `secrets init --force` de novo para terminar a troca
- Escritas atômicas e flock protegem chamadas ao mesmo tempo sobre a mesma configuração
- Outro processo segurando `config.toml.lock` faz a CLI esperar `--lock-wait-ms` (padrão 5000) e depois sair 69
- Sem `.env` do produto para segredos, idioma ou pasta de configuração
- `locale show|set|clear` funciona em todas as plataformas (XDG e ProjectDirs pelo `directories`)
- O material de `tls mtls/*` e `tls acme/*` fica na pasta `tls/` da configuração da plataforma (XDG no Linux)


## Superfície completa da CLI (igual em todo sistema)
- O inventário de comandos é idêntico em todo sistema suportado
- Descubra em tempo de execução com `ssh-cli commands` e `ssh-cli schema`

| Superfície | Comandos |
| --- | --- |
| Registro de VPS | `ssh-cli vps add` `ssh-cli vps list` `ssh-cli vps remove` `ssh-cli vps rename` `ssh-cli vps edit` `ssh-cli vps show` `ssh-cli vps path` `ssh-cli vps doctor` `ssh-cli vps export` `ssh-cli vps import` |
| Sessão | `ssh-cli connect` |
| Exec remoto | `ssh-cli exec` `ssh-cli sudo-exec` `ssh-cli su-exec` |
| SCP | `ssh-cli scp upload` `ssh-cli scp download` (somente arquivos regulares) |
| SFTP | `ssh-cli sftp upload` `ssh-cli sftp download` `ssh-cli sftp ls` `ssh-cli sftp mkdir` `ssh-cli sftp rmdir` `ssh-cli sftp rm` `ssh-cli sftp stat` `ssh-cli sftp rename` |
| Rede | `ssh-cli tunnel` (local, `--reverse`, `--socks5`, `--remote-socket`) `ssh-cli health-check` |
| Segredos | `ssh-cli secrets status` `ssh-cli secrets init` `ssh-cli secrets reencrypt` |
| Descoberta | `ssh-cli completions` `ssh-cli commands` `ssh-cli schema` `ssh-cli doctor` (alias root de `ssh-cli vps doctor`) |
| Locale | `ssh-cli locale show` `ssh-cli locale set` `ssh-cli locale clear` |
| TLS | `ssh-cli tls provider` `ssh-cli tls paths` |
| TLS mTLS | `ssh-cli tls mtls list` `ssh-cli tls mtls import` `ssh-cli tls mtls show` `ssh-cli tls mtls remove` |
| TLS ACME | `ssh-cli tls acme account create` `ssh-cli tls acme account show` `ssh-cli tls acme issue` `ssh-cli tls acme complete` `ssh-cli tls acme status` `ssh-cli tls acme list` |

### Flags globais (todas as plataformas)
- Saída e logs: `--lang`, `-v`/`-vv`/`-vvv` (escopo na crate G2/G14, `RUST_LOG` do ambiente ignorado), `-q`, `--no-color`, `--output-format`, `--json`
- Redução do payload: `--select` (alias `--fields`), `--filter`, `--limit`, `--sort`, `--dedupe-by`, `--count-only`, `--truncate-content`, `--max-output-bytes`
- Controle de execução: `--no-input`, `--dry-run`, `--lock-wait-ms`, `--timeout`, `--max-concurrency` (distribuição pela frota 1..=64), `--fail-fast`, `--scp-file-concurrency`
- Config e segredos: `--config-dir`, `--disable-sudo`, `--replace-host-key`, `--allow-plaintext-secrets`, `--secrets-key-file`, `--use-keyring`
- O `--disable-sudo` desativa `sudo-exec` e `su-exec` só naquela invocação, e o alias `--disableSudo` é aceito antes do subcomando e depois de todo subcomando exceto `vps add` e `vps edit`
- Em `vps add` e `vps edit` a mesma flag grava a escolha no registro do host, venha ela antes ou depois do subcomando, e `vps edit --enable-sudo` a desfaz
- `vps add` e `vps edit` têm o seu próprio `--disable-sudo`, então o clap recusa o alias `--disableSudo` depois deles com exit 2
- Use a linha de produto 0.5.3 como piso para o SSH File Transfer Protocol (SFTP) em toda plataforma (integridade de upload G1)
- Verifique o destino com checksum
- Sem `.env` do produto: só XDG, ProjectDirs, `--config-dir` e flags da CLI

### Flags por comando (iguais em toda plataforma)
- Esta tabela é a mesma lista que o `ssh-cli commands --json` publica, então uma flag que existe aqui existe em todo sistema
- O conjunto de autenticação é `--password`, `--password-stdin`, `--key`, `--key-passphrase`, `--key-passphrase-stdin`, `--use-agent` e `--agent-socket`
- As flags globais acima valem para todo comando, então a tabela não as repete

| Comando | Argumentos | Conjunto de autenticação | Flags próprias |
| --- | --- | --- | --- |
| `ssh-cli vps add` | nenhum | sim | `--name`, `--host`, `--port`, `--user`, `--timeout`, `--max-command-chars`, `--max-output-chars`, `--max-chars`, `--sudo-password`, `--sudo-password-stdin`, `--su-password`, `--su-password-stdin`, `--disable-sudo`, `--tag`, `--tls`, `--tls-sni`, `--tls-client-cert`, `--tls-client-key`, `--tls-ca`, `--check` |
| `ssh-cli vps list` | nenhum | não | `--tag` |
| `ssh-cli vps remove` | `<NAME>` | não | nenhuma |
| `ssh-cli vps rename` | `<NAME> <NEW_NAME>` | não | nenhuma |
| `ssh-cli vps edit` | `<NAME>` | sim | `--name`, `--host`, `--port`, `--user`, `--timeout`, `--max-command-chars`, `--max-output-chars`, `--max-chars`, `--sudo-password`, `--sudo-password-stdin`, `--su-password`, `--su-password-stdin`, `--disable-sudo`, `--enable-sudo`, `--tls`, `--no-tls`, `--tls-sni`, `--tls-client-cert`, `--tls-client-key`, `--tls-ca`, `--tag`, `--clear-tags`, `--no-key`, `--no-agent-socket`, `--clear-sudo-password`, `--clear-su-password`, `--no-tls-sni`, `--no-tls-client-cert`, `--no-tls-client-key`, `--no-tls-ca` |
| `ssh-cli vps show` | `<NAME>` | não | nenhuma |
| `ssh-cli vps path` | nenhum | não | nenhuma |
| `ssh-cli vps doctor` | nenhum | não | `--probe-ssh`, `--hosts` |
| `ssh-cli vps export` | nenhum | não | `--include-secrets`, `--output`, `--i-understand-secrets-on-stdout` |
| `ssh-cli vps import` | nenhum | não | `--file`, `--allow-incomplete` |
| `ssh-cli connect` | `<NAME>` | não | nenhuma |
| `ssh-cli exec` | `<VPS> <COMMAND>` | sim | `--all`, `--hosts`, `--tags`, `--use-active`, `--step`, `--timeout`, `--description` |
| `ssh-cli sudo-exec` | `<VPS> <COMMAND>` | sim | `--all`, `--hosts`, `--tags`, `--use-active`, `--step`, `--sudo-password`, `--sudo-password-stdin`, `--timeout`, `--description` |
| `ssh-cli su-exec` | `<VPS> <COMMAND>` | sim | `--all`, `--hosts`, `--tags`, `--use-active`, `--step`, `--su-password`, `--su-password-stdin`, `--timeout`, `--description` |
| `ssh-cli scp upload` | `[VPS] [LOCAL] [REMOTE]...` | sim | `--all`, `--hosts`, `--src`, `--dest`, `--timeout` |
| `ssh-cli scp download` | `[VPS] [REMOTE] [LOCAL]...` | sim | `--all`, `--hosts`, `--src`, `--dest`, `--timeout` |
| `ssh-cli sftp upload` | `[VPS] [LOCAL] [REMOTE]...` | sim | `--all`, `--hosts`, `--src`, `--dest`, `--recursive`, `--timeout` |
| `ssh-cli sftp download` | `[VPS] [REMOTE] [LOCAL]...` | sim | `--all`, `--hosts`, `--src`, `--dest`, `--recursive`, `--timeout` |
| `ssh-cli sftp ls` | `<VPS_NAME> <REMOTE>` | sim | `--timeout` |
| `ssh-cli sftp mkdir` | `<VPS_NAME> <REMOTE>` | sim | `--timeout` |
| `ssh-cli sftp rmdir` | `<VPS_NAME> <REMOTE>` | sim | `--timeout` |
| `ssh-cli sftp rm` | `<VPS_NAME> <REMOTE>` | sim | `--timeout` |
| `ssh-cli sftp stat` | `<VPS_NAME> <REMOTE>` | sim | `--timeout` |
| `ssh-cli sftp rename` | `<VPS_NAME> <FROM> <TO>` | sim | `--timeout` |
| `ssh-cli tunnel` | `<VPS_NAME> <LOCAL_PORT> [REMOTE_HOST] [REMOTE_PORT]` | sim | `--socks5`, `--remote-socket`, `--reverse`, `--timeout-ms`, `--bind`, `--i-accept-network-exposure` |
| `ssh-cli health-check` | `[VPS_NAME]` | sim | `--all`, `--hosts`, `--use-active`, `--timeout` |
| `ssh-cli secrets status` | nenhum | não | nenhuma |
| `ssh-cli secrets init` | nenhum | não | `--keyring`, `--force` |
| `ssh-cli secrets reencrypt` | nenhum | não | nenhuma |
| `ssh-cli completions` | `<SHELL>` | não | nenhuma |
| `ssh-cli commands` | nenhum | não | nenhuma |
| `ssh-cli schema` | `[NAME]` | não | nenhuma |
| `ssh-cli doctor` | nenhum | não | `--probe-ssh`, `--hosts` |
| `ssh-cli locale show` | nenhum | não | nenhuma |
| `ssh-cli locale set` | `<LOCALE>` | não | nenhuma |
| `ssh-cli locale clear` | nenhum | não | nenhuma |
| `ssh-cli tls provider` | nenhum | não | nenhuma |
| `ssh-cli tls paths` | nenhum | não | nenhuma |
| `ssh-cli tls mtls list` | nenhum | não | nenhuma |
| `ssh-cli tls mtls import` | nenhum | não | `--name`, `--cert`, `--key` |
| `ssh-cli tls mtls show` | `<NAME>` | não | nenhuma |
| `ssh-cli tls mtls remove` | `<NAME>` | não | nenhuma |
| `ssh-cli tls acme account create` | nenhum | não | `--staging`, `--contact`, `--force` |
| `ssh-cli tls acme account show` | nenhum | não | nenhuma |
| `ssh-cli tls acme issue` | nenhum | não | `--domain`, `--staging`, `--print-challenge` |
| `ssh-cli tls acme complete` | nenhum | não | `--domain` |
| `ssh-cli tls acme status` | nenhum | não | `--domain` |
| `ssh-cli tls acme list` | nenhum | não | nenhuma |

- Estas flags são obrigatórias: `--name`, `--host` e `--user` no `vps add`, `--file` no `vps import`, `--timeout-ms` no `tunnel`, `--name`, `--cert` e `--key` no `tls mtls import`, `--contact` no `tls acme account create`, e `--domain` no `tls acme issue` e no `tls acme complete`
- O `--key` do `tls mtls import` é a chave privada do certificado, enquanto o do conjunto de autenticação é a chave SSH
- O `--check` do `vps add` roda um `health-check` logo depois de cadastrar o host
- O `--max-chars` é o alias legado do `--max-command-chars`
- O `--keyring` do `secrets init` escolhe o mesmo cofre da flag global `--use-keyring`
- As formas longas `--verbose` e `--quiet` são aceitas em todo lugar onde as curtas `-v` e `-q` são, e o `--help` funciona em todo comando


## Portabilidade dos modos de tunnel
- Os quatro modos de `tunnel` existem em todo sistema suportado: encaminhamento local padrão, `--reverse`, `--socks5` e `--remote-socket`
- `--remote-socket <PATH>` nomeia um socket Unix no servidor, não nesta máquina: localmente a CLI só fala TCP e pede ao servidor que alcance o socket
- O que decide o `--remote-socket` é o suporte do servidor à extensão `direct-streamlocal@openssh.com`, detectada no protocolo em vez de adivinhada pela plataforma local
- Em um servidor sem essa extensão o modo não funciona, seja qual for o cliente
- O modo a partir de um cliente Windows não foi validado contra nenhum servidor
- `--remote-socket` valida somente o que não pode ser válido em host POSIX algum: caminho vazio, caminho relativo ou byte NUL embutido, cada um com exit 64
- Checar a existência local seria errado, porque o caminho pertence a um sistema de arquivos que esta máquina não vê
- `--socks5` abre uma escuta TCP local e fala RFC 1928 CONNECT sem autenticação, então não depende de plataforma alguma
- `--reverse` pede ao servidor que escute
- Quem decide se o servidor permite esse bind são o `GatewayPorts` e o `AllowTcpForwarding` dele, que são configurações do servidor e não uma característica da plataforma do cliente
- O `--bind` local é lido como endereço IP pelo clap em todo sistema, então um erro de digitação falha com exit 2 antes de qualquer negociação SSH
- Qualquer bind roteável exige `--i-accept-network-exposure` em toda plataforma
- Um túnel reverso pedido em loopback (`localhost`, `::1` ou qualquer endereço de 127.0.0.0/8) dispensa essa flag e recusa conexões de fora, mesmo quando `GatewayPorts yes` faz o servidor escutar na rede
- O bind remoto sob `--reverse` é comparado como texto, e não lido como IP (a RFC 4254 admite nomes e o texto vazio), então um erro de digitação ali dá exit 64 da guarda de exposição
- Os dois comportamentos são idênticos em toda plataforma, porque nenhuma das checagens consulta o sistema do host
- Note também que `--bind` é aceito e então ignorado sob `--reverse` em toda plataforma


## Portabilidade do SCP
- SCP é somente arquivos regulares em toda plataforma (sem transferência recursiva de diretório)
- Use `sftp upload|download --recursive` para árvores (sem seguir link simbólico)
- Downloads com falha ou em andamento usam um caminho irmão terminado em `.ssh-cli.partial` e depois renomeiam para o lugar (padrão atômico igual em toda plataforma)
- `kill -9`, rede morta, um segundo sinal ou, fora do Linux, um terminal fechado podem deixar um arquivo com esse sufixo nesta máquina ou, depois de um `sftp upload`, na pasta do servidor, então apague-o quando nenhuma transferência estiver rodando
- O upload envia em blocos de 32 KiB em todo sistema (evita carregar o arquivo inteiro na RAM)
- A preservação de mtime e modo segue o estilo OpenSSH com o `-p` remoto e a linha `T`
- Quando a CLI roda em Unix, as APIs locais de permissão aplicam o modo recebido de um servidor Unix
- Quando o servidor se identifica como OpenSSH do Windows, o modo recebido é ignorado e o arquivo local mantém o modo anterior ou o padrão do sistema
- Quando a CLI roda no Windows, os bits de permissão podem não bater com o octal do Unix, então não conte com fidelidade completa à ACL POSIX
- O `scp upload` de um arquivo local que anuncia tamanho 0 e tem conteúdo, como em `/proc` no Linux, sai 64 e deixa o arquivo do servidor como estava, enquanto o `sftp upload` envia o conteúdo
- Um arquivo de `/sys` tem menos conteúdo do que anuncia, então os dois envios saem com 74 e `retryable: false`, e o arquivo do servidor pode ficar mudado, por `scp`, e por `sftp` quando ele já existia lá
- Use a linha de produto 0.5.3 como piso para SFTP em toda plataforma (integridade de upload G1)
- Verifique o destino com checksum
- A matriz de SSH real E01–E21 (E10–E14 SCP, E17/E18 checksum e árvore SFTP, E19/E20 redução do payload, E21 rotação do keyring num profile vivo) em `scripts/e2e_real_ssh.py` é validada principalmente em hosts Linux
- `--local-sshd` é só Unix, e no Windows o script para com `FAIL E00: --local-sshd is Unix-only`
- Prefira um `sshd` local ou uma VPS descartável
- Nunca repita falhas de autenticação em série em hosts de produção (o fail2ban bane o endereço)


## Desempenho por alvo
- Toda chamada inicia, responde e termina em todo sistema, então nenhum processo fica residente entre as chamadas
- Compilações musl podem mudar o comportamento do alocador de memória
- Habilite `musl-allocator` quando necessário
- O tempo de ida e volta da rede (RTT) domina as operações remotas em todo sistema


## Agentes validados por plataforma
- Hosts Linux são a superfície principal de validação para agentes que rodam a CLI como subprocesso
- macOS e Windows seguem o mesmo contrato da CLI e os mesmos JSON schemas
- Os aliases de descoberta da raiz funcionam em todo sistema: `ssh-cli doctor` (alias de `vps doctor`) e `ssh-cli schema` (catálogo embutido ou o corpo de um schema)
- Os contratos JSON (evento `scp-transfer`, `tunnel_listening`, flags de autenticação em tunnel e health-check) são idênticos em todo sistema
- Veja AGENTS.pt-BR.md e docs/schemas/
- O `--bind` do tunnel tem padrão `127.0.0.1` (loopback) em toda plataforma
- Sobrescreva só quando for expor a escuta de propósito
- Agentes em contêiner devem preservar os exit codes e a separação entre stdout e stderr
- O tracing padrão fica no nível error para manter o stderr do agente livre de texto INFO, a menos que `-v`/`-vv`/`-vvv` seja passado (escopo na crate, `RUST_LOG` do ambiente é ignorado)
- Leia os contratos de máquina só do stdout
- Trate o tracing em stderr como log fora do contrato
- Os envelopes de erro JSON usam stderr quando o modo JSON está ativo
- Os auxiliares de E2E com SSH real ficam em `scripts/e2e_real_ssh.py` (sem vazamento de segredo, só local, E01–E21, nunca falhas de autenticação em série em produção)
- O carimbo de `ssh-cli --version` (versão do `Cargo` + hash git + `-dirty` opcional) é igual em todo sistema
- Sem `.env` do produto: só XDG, `--config-dir` e flags da CLI


## Matriz local de vários sistemas (G-E2E-18)
- Código do produto: módulos `src/platform/{linux,macos,windows}.rs`, e só o comportamento do Linux é validado por execução local
- O código de Windows e macOS só passa por checagem de tipos
- Binários de várias arquiteturas via `scripts/dist_multiarch.py` (flags `--targets`, `--out-dir`, `--jobs`, `py -3` no Windows e `Cross.toml`) quando o `cross` ou um linker cruzado local com sysroot estiverem instalados
- Todo gate é um script local rodado à mão, e os mantenedores validam principalmente em Linux
- Confira as notas de tamanho de caminho e de socket do agente no macOS e no Windows antes de criar a tag de um release


## Notas de release
- Só as entradas da 0.5.7 e da 0.5.6 descrevem o comportamento atual, as entradas mais antigas são história
### 0.5.7 — servidor acessado
- As regras que dependem do servidor acessado estão na seção "Dois sistemas em toda chamada"
- O que depende da máquina onde a CLI roda está na tabela "Comportamento conforme o sistema dessa máquina"
- O `exec` não embrulha mais o comando em `sh -c`, que um servidor Windows não tem
- Reconhecer um servidor OpenSSH do Windows muda a elevação, o `--description`, os caminhos do `scp`, o modo dos downloads e os nomes dos arquivos locais
- Windows e macOS não foram validados, nem como máquina onde a CLI roda nem como servidor acessado
### 0.5.6 — keyring e contrato
- O keyring compila um cofre real nos três sistemas: Keychain no macOS, Credential Manager no Windows e Secret Service por zbus nos demais alvos unix
- Um cofre indisponível sai 69 em toda plataforma em vez de responder sucesso, então uma máquina sem barramento de sessão informa a verdade
- A versão mínima de Rust é 1.89 nos três alvos, exigida pelo russh 0.65
- O binário release Linux x86_64 instalado mede 9048976 bytes com sha256 `a4c2079731cbbd8dc4a0d212baa87e904d5d507ff458f6726de96599cd728536`
- macOS e Windows seguem só com checagem de tipos, porque a bateria roda em Linux
### 0.5.6 — fechamento da auditoria
- A lista de CAs do TLS deixa de fora a `emSign ECC Root CA - G3`, que perdeu a confiança, e o `scripts/check_advisory_hits.py` reprova a bateria quando um aviso de segurança alcança o lockfile
- Um resultado de um só registro aceita `--select` e `--truncate-content`, e uma lista reduzida sem envelope informa a contagem no stderr
- Nenhuma mudança específica de plataforma: os mesmos três alvos compilam e passam os mesmos gates
- A migração para criptografia em Rust puro foi revertida, então o provider TLS continua `aws_lc_rs` e compilar do código-fonte ainda exige um compilador C
### 0.5.6 — edição e renomeação
- `vps rename <NAME> <NEW_NAME>` e `vps edit <NAME> --name <NEW>` mudam o nome do host nativamente, com as credenciais intactas
- O registro cifra cada segredo sem dado associado, então ele continua legível sob o nome novo
- Cada gravação cifra de novo com nonce novo, o que é normal e nunca muda o texto em claro
- Isso substitui o desvio export/edit/import, que descartava a autenticação por agente em silêncio porque o export não carregava campo de agente
- Oito flags de limpeza removem o campo em vez de sobrescrevê-lo
- `--dry-run` cobre os dois verbos
- O lock da configuração espera um `--lock-wait-ms` limitado e depois sai 69 em vez de travar
- `commands --json` publica todo argumento
- O modo texto escapa caracteres de controle, de formatação e bidirecionais em todo sistema, e o JSON os mantém crus
- Um nome novo de host aceita só letras ASCII, dígitos, ponto, hífen e sublinhado, e um `config.toml` antigo com outros nomes ainda carrega
- Uma pasta de configuração que a CLI cria nasce com modo `0700`, e uma existente é apertada só quando é a pasta XDG padrão
- `--config-dir something.toml` faz da pasta pai a pasta de configuração de todos os arquivos

### 0.5.5 — release de segurança de designação de alvo
- Corrige GAP-SSH-EXEC-ARGC-001: `exec`/`sudo-exec`/`su-exec` decidiam o host alvo pela contagem de posicionais
- Assim `exec <HOST> --step <CMD>` executava o nome do host como binário remoto no host que `connect` selecionara por último
- BREAKING: um único posicional agora é erro de uso
- Alcance o marcador ativo com a nova `--use-active <COMMAND>`
- O envelope de host único ganhou `target_resolved` e `target_source`, então ligue os consumidores novos a esses campos
- `host_resolved` e `host_source` são os aliases de leitura da 0.5.5
- O envelope também ganhou `active_fallback`, e o `doctor` passou a informar `local.active_vps`

### 0.5.4 — release de segurança e de uso nativo por agentes
- Corrige uma negação de serviço (DoS) remota antes da autenticação no banner SSH (A1)
- Impede que bits setuid enviados pelo servidor caiam no arquivo baixado (A3)
- Fecha a janela de leitura pública em chaves privadas ACME/mTLS (A2)
- Adiciona flags de redução de payload aplicadas antes da serialização: `--select`, `--filter`, `--limit`, `--sort`, `--dedupe-by`, `--count-only`, `--truncate-content`, `--max-output-bytes`
- BREAKING: falha parcial em vários hosts agora sai com exit 1 (era 65)
- BREAKING: `--bind` fora do loopback exige `--i-accept-network-exposure`
- Novo evento `tunnel_closed`
