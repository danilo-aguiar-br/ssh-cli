# Política de Segurança


[![Política de Segurança](https://img.shields.io/badge/security-policy-007AFF)](#reportar-uma-vulnerabilidade)

- Leia este documento em [Inglês (en)](SECURITY.md)


## Versões suportadas
- A linha de produto atual é a 0.5.x e a última versão publicada é a 0.5.7
- A tabela abaixo mostra quais versões do ssh-cli recebem correções de segurança
- Usuários em linhas sem suporte devem atualizar para a linha atual

| Versão | Situação | Correções de segurança |
| --- | --- | --- |
| 0.5.7 | Suportada | Sim, última versão e linha atual |
| 0.5.x antes da 0.5.7 | Suportada | Sim, linha atual, porém a 0.5.6 e as anteriores não têm as correções da 0.5.7, a 0.5.5 e as anteriores também não têm as da 0.5.6, e as de 0.5.0 a 0.5.4 têm o GAP-SSH-EXEC-ARGC-001, então atualize para a 0.5.7 |
| 0.4.x | Suportada | Críticas e altas quando viável, prefira atualizar para a 0.5.x |
| 0.3.x | Limitada | Só críticas quando viável, e o SCP da 0.3.9 do crates.io não funcionava, então atualize para a 0.5.3 ou mais nova para transferir arquivos |
| 0.2.x | Limitada | Só críticas quando viável |
| 0.1.x | Sem suporte | Sem correções |
| < 0.1 | Sem suporte | Sem correções |


## Vulnerabilidades conhecidas
- Toda versão do ssh-cli anterior à 0.5.7 pode deixar um arquivo baixado de servidor Windows com escrita liberada para todos os usuários locais, como descrito em [Correções de segurança na 0.5.7](#correções-de-segurança-na-057)
- Essas versões também podem deixar a senha de elevação na entrada do comando, enviá-la a um comando forçado que ignora o pedido, imprimir uma linha de um `config.toml` quebrado com a senha que está nela, aceitar de novo um servidor cuja linha do `known_hosts` não tem impressão digital e conectar sem TLS quando a configuração de TLS é inválida
- Essas versões também podem perder dados: um `secrets init --force` cortado no meio pode deixar as senhas guardadas sem nenhuma chave que as abra, e um `scp upload` de um arquivo do `/proc` esvazia o arquivo do servidor e sai com 0
- Toda versão do ssh-cli anterior à 0.5.6 usa dependências atingidas pelos avisos de segurança abaixo, então atualize para a 0.5.7
- O `russh` abaixo da 0.65.1 é atingido por RUSTSEC-2026-0492, RUSTSEC-2026-0495, GHSA-fw5c-8223-6h42 e GHSA-3hm4-p7h4-rvwp
- O `rustix` 1.1.4 é atingido por RUSTSEC-2026-0486
- `webpki-roots` 1.0.9, `rustls-webpki` 0.103.15 e `webpki-root-certs` 1.0.9 são atingidos por RUSTSEC-2026-0381, RUSTSEC-2026-0382 e RUSTSEC-2026-0383 (CVE-2026-111943)
- A 0.5.6 também usa `curve25519-dalek` 5.0.0, `url` 2.5.8, `serde_json` 1.0.150 e `p521` 0.14.0, atingidos por RUSTSEC-2026-0620, RUSTSEC-2026-0592, RUSTSEC-2026-0649, RUSTSEC-2026-0650, RUSTSEC-2026-0659 e RUSTSEC-2026-0662
- A 0.5.6 também compila com o `chrono`, atingido por RUSTSEC-2026-0543 (sem manutenção e sem versão corrigida)
- A 0.5.6 também usa o `russh` 0.65.1, atingido por GHSA-ppq4-8rhp-9xrq, GHSA-7qgr-cjxw-6vjf, GHSA-m769-ww2m-fh88 e GHSA-2g9f-8rqf-xc75
- A 0.5.7 ainda usa três crates declaradas sem manutenção: `zvariant` 5.15.1 (RUSTSEC-2026-0370), `zbus_names` 4.3.5 (RUSTSEC-2026-0371) e `zvariant_derive` 5.15.1 (RUSTSEC-2026-0372)
- Elas vêm com a parte que fala com o cofre do sistema no Linux, que não tem versão sem elas, e o `deny.toml` registra cada uma como exceção, com o motivo
- A causa, a versão corrigida e o limite residual de cada aviso já fechado estão em [Correções de segurança na 0.5.7](#correções-de-segurança-na-057) e [Correções de segurança na 0.5.6](#correções-de-segurança-na-056)
- Para relatar uma vulnerabilidade nova, siga [Reportar uma vulnerabilidade](#reportar-uma-vulnerabilidade)


## Correções de segurança na 0.5.7
### Servidores Windows — permissão de arquivo, caminho do scp e elevação
- Um arquivo baixado de um servidor Windows podia chegar com escrita liberada para todos os usuários locais, porque a permissão que o servidor informava era aplicada na cópia local
- A permissão informada por um servidor Windows agora é ignorada: um arquivo de destino que já existe mantém a permissão dele, e um arquivo novo recebe o padrão do sistema local
- O `sftp` aplica a permissão no arquivo parcial antes de o nome final aparecer, então o nome final nunca existe com a permissão errada
- O PowerShell não consegue mais interpretar como código um caminho remoto do `scp`: o caminho vai entre aspas duplas, e um caminho com aspas duplas retas ou curvas, `%`, `$`, crase, `*`, `?`, `[` ou caractere de controle é recusado com exit 64 antes de qualquer comando ser enviado
- `sudo-exec` e `su-exec` são recusados com exit 64 antes de o canal do comando abrir, então a senha de elevação nunca chega a um servidor que não tem `sudo` nem `su`

### Avisos de segurança em dependências — russh, curve25519-dalek, url, serde_json e p521
- O `russh` agora é 0.67.1, o que fecha a GHSA-ppq4-8rhp-9xrq, a GHSA-7qgr-cjxw-6vjf, a GHSA-m769-ww2m-fh88 (canais que o cliente não pediu) e a GHSA-2g9f-8rqf-xc75 (a chave do servidor não era conferida de novo quando a sessão renovava as chaves)
- As chaves RSA usam a `rsa` 0.10.0, a primeira versão com a correção da RUSTSEC-2023-0071, e assinatura RSA com SHA-1 nunca é oferecida nem aceita
- Um arquivo de chave privada RSA abaixo de 2048 bits é recusado, mas o tamanho de uma chave que fica no agente SSH não é conferido
- `curve25519-dalek` agora é 5.1.0, o que fecha a RUSTSEC-2026-0620: a parte que usa AVX-512 podia calcular um resultado errado, só em x86_64 e só em um binário compilado com ela
- `url` agora é 2.5.9, o que fecha a RUSTSEC-2026-0592, um estouro de pilha em `Url::origin()`, função que o código desta CLI não chama
- `serde_json` agora é 1.0.157, o que fecha a RUSTSEC-2026-0649 (um `RawValue` lido de um mapa pulava a validação), a RUSTSEC-2026-0650 (uma entrada maliciosa estourava a pilha) e a RUSTSEC-2026-0659 (uma chave booleana de mapa podia gerar um texto de erro inválido)
- `p521` agora é 0.14.1 e `ecdsa` agora é 0.17.1, o que fecha a RUSTSEC-2026-0662, um vazamento da chave privada quando quem assina recebe um prehash longo
- Esta CLI assina com SHA-512, caminho que o aviso declara não afetado, então nenhuma chave P-521 precisa ser trocada por causa do uso aqui
- O manifesto pede `russh` 0.67.1, `url` 2.5.9 e `serde_json` 1.0.157 como mínimo, então o lock não consegue voltar para uma versão vulnerável
- O `chrono` (RUSTSEC-2026-0543) não é mais compilado em nenhum sistema suportado (Linux, macOS e Windows): as datas desta CLI agora usam o `time`, e o `russh-sftp` agora é 4.0.0, que não usa o `chrono`
- O `chrono` saiu também do `Cargo.lock`, porque o `russh-util` 0.66.0, do `russh` 0.67.1, não o declara, então uma ferramenta que lê apenas o lock não lista mais esse aviso

### Todos os servidores — senhas, chaves e identidade
- Quando o `sudo` ou o `su` não pedia a senha, o comando podia lê-la na própria entrada, e agora o comando começa com a entrada vazia nos dois casos
- O `sudo-exec` e o `su-exec` enviavam a senha logo depois do comando, então um comando forçado que ignora o pedido podia recebê-la, e agora a senha só vai depois de uma marca que o servidor imprime antes do `sudo` ou do `su`
- Quando um comando forçado rodava o pedido dentro de um terminal, o terminal repetia a senha, que podia aparecer no `stdout` do JSON, e agora ela não é enviada ali
- Um erro de TOML ou JSON no cadastro ou em um arquivo de importação mostra só a linha, a coluna, o campo e o motivo, nunca o conteúdo do arquivo, que podia ter uma senha. Um erro no arquivo da conta ACME guardada, que tem a chave da conta, mostra só a linha e a coluna
- Uma linha do `known_hosts` sem impressão digital sai com 77 para aquele host, quando antes era ignorada e o servidor era aceito como novo, e o `--replace-host-key` conserta a linha
- Configuração de TLS inválida no registro de um host é recusada com exit 64, quando antes a conexão seguia como SSH sem TLS
- `--password`, `--key` ou `--use-agent` na linha de comando substitui as credenciais salvas, quando antes uma chave recusada caía em silêncio para a senha salva
- O `secrets init --force` mantém a chave nova em `secrets.key.next` até o cadastro ser salvo, então uma falha ou um `kill` no meio não perde mais as senhas guardadas
- Nunca apague o `secrets.key.next`: depois de uma troca de chave cortada no meio, ele pode ser a única chave que abre o cadastro, e uma cópia só do `secrets.key` não o abriria. Os outros comandos leem esse arquivo e o deixam lá, então rode `secrets init --force` de novo para terminar a troca
- Um cofre do sistema que não responde não faz mais a CLI criar uma segunda chave para um cadastro com senhas cifradas: a chamada sai com 69, a menos que outro lugar tenha a chave que o abre
- Com `--use-keyring`, uma chamada que grava uma chave ou um cadastro cifrado sai com 69 enquanto o cofre não responde
- No Linux e no macOS, a gravação por um `config.toml` que é um link seu vai para o arquivo apontado e mantém o link, quando antes o link virava um arquivo comum e o verdadeiro ficava com o conteúdo antigo. Depois de uma troca de chave, uma ferramenta que refizesse o link deixava o cadastro sem abrir
- Essa gravação sai com 74 e não muda nada quando o arquivo verdadeiro é de outro usuário ou não pode ser gravado, e deixa o arquivo verdadeiro com acesso só do dono
- Um link do `config.toml` que pertence a outro usuário nunca é seguido por uma gravação, que põe um arquivo comum no lugar dele, então ninguém mais escolhe qual arquivo é gravado
- O `secrets init --force` sai com 64 quando o `secrets.key` é um link, ou quando o `config.toml` é um link e a pasta do arquivo verdadeiro tem outra `secrets.key`, porque a chave antiga ficaria para trás. Ponha o próprio arquivo da chave no lugar do link dela, ou apague essa outra chave, e só depois faça a troca
- Guardar a primeira senha por um link do `config.toml` também sai com 64 quando a pasta do arquivo verdadeiro tem outra `secrets.key`
- O `secrets status` e o `vps doctor` dizem `plaintext` enquanto houver um segredo guardado em claro, quando antes diziam `encrypted`, e o `secrets reencrypt` o cifra
- O `vps import` sai com 64 quando liberaria o `sudo` em um host que está com ele desligado, então rode antes `vps edit <NAME> --enable-sudo` se for isso que você quer
- O `vps import` também sai com 64 quando substituiria um host e perderia uma credencial guardada ou a configuração de TLS dele, e aí nada é importado. Um arquivo que traz outro método de login é aceito, e ele substitui a senha ou a chave antiga daquele host
- Um túnel reverso pedido em loopback recusa uma conexão que o servidor informa vir de fora daquela máquina, mesmo quando o `GatewayPorts yes` faz o servidor escutar na rede
- O `--tls-ca <PATH>` faz o SSH-over-TLS confiar só nas CAs desse arquivo para o host, e quando o arquivo some a conexão falha com exit 66 em vez de voltar às CAs públicas
- O `tls acme complete` salva a chave privada, com permissão 0600, antes de enviar o pedido, e o `tls mtls import` recusa uma chave que não é par do certificado
- Um arquivo criado por uma transferência já nasce restrito, então um arquivo privado nunca aparece por um instante com permissão aberta, exceto um arquivo novo vindo de servidor Windows, que recebe o padrão do sistema local, e um download feito no Windows, que não tem chmod. Uma pasta nova no servidor é fechada logo depois de criada, antes de qualquer arquivo entrar

### Todos os servidores — nomes em lote e comandos não terminados
- O `scp` em lote confere todo nome de arquivo local que vem de um caminho remoto e o mantém dentro da pasta escolhida, as mesmas duas conferências que o `sftp` já fazia
- Um nome de host com `../` em um `config.toml` editado à mão podia fazer um download de frota por `sftp` gravar fora da pasta escolhida, e agora `/`, `\` e `%` nesse nome viram `%2F`, `%5C` e `%25`
- O `scp upload` de um arquivo que diz ter 0 bytes e tem conteúdo, como em `/proc`, esvaziava o arquivo do servidor e saía com 0. Agora ele sai com 64 e deixa esse arquivo como estava, e o `sftp upload` envia o conteúdo
- Um timeout agora encerra o comando remoto, quando antes o deixava rodando e sempre dizia `retryable: true`, o que levava um agente a rodar o mesmo comando duas vezes
- Em um servidor OpenSSH em Unix o aborto envia o sinal aos processos pelo número, e só aos que descendem do `sshd` dessa mesma conexão, nunca pelo texto do comando
- No `sudo-exec` e no `su-exec` o aborto usa o mesmo `sudo` ou `su`, e a senha é enviada de novo só pelo stdin de um canal, nunca no comando e nunca em log
- O aborto só envia a senha de novo depois que o servidor a aceitou, então uma senha errada não acrescenta falha de login à conta, menos nos casos descritos abaixo
- Com `--step` cada passo envia a senha de novo, então uma senha errada conta de novo em cada passo
- Quando o fim não é confirmado, o erro traz `remote_process_may_be_running: true`
- Um comando que começou e foi cortado pelo prazo, por um sinal ou por uma sessão perdida sai sempre com `retryable: false`, mesmo com o fim confirmado, porque parte do trabalho pode estar feita
- `sftp rm`, `sftp rmdir`, `sftp mkdir` e `sftp rename` saem com `retryable: false` quando a resposta se perde depois do envio do pedido
- Depois que um sinal foi enviado, só uma lista completa de processos de um servidor OpenSSH em Unix confirma o fim. Um canal que fecha antes do primeiro sinal conta como comando que terminou sozinho, e o que ele deixou em segundo plano não é procurado
- O `sftp` confere os nomes de uma árvore inteira antes da primeira gravação, e recusa com exit 64 um nome que seria alterado ou que se repetiria com outro
- Um destino local que é FIFO, dispositivo ou link para pasta é recusado com exit 64, e também uma subpasta local que é link no download de uma árvore

### Limites residuais — 0.5.7
- As regras de Windows dependem da identificação que o servidor envia, então um servidor Windows que a esconde é tratado como qualquer outro servidor
- Quando o `sudo` está escrito dentro de um `exec` comum, um login que não é root não consegue enviar sinal direto ao que o `sudo` iniciou, e o TERM chega a esse comando pelo próprio `sudo`, que o repassa
- Um comando assim só pode continuar vivo se ignorar o TERM, e nesse caso o erro traz `remote_process_may_be_running: true`, então use o `sudo-exec` para um comando que precisa ser encerrado
- Um processo que um `exec` comum passou para uma sessão própria, por exemplo com `setsid`, continua vivo de propósito, e o erro traz o aviso, a menos que o processo já tivesse perdido o pai, como com `setsid -f`, e aí o aviso pode não vir
- Um processo da mesma sessão que perdeu o pai e tem um grupo próprio também continua vivo, e o erro traz o aviso
- Um processo que passou para uma sessão própria e perdeu o pai antes de uma listagem do aborto o ver também pode escapar, sem o aviso, e também o que perdeu o pai e tem um grupo próprio onde o `ps` do servidor não mostra a sessão, como no macOS
- Sem o `ps` no servidor, com um comando forçado que ignora o comando pedido ou em servidor que não seja OpenSSH, o erro traz sempre `retryable: false`, e `remote_process_may_be_running: true` a menos que o comando tenha terminado sozinho antes do primeiro sinal
- A mesma resposta vem quando um servidor OpenSSH não lista os processos a tempo, lista só uma parte deles ou não mostra nenhum do comando, mesmo que o processo tenha terminado
- Em um servidor muito carregado ou em uma rede lenta, ou depois de um segundo Ctrl+C, o aborto pode parar antes do último KILL e deixar o comando vivo, até um elevado, com o aviso no erro, então confira o servidor antes de repetir
- Um servidor que mostra parte dos processos do comando e esconde os outros ainda pode fazer a CLI informar um fim que não aconteceu, e com `hidepid` a lista pode ser parcial, o que a CLI informa como fim não confirmado
- Onde há um comando forçado configurado, por exemplo com `ForceCommand`, a listagem do aborto o executa de novo
- O `sudo-exec` e o `su-exec` só enviam a senha do comando depois de uma marca que o servidor imprime antes do `sudo` ou do `su`, então um comando forçado que ignora o comando pedido não a recebe, e a chamada termina em erro, `remote_refused` quando esse comando acaba ou `ssh_timeout` quando ele espera a entrada
- Depois que essa marca chega, o aborto envia a senha com cada TERM e KILL sem esperar outra marca, então só receberia a senha um comando forçado que aceita o primeiro pedido e troca um seguinte por um programa que lê a entrada
- Um comando forçado que grava a entrada e repassa o comando pedido sem terminal ainda recebe a senha
- Com um comando forçado, a saída 0 do `exec`, ou do `sudo-exec` sem senha, não prova que o comando pedido rodou, porque o código é o do comando forçado
- Um comando forçado que só aceita um texto começado por `sudo` ou `su` recusa o `sudo-exec` e o `su-exec` com senha, porque um `echo` vem antes
- Um comando forçado que roda o pedido dentro de um terminal, como o `script` e outros gravadores de sessão, não funciona com o `sudo-exec` e o `su-exec` com senha: a marca volta com outro fim de linha, então a senha não é enviada, de propósito, porque o terminal a repetiria na saída
- Essa chamada sai com 74, com `ssh_timeout` no fim do prazo quando o `sudo` ou o `su` pede a senha, ou com `remote_refused` na hora quando o `sudo` não pede, e aí o comando já rodou, então apague a senha guardada com `vps edit <NAME> --clear-sudo-password`
- O `sudo-exec` e o `su-exec` esvaziam a entrada antes de o comando começar, mas no `su-exec` um arquivo de login do root que lê a entrada, como um `.bashrc`, roda antes disso e ainda pode ler a senha
- Uma senha errada no `sudo-exec` pode contar como duas falhas na conta, porque o `sudo` pergunta de novo e encontra o fim da entrada
- Quando um programa auxiliar do login vira root sem sessão própria, ou quando o `ps` do servidor não mostra o usuário real, o aborto pode tomar uma senha errada por aceita e enviá-la de novo, o que conta mais falhas na conta
- Quando o `sudo` pede senha e a marca do `sudo-exec` só chega depois do prazo ou de um sinal de parada, a senha não é enviada e o comando não roda, mas o `sudo` conta uma falha de login na conta, mesmo com a senha certa, então aumente o `--timeout` antes de repetir, enquanto o `su-exec` não conta nenhuma
- Quando o `sudo` não pede senha, o `log_input` no `sudoers` pode gravar no log do servidor a que a CLI enviou, então apague a guardada com `vps edit <NAME> --clear-sudo-password` ou desligue esse log para este login
- Uma regra do `sudoers` com o texto exato do comando precisa incluir o prefixo `exec </dev/null; `, que o `sudo-exec` acrescenta quando envia uma senha, e também a linha do comentário quando você passa `--description`
- Um envio por `scp` interrompido ou de um arquivo de `/sys`, ou um por `sftp` sobre um arquivo existente ou em uma pasta em que o servidor proíbe renomear ou apagar, pode deixar parte do arquivo com o nome final. O erro avisa disso, e repetir um envio interrompido conserta
- Dois envios ao mesmo tempo para o mesmo arquivo remoto podem sair os dois com sucesso e com o conteúdo misturado, por `scp` ou por `sftp` sobre um arquivo que já existe, então envie cada um com um nome próprio e troque com `exec` e `mv -f`
- Um `scp upload` para um FIFO que ninguém lê no servidor pode deixar o `scp` remoto esperando lá, e o erro não diz isso, então confira o servidor antes de repetir
- O `sftp` para com exit 64 assim que uma pasta passa de 100000 entradas, mas o limite vale para cada pasta, então um servidor que inventa pastas sem fim só é parado pelo prazo
- Um envio por `sftp` sobre um arquivo existente primeiro tira as permissões de grupo e de outros que o arquivo local não tem, e só depois envia o conteúdo
- O `vps export -o` e os downloads de `scp` e `sftp` recusam um arquivo do próprio perfil, e o `--allow-plaintext-secrets` em um perfil sem chave recusa um segredo que começa com `sshcli-enc:`, todos com exit 64
- O `vps export -o` grava por cima de qualquer outro arquivo existente, inclusive outro cadastro `.toml` da mesma pasta que não está em uso
- Um host guardado por uma versão antiga com opção de TLS e o TLS desligado continua conectando sem TLS, então ligue-o com `vps edit <NAME> --tls`
- `kill -9`, uma rede morta, um segundo sinal ou, fora do Linux, o terminal fechado podem deixar um arquivo temporário com parte do conteúdo, `*.ssh-cli.partial` nesta máquina, então apague-o quando nenhuma transferência estiver rodando
- Um envio por `scp` sobre um arquivo existente mantém a permissão antiga até o fim da cópia, então quem lia o conteúdo antigo pode ler o novo enquanto ele chega, e o `sftp` não tem esse limite
- Um envio sobre um arquivo existente termina com a permissão do arquivo local, como faz o `scp -p`, então um arquivo 644 enviado sobre um 600 o deixa em 644, por `scp` e por `sftp`
- `kill -9` durante uma gravação do cadastro pode deixar `config.toml.tmp` na pasta de configuração, com acesso só do dono, e a próxima gravação o substitui
- `kill -9` durante a gravação do `secrets.key`, de um export ou de um arquivo de TLS pode deixar um arquivo `.tmpXXXXXX` na mesma pasta, com acesso só do dono, então apague-o à mão quando nenhum `ssh-cli` estiver rodando. Quando o `config.toml` é um link, a gravação do cadastro também deixa um arquivo assim, na pasta do arquivo verdadeiro
- Esses arquivos guardam o que estava sendo gravado: uma chave, uma chave privada de TLS, ou o cadastro com os hosts e usuários legíveis e as senhas como estavam guardadas. O de um export em JSON com `--include-secrets` tem as senhas em texto claro
- Um export em TOML com segredos feito antes de uma troca de chave ainda abre com a chave antiga, então apague-o se essa chave vazou. Um em JSON não precisa de chave nenhuma, porque as senhas dele estão em texto claro
- Um `known_hosts` que é link não continua link: guardar um servidor novo põe um arquivo comum no lugar dele, e o arquivo verdadeiro não muda. Se uma ferramenta refizer o link, os servidores guardados nesse meio-tempo são aceitos como novos
- Windows e macOS: NÃO VALIDADO, então a prova se limita ao Linux e a um servidor Windows simulado


## Correções de segurança na 0.5.6
### Avisos de segurança em dependências — russh, rustix, async-executor e webpki-roots
- O `russh` 0.62.5 agora é 0.65.1, o que fecha a RUSTSEC-2026-0492 (gravidade alta, funções do `client::Handler` chamadas para um canal que nunca foi aberto) e a RUSTSEC-2026-0495 (o servidor de agente nunca chamava `Agent::confirm`)
- A mesma atualização fecha a GHSA-fw5c-8223-6h42, em que um tamanho máximo de pacote zero travava toda escrita do canal, e a GHSA-3hm4-p7h4-rvwp, um estouro de pilha antes da autenticação causado por um certificado OpenSSH dentro de outro
- `Handler::check_server_key` agora recebe `&PublicKeyOrCertificate`, e a parte de certificado nunca é usada, porque `Preferred::DEFAULT` deixa `host_key_certificates` vazio, então a chave embutida passa pela mesma conferência TOFU
- O `rustix` 1.1.4, marcado como inseguro na memória (unsound) pela RUSTSEC-2026-0486, agora é 1.1.6, e o `async-executor` 1.14.0, retirado do crates.io (yanked), agora é 1.14.1
- O `webpki-roots` 1.0.12 remove mais oito raízes que perderam a confiança: emSign Root CA - C1 e emSign ECC Root CA - C3 na 1.0.11, depois Buypass Class 2, Buypass Class 3, DigiCert Trusted Root G4, QuoVadis Root CA 1 G3, QuoVadis Root CA 3 G3 e Certigna Root CA na 1.0.12
- A verificação `advisory-hits` lia `advisory.patched_versions` enquanto o `cargo audit` publica `versions.patched`, então dizia que não havia versão corrigida para avisos que tinham uma, e agora lê o campo publicado

### Cofre do sistema (keyring)
- `ssh-cli secrets init --keyring` informava sucesso e não guardava nada
- A causa era a crate, não a máquina: `keyring = "3"` trazia a 3.6.3, que não tem nenhuma feature ligada por padrão e usava um cofre de mentira (`mock`) dentro do próprio processo
- O `mock` guardava a chave na memória do processo que a gravou, então a chamada seguinte respondia `encryption_active: false` e o agente ficava com um sucesso em que não podia confiar
- Agora o projeto usa o `keyring` 4.2.0 com a feature `v1`, que compila um cofre de verdade nos três sistemas: Keychain no macOS, Credential Manager no Windows e Secret Service por zbus nos outros sistemas Unix
- O cofre é consultado por `Entry::store_status()` antes de toda gravação e de toda leitura, então um cofre indisponível sai com 69 em vez de responder `Ok`
- Uma segunda causa foi medida: a opção `--keyring` do `secrets init` nunca chegava ao resto do programa, porque só a opção global `--use-keyring` era repassada
- Uma terceira causa foi medida: uma chave gravada por um `secrets init --keyring` anterior não era encontrada sem repetir a opção
- A entrada do cofre é separada por um resumo (digest) do caminho da pasta de configuração, porque o cofre do sistema é da máquina, enquanto `secrets.key` e `config.toml` são de cada perfil
- Sem essa separação, uma execução isolada com `--config-dir` gravava por cima da chave do perfil real, o que esta auditoria viu acontecer
- Uma quarta causa foi medida em uma compilação intermediária da própria 0.5.6: `--use-keyring secrets init` respondia `key_source: xdg_file`, porque o subcomando recebia só a opção dele, e a global nunca chegava à gravação
- Uma quinta causa foi medida em um perfil em uso: `secrets init --keyring` em um perfil que já tinha `secrets.key` respondia `key_source: keyring` e criava uma segunda chave, e o arquivo continuava respondendo primeiro em toda leitura seguinte
- O perfil passava a ter duas chaves primárias diferentes, o `secrets status` respondia `xdg_file`, e nenhum segredo já cifrado abria com a chave que o comando acabava de dizer que era a ativa
- A proteção agora olha o perfil em vez do destino, então uma chave que já existe em qualquer um dos dois lugares recusa a gravação sem `--force`, e o `--force` remove a outra para sobrar exatamente uma chave depois da troca
- D2: `secrets init --force` não grava mais `secrets.key.bak`
- A cópia de segurança deixava a chave em disco a cada troca e violava a regra do projeto contra arquivos de backup
- O cofre é acessado por uma thread própria do sistema, porque a interface bloqueante do zbus prende a thread que a chama em um reator `async-io` enquanto o processo roda um runtime Tokio com várias threads

### Limites residuais — cofre do sistema (keyring)
- A gravação e a leitura no cofre são provadas no Linux com barramento de sessão, e macOS e Windows só passam pela checagem de tipos na verificação `cross-targets`, então o Keychain e o Credential Manager não são executados pela bateria desta versão
- Uma máquina sem barramento de sessão sai com 69, e os testes informam SKIP, nunca PASS
- O resumo do caminho da pasta de configuração é um identificador, não um segredo, então ele não resiste a um atacante local que já consegue ler os nomes das entradas do cofre

### Raízes TLS e verificação de avisos — A1 e A4
- A1: a lista de raízes TLS (Transport Layer Security) não confia mais em uma autoridade que perdeu a confiança: `webpki-roots` 1.0.9, `rustls-webpki` 0.103.15 e `webpki-root-certs` 1.0.9 ainda traziam a `emSign ECC Root CA - G3`, e as intermediárias da eMudhra abaixo dela têm a chave privada exposta ao público (Mozilla Bug 2083449, CVE-2026-111943, RUSTSEC-2026-0381/0382/0383)
- O SSH-over-TLS monta o `RootCertStore` a partir dessa lista, então o defeito o alcançava, enquanto o cliente ACME (Automatic Certificate Management Environment) usa o cofre de certificados do sistema
- O mínimo está travado no manifesto, `webpki-roots = "1.0.10"`, e o lock usa `rustls-webpki` 0.103.17 e `webpki-root-certs` 1.0.10
- A trava no manifesto existe de propósito: uma atualização só do lock podia voltar à versão comprometida em silêncio, e agora ela não compila
- A4: uma verificação nova compara o banco de avisos com as dependências em uso a cada execução: `scripts/check_advisory_hits.py` roda `cargo audit --json` e falha em qualquer entrada de `vulnerabilities.list` ou em pacote retirado do crates.io (yanked)
- A verificação mais antiga, `advisory-freshness`, media só a idade da cópia local, então um banco velho podia deixar a bateria verde com uma CVE em aberto

### Limites residuais — raízes TLS e verificação de avisos
- A verificação `advisory-hits` se recusa a rodar quando o banco de avisos passa de sete dias, então uma máquina sem rede falha em vez de passar com dado velho
- A trava cobre as três crates do aviso medido: um aviso futuro contra outra crate continua dependendo da próxima atualização do banco

### Saída em texto, nomes de host e pasta de configuração
- Sequências de escape de terminal não chegam mais ao terminal do operador no modo texto: um nome de host, uma mensagem de erro ou um campo guardado podia trazer ESC, BEL ou caracteres bidi, e o modo texto os imprimia crus
- `src/output/sanitize.rs` troca caracteres de controle, de formatação e bidi por texto no estilo `\u{1b}`, em um ponto único por onde passa todo o texto: mensagens de sucesso, erro e aviso, `vps list`, `vps show`, `health-check`, `doctor` e as saídas em lote
- `sftp ls` e `sftp stat` também escapam `\n` e `\t` do nome remoto, então um servidor hostil não consegue forjar linhas extras em uma listagem
- A saída JSON não muda, porque é para máquina e o `serde_json` já escapa ESC e BEL
- Um nome de host novo só aceita certos caracteres: `VpsName::try_new` aceita letras ASCII, dígitos, ponto, hífen e sublinhado, começando por letra ou dígito, de 1 a 255 bytes
- Essa regra vale no `vps add`, no destino do `vps rename` e do `vps edit --name`, e no `vps import`
- A leitura continua tolerante, então um `config.toml` antigo com nome hostil ainda carrega, o `doctor` lista o nome escapado em `local.invalid_host_names` e o `vps rename` o conserta
- Duas tabelas de host que normalizam (NFC) para o mesmo nome fazem o carregamento falhar com exit 65 e `config has two hosts named ...`, então um host nunca some em silêncio
- Um nome que vira alvo (`exec`, `health-check`, `--hosts`, `connect`) é recusado com exit 64 quando traz caractere de controle, de formatação ou bidi
- `tls mtls import --name` recusa os mesmos caracteres com exit 64 e não cria pasta, então um nome de identidade não vira nome de pasta hostil
- A pasta de configuração nasce privada: todo nível de pasta que a CLI cria recebe a permissão `0700`, onde antes herdava `0755` do umask ao lado de um `config.toml` `0600`
- Uma pasta que já existe só passa para `0700` quando é a pasta XDG padrão, não é symlink e pertence ao usuário atual
- Qualquer outra pasta que já existe nunca recebe chmod: o `doctor` informa `local.config_dir_exposed` e `local.config_dir_permissions`, e um aviso de log fica visível com `-v`
- `vps export -o` cria com `0700` as pastas que faltam, e `known_hosts.lock` e `lang` nascem `0600`, sem um instante aberto antes de um chmod
- O RUSTSEC-2026-0235 é resolvido por remoção: o aviso vinha do `rkyv`, que só entrava no lock pelo `rust_decimal` opcional, então o módulo de dinheiro sem uso e essa dependência saíram
- A remoção é uma mudança BREAKING para quem usa a biblioteca, e o changelog traz o caminho de migração
- O pacote publicado não leva mais os nove `scripts/*.sh`, o arquivo solto `json` da raiz nem arquivos `*.snap.new` pendentes, e o `exclude` do `Cargo.toml` os mantém fora
- O `vps rename` não tem etapa própria para cifrar de novo, e a credencial nunca é digitada outra vez: o `VpsRecord` cifra os segredos sem dado associado, então o valor cifrado não fica preso ao nome do host
- O texto cifrado muda, porque a gravação comum cifra cada segredo de novo com um nonce novo, e o que permanece é a credencial, legível com o nome novo
- O desvio export, edit e import acabou: o `vps export` oculta os segredos de propósito, então esse ciclo obrigava o operador a digitar de novo uma credencial em argv ou em arquivo, que é a exposição que as opções de stdin existem para evitar
- Esse export também não levava `use_agent` nem `agent_socket`, então um host autenticado por agente voltava sem autenticação e falhava na conexão seguinte, não no import
- Limpar um campo não pode deixar um host inutilizável em silêncio: as opções de limpeza, oito na 0.5.6 e nove desde a 0.5.7, são recusadas com exit 64 quando o resultado ficaria sem método principal de autenticação, ou quando `--no-agent-socket` removeria o único endereço do agente em um sistema sem padrão
- Um registro malformado já guardado é pior que uma edição recusada, porque todo comando posterior herda o defeito
- A espera pela trava é limitada, então um processo travado ou hostil que a segura não prende a CLI: a trava do cadastro espera `--lock-wait-ms` (padrão 5000, máximo 300000), com pausas aleatórias que crescem, e depois sai com 69 `unavailable`, que pode ser repetido
- Antes disso, um processo vizinho que segurasse o `config.toml.lock` bloqueava toda gravação por tempo indeterminado, sem saída, sem código e sem diagnóstico

### Limites residuais — saída em texto, nomes de host e pasta de configuração
- O stdout e o stderr de um `exec` remoto não são escapados, de propósito, então um servidor hostil ainda pode escrever sequências de escape neles
- Eles também não são os bytes exatos: a saída é convertida para texto UTF-8, e desde a 0.5.7 o JSON traz os bytes originais em `stdout_base64` e `stderr_base64` quando essa conversão perde algo
- O JSON mantém crus todos os caracteres do conjunto escapado, por exemplo U+202E e ZWSP, porque JSON é para máquina
- O Windows não tem chmod, então a pasta de configuração e os arquivos dela, inclusive o `secrets.key`, dependem da ACL do perfil, e lá a CLI não confere o acesso ao seu arquivo de chave privada
- As opções globais que moldam a saída reduziam só listas, então não alcançavam o objeto do `doctor`: leia `local.config_dir_exposed` com `ssh-cli doctor --json | jaq .local.config_dir_exposed` (uma mudança posterior da 0.5.6 trouxe o `--select` para objeto único, então este limite descreve as primeiras correções da 0.5.6)
- macOS e Windows só passam pela checagem de tipos na verificação `cross-targets`, então a permissão `0700` não foi executada lá
- Um registro antigo com caractere de controle em tag, host ou usuário ainda sai com 65, porque só o NOME do host é tolerado no carregamento
- Os textos de erro em JSON ficam em inglês de propósito, para o agente receber texto estável


## Correções de segurança na 0.5.5
- GAP-SSH-EXEC-ARGC-001: o host alvo era escolhido pela quantidade de argumentos posicionais, não pelo conteúdo (CWE-441). `exec`, `sudo-exec` e `su-exec` aceitavam um ou dois: dois significavam `<VPS> <COMANDO>`, um significava "comando no host que o `connect` marcou por último"
- `--step` é uma opção que se acumula, não um argumento posicional, então `exec <HOST> --step <CMD>` caía no caso de um argumento só
- O nome do host passava a ser executado como binário remoto (exit remoto 127) e todo `--step` seguinte rodava no host marcado: um host que o operador nunca digitou
- Como os passos seguintes davam certo, o processo saía com 0, então o operador lia sucesso enquanto serviços do systemd, pacotes e regras de firewall iam parar em outro lugar
- Isso é defeito de segurança e não de ergonomia: em uma CLI de acesso remoto, o ponto crítico não é o que executa, é onde
- Não exigia atacante: bastava uma linha de comando ambígua de um operador legítimo, e é por isso que é mais grave que um defeito que precisa de um servidor hostil
- Corrigido tornando a ambiguidade impossível, sem adivinhar a intenção: um argumento posicional sozinho agora é erro de uso (exit 64) em todo comando remoto, `health-check` inclusive
- Diga o alvo de forma explícita com `<VPS> <COMANDO>`, com um seletor (`--all`, `--hosts a,b`, `--tags prod`), ou use o marcador de propósito com a nova `--use-active`
- Usar `--use-active` sem nenhum marcador sai com 66
- A falha agora acontece na leitura dos argumentos, antes de abrir qualquer conexão, então o engano custa uma mensagem de uso em vez de uma auditoria em dois hosts
- GAP-SSH-EXEC-ENVELOPE-002, o envelope de um host só não dizia o nome do host, então o desvio acima não podia ser visto pelo stdout: a frota já mostrava um `name` por host, enquanto a chamada a um host só, justamente a que trocava de alvo em silêncio, não mostrava nenhum, o contrário do que o risco pedia
- O resultado de uma transferência, do `exec` e das formas elevadas dele e do `health-check` em um host traz `target_resolved` e `target_source` (`argv` | `active_marker`), e o `exec` acrescenta `active_fallback`. O envelope de erro traz os três assim que o alvo é conhecido, e antes disso eles ficam ausentes em vez de vazios
- `host_resolved` e `host_source` continuam como nomes alternativos de leitura da 0.5.5
- Use os nomes canônicos em todo consumidor novo
- O `doctor` informa `local.active_vps`, então uma máquina já consegue ler o marcador: antes da 0.5.5 nenhum comando o mostrava, e a única saída era abrir o arquivo XDG
- Atualize para a 0.5.5 por causa dos dois
- Nenhum precisa de atacante remoto, e o primeiro alterava em silêncio a máquina errada


## Correções de segurança na 0.5.4
- A1, o servidor podia derrubar o processo pelo registro em log do aviso de boas-vindas (banner), antes da autenticação: o banner SSH é entrada remota que chega antes da autenticação e é guardada para o log de diagnóstico
- O teto de log `AUTH_BANNER_MAX_CHARS` (512) já existia (G-SSH-14)
- O defeito era cortar por posição de byte, o que causa pânico sempre que o corte cai no meio de um caractere de vários bytes
- O perfil de release usa `panic = "abort"`, então o pânico encerra tudo na hora: um servidor não autenticado conseguia matar o processo com um banner que tivesse um único caractere não ASCII no lugar certo, e derrubar junto uma frota inteira de hosts
- O corte agora cai sempre entre dois caracteres
- Note o limite residual da correção: o russh monta o banner completo antes de entregá-lo, então o cliente ainda guarda o texto inteiro na memória. O que A1 impede é o pânico, não o uso de memória
- É a classe mais grave aqui, porque não exige credencial nenhuma
- A2, chaves privadas de ACME e mTLS (TLS mútuo) legíveis por todos por um instante: as chaves em XDG `tls/acme/` e `tls/mtls/` eram gravadas com `std::fs::write`, que cria o arquivo legível por qualquer usuário local e só depois restringe a permissão, e nesse intervalo outro usuário da máquina podia ler
- As gravações agora passam pela função compartilhada que cria o arquivo em `0600`, então esse intervalo não existe
- Corrigir a permissão depois apenas encurta a exposição
- Nunca a elimina
- A3, bits de elevação enviados pelo servidor no arquivo baixado: o cabeçalho `C` do SCP e os atributos do SFTP (SSH File Transfer Protocol) são produzidos pelo servidor, então a permissão que trazem não é confiável
- A máscara `0o7777` permitia que um servidor hostil pusesse setuid, setgid ou sticky no arquivo local
- As permissões recebidas agora passam pela máscara `SFTP_PERM_MASK_UNTRUSTED` (`0o0777`), então só as permissões `rwx` comuns são aceitas do servidor
- A ponta remota não tem autoridade para decidir o que é privilegiado na sua máquina
- Escutar fora do loopback agora exige confirmação: `tunnel --bind` fora do loopback exige `--i-accept-network-exposure` (G-TUN-R13)
- Antes disso, `--bind 0.0.0.0` publicava em silêncio o serviço remoto encaminhado para toda a rede local
- Com `--reverse` a mesma opção protege o endereço em que o servidor escuta, porque é essa a ponta exposta naquele sentido
- Atualize para a 0.5.4 por causa das quatro
- A1 e A3 podem ser exploradas por um servidor remoto
- A2 pode ser explorada por outro usuário da mesma máquina


## Reportar uma vulnerabilidade
- Reporte problemas de segurança pelo [GitHub Security Advisories](https://github.com/danilo-aguiar-br/ssh-cli/security/advisories/new) do repositório público `ssh-cli`, que é o canal privado preferido
- Use o e-mail daniloaguiarbr@proton.me só como alternativa, quando o relato privado no GitHub estiver indisponível
- Nunca abra issue, pull request ou discussion pública no GitHub para relatos de segurança
- Inclua uma reprodução mínima, as versões afetadas e o comportamento esperado e o obtido
- Inclua detalhes de ambiente como SO, arquitetura e versão do rustc
- Inclua uma estimativa de gravidade CVSS v4.0 quando possível (CVSS 3.1 aceito como alternativa) para acelerar a triagem
- Omita ou mascare as credenciais reais em todo anexo e trecho de log


## SLA de resposta
- A triagem de cada relato começa em até 72 horas úteis após o envio
- A confirmação de recebimento é enviada no mesmo prazo de 72 horas úteis
- Você recebe um identificador do caso e o contato de um mantenedor responsável
- O andamento é informado pelo menos a cada 7 dias até a solução ou a divulgação pública


## SLA de correção por severidade CVSS
- Gravidade crítica (CVSS 9.0 a 10.0) recebe correção em até 7 dias corridos após a triagem validada
- Gravidade alta (CVSS 7.0 a 8.9) recebe correção em até 14 dias corridos após a triagem validada
- Gravidade média (CVSS 4.0 a 6.9) recebe correção em até 30 dias corridos após a triagem validada
- Gravidade baixa (CVSS 0.1 a 3.9) recebe correção em até 90 dias corridos após a triagem validada
- As correções publicadas trazem uma entrada no CHANGELOG e um GitHub Security Advisory quando a linha afetada ainda tem suporte


## Política de divulgação
- Divulgação coordenada é o padrão para vulnerabilidades validadas
- A divulgação pública é adiada até haver uma versão corrigida ou até vencer o prazo do SLA de correção, com o motivo documentado
- Pesquisadores podem publicar após acordo mútuo ou após o fim do prazo combinado


## Política de atualização de segurança
- As correções de segurança chegam primeiro na linha atual
- As linhas mais antigas só recebem uma correção quando o impacto e o esforço justificam o trabalho
- Os usuários devem atualizar com `cargo install ssh-cli --locked --force` após uma versão de segurança
- `python3 scripts/generate_sbom.py` grava um SBOM CycloneDX (software bill of materials, lista de componentes do software) em `target/sbom/ssh-cli.cdx.json` quando o `cargo-cyclonedx` está instalado
- Sem o `cargo-cyclonedx` o mesmo comando grava só um inventário do `cargo tree`, que não é um SBOM


## Hall da fama
- Pesquisadores de segurança que pedirem crédito público são listados aqui após a divulgação coordenada
- A lista começa vazia desde que o projeto passou para `danilo-aguiar-br`


## Modelo de ameaça (produto: G-SEC-10)
- Fronteira de confiança: os argumentos da CLI, as variáveis de ambiente, os arquivos XDG (`config.toml`, `secrets.key`, `known_hosts`) e o servidor SSH remoto são entradas não confiáveis
- Só a identidade local do processo e o cofre do sistema (quando ligado) merecem confiança maior
- O que se protege: senhas SSH, frases-senha de chave e senhas de sudo e su (na memória e guardadas), impressões digitais dos servidores (TOFU), a chave primária AEAD (Authenticated Encryption with Associated Data) (`secrets.key` ou cofre), o poder de rodar shell remoto, SCP e encaminhamento de portas e, como o GAP-SSH-EXEC-ARGC-001 provou, a identidade do host alcançado, já que o mesmo comando rodando na máquina errada é uma falha de segurança mesmo com todas as credenciais intactas
- Adversários considerados: (1) argumentos e ambiente hostis vindos da CLI ou de um agente
- (2) servidores SSH maliciosos ou interceptação no caminho (MITM, com troca da chave do servidor)
- (3) outros usuários da mesma máquina que leem arquivos abertos a todos ou listas de processos
- (4) crates transitivas comprometidas (cadeia de fornecimento)
- (5) linha de comando ambígua de um operador ou agente legítimo: sem atacante nenhum
- O GAP-SSH-EXEC-ARGC-001 era dessa classe: uma linha de comando bem formada que o produto resolvia para um host que ninguém nomeou
- Trate "qual máquina isto alcança" como pergunta controlada por um atacante, mesmo quando não existe atacante
- Fora de escopo: isolamento entre clientes de um SaaS, XSS e CSRF de navegador, fuga de contêiner, proteções do kernel contra Spectre além do isolamento normal de processo, e ataques a serviços que ficam no ar (esta CLI executa e sai)
- Controles: validação por tipos nas entradas da CLI, do import e dos caminhos
- `SecretString` + zeroize
- ChaCha20-Poly1305 nos segredos guardados
- TOFU com comparação da impressão digital em tempo constante
- Montagem do comando de shell com escape de aspas simples e segredos no stdin do canal, onde a senha do `sudo` ou do `su` espera uma marca do servidor (0.5.7)
- Nenhum programa local é chamado para fazer o SSH
- Saída de texto segura para o terminal: caracteres de controle, de formatação e bidi são escapados em mensagens, listas e erros (0.5.6), mas não na saída de um comando remoto
- Caracteres restritos para nome de host e nome de identidade mTLS na criação (0.5.6)
- A pasta de configuração nasce `0700` (0.5.6)
- `deny.toml` + `cargo deny check` local
- `overflow-checks` na compilação de release
- `unsafe` documentado, só no contato com o console e com os sinais do sistema
- Quando revisar: releia este modelo em qualquer mudança que acrescente protocolos de rede, processos que ficam no ar, novos lugares para guardar segredos ou `unsafe` fora das chamadas ao sistema


## Política de transporte e criptografia (G-TLS)
- Caminho padrão: o transporte de rede do produto é SSH-2 por `russh` em TCP puro
- A criptografia da conexão usa o aws-lc-rs (`ssh-real`)
- A autenticação do servidor é TOFU (`known_hosts` sob XDG)
- SSH-over-TLS opcional: quando o host tem `tls = true` (ou `--tls` em `vps add`/`edit`), o cliente abre o TCP, completa a negociação rustls (SNI + mTLS opcional) e só então roda o SSH dentro do TLS
- Piso: rustls ≥ 0.23.18 (nunca as versões 0.23.13–0.23.17, atingidas pela CVE do Acceptor), o valor `min_rustls` que `ssh-cli tls provider` imprime
- O manifesto pede mais que o piso: o `Cargo.toml` declara `rustls = { version = "0.23.25" }`
- Provedor de criptografia: o binário chama `CryptoProvider::install_default` só com `aws_lc_rs` (uma vez, antes do runtime Tokio)
- A biblioteca usa `ClientConfig::builder` e o provedor padrão do processo, e nunca o reinstala
- O segundo provedor, `ring`, é proibido no `deny.toml`
- Proibidos: `native-tls`, OpenSSL, `libssh2-sys` e o uso de `ring` no produto
- A leitura de PEM usa `rustls-pki-types` (e não o `rustls-pemfile`, que está sem manutenção)
- mTLS: arquivos PEM de certificado e chave de cliente sob XDG `tls/mtls/<nome>/` (`ssh-cli tls mtls import`, `ssh-cli tls mtls list`, `ssh-cli tls mtls show`, `ssh-cli tls mtls remove`) ou caminhos absolutos no registro do host
- CAs confiáveis: o SSH-over-TLS confia nas CAs públicas embutidas no binário, e o `--tls-ca <PATH>` em `vps add`/`edit` as substitui naquele host pelas de um arquivo PEM, até um `vps edit <NAME> --no-tls-ca`
- O cliente ACME confia no cofre de certificados do sistema, e o `--tls-ca` não o alcança
- ACME: Let's Encrypt via `instant-acme` (DNS-01, dois passos para agente: `tls acme issue --domain <DOMAIN> --print-challenge` → publicar TXT → `tls acme complete --domain <DOMAIN>`)
- Conta e certificados sob XDG `tls/acme/` (0o600)
- `tls acme account create`, `tls acme issue` e `tls acme complete` param no primeiro sinal e no `--timeout`, ou em 120 segundos sem ele
- Um `account create` cortado no meio pode deixar na CA uma conta que a CLI não conhece
- Prefira o ambiente de teste da CA, com `--staging`, nos seus testes
- A compressão do canal SSH fica desligada (o cliente só oferece `none`), para que o tamanho dos dados comprimidos não revele segredos que passam pelo canal
- As verificações de versão e de dependências desta política são scripts locais (`cargo deny check`, `cargo tree`, testes residuais) (G-TLS-11)


## Mapa STRIDE (componentes críticos: G-SECDEV-03)

| Componente | S | T | R | I | D | E | Controles principais |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Argumentos, ambiente e segredos por stdin da CLI | argumentos falsos de um agente | opções adulteradas | negar em qual host rodou | vazamento pelos argumentos | stdin enorme | elevação por sudo-exec | clap tipado + segredo por stdin → `SecretString` + teto de tamanho + alvo dito de forma explícita, com `target_resolved` / `target_source` no resultado do `exec`, de uma transferência ou do `health-check` em um host (0.5.5) |
| XDG `config.toml` / `secrets.key` | host forjado | segredos reescritos | - | leitura por outro usuário | arquivo cortado ou corrompido | - | arquivo 0o600 + pasta 0o700 fora do Windows (0.5.6) + flock + AEAD nos segredos guardados |
| TOFU `known_hosts` | interceptação do host (MITM) | troca da impressão digital | - | descoberta da impressão digital | trava presa | - | flock + comparação em tempo constante + `--replace-host-key` explícito |
| Sessão SSH (russh) | servidor falso | MITM ou troca de chave | - | escuta do canal | travamento ou inundação | shell remoto | TOFU + prazos + nenhum programa local chamado |
| Montagem do comando remoto (`sh -c` sudo/su) | - | injeção de caracteres especiais | - | segredo nos argumentos | - | elevação sem intenção | escape de aspas simples + senha no stdin do canal, só depois de uma marca do servidor (0.5.7) |
| Frota (vários hosts) | - | tarefas fora de ordem | - | vazamento de um host no log de outro | esgotamento de recursos | - | limite por `Semaphore` + cancelamento + JSON com segredos ocultos |
| Saída de texto no terminal | nome de host hostil se passando por outro | ESC ou bidi redesenha a tela | - | linhas escondidas ou forjadas | - | - | ponto único de escape + nome com caracteres restritos (0.5.6) |
| Dependências (cadeia de fornecimento) | crate com nome parecido | crate maliciosa | - | porta dos fundos | compilação travada | - | `deny.toml` + `cargo deny` local + `--locked` + proibições de TLS no lockfile |

### Riscos residuais aceitos
- A primeira conexão a um servidor guarda a chave dele sem perguntar, então um impostor que responda nesse momento é aceito e recebe a senha, quando ela é a forma de login. Compare o valor `SHA256:` guardado no `known_hosts` com o que o `ssh-keygen -lf` mostra no servidor
- O `secrets.key` fica ao lado do `config.toml`, então quem copia a pasta inteira abre as senhas guardadas. Quando isso importar, guarde a chave no cofre do sistema, ou em um arquivo de outra pasta com `--secrets-key-file`
- Quem pode gravar no `config.toml` consegue apontar um host para outro endereço ou passar uma senha cifrada de um host para outro, porque o valor cifrado não fica preso ao host
- Uma senha em argv ainda é aceita, com um aviso, então prefira stdin
- O host remoto, depois da autenticação, tem confiança total para o comando único que o operador pediu, premissa que só vale depois que o alvo é dito de forma explícita, e é por isso que a 0.5.5 tornou isso obrigatório
- Outro processo com o mesmo UID pode ler a memória deste, e esse isolamento é do sistema, não desta CLI
- Ameaças como Spectre e outros vazamentos laterais da CPU ficam fora de escopo para uma ferramenta comum que executa e sai


## Logs e vazamento de segredos (G2 / G14)
- Nunca conte com a variável `RUST_LOG` do ambiente para depurar o produto, porque ele a ignora (ela não guarda configuração)
- Use só as opções graduadas: `-v` (info) / `-vv` (debug) / `-vvv` (trace), por `ArgAction::Count`
- O filtro sempre se limita à crate do produto (`warn,ssh_cli=*`): nunca `debug` ou `trace` para tudo
- Isso impede o russh (e outras dependências) de despejar senhas ou dados do canal no stderr
- Nem o `-vvv` liga o despejo do canal cifrado do russh
- Só a crate `ssh_cli` (mais as dependências em nível warn) está na lista permitida
- Prefira a 0.5.3 ou mais nova, para que um agente não ligue por acidente o debug global que vazava credenciais nas linhas antigas


## Boas práticas para usuários
- Prefira autenticação por chave privada a senha quando o host permitir
- Mantenha todo arquivo de chave privada com permissão `0600`: fora do Windows, o do login SSH é recusado com exit 64 quando o grupo ou outros têm acesso a ele, mas os de `--secrets-key-file` e `--tls-client-key` são lidos com qualquer permissão
- Prefira `--password-stdin`, `--sudo-password-stdin` e `--su-password-stdin` a segredos em argv (uma senha em argv gera um aviso no stderr desde a 0.5.2)
- Uma opção de senha na linha de comando, como `--sudo-password-stdin`, `--su-password-stdin` ou `--password-stdin`, vale para todos os hosts da chamada, até para o que não tem senha guardada
- Prefira as opções de senha por stdin em execuções de agentes
- Evite deixar segredos reais no histórico do shell
- Os segredos guardados são cifrados por padrão (ChaCha20-Poly1305): a primeira gravação de um segredo cria `secrets.key` (0o600) ao lado do `config.toml`, a menos que você recuse
- O controle dos segredos é só pela CLI e pela pasta XDG: `--allow-plaintext-secrets`, `--secrets-key-file`, `--use-keyring` ou `secrets.key` em XDG
- O produto não guarda nada em `.env`
- Ordem da chave: `--secrets-key-file` → cofre do sistema (com `--use-keyring`) → `secrets.key` em XDG → cofre com a chave de um `secrets init --keyring` anterior
- `SSH_CLI_SECRETS_KEY` e `SSH_CLI_SECRETS_KEY_FILE` nunca são usadas como chave, e um comando que carrega a chave primária sai com 64 enquanto uma delas estiver definida, a menos que `--secrets-key-file` informe a chave
- CLI: `ssh-cli secrets status|init|reencrypt` (nunca imprime a chave mestra)
- `--json` emite `secrets-init` / `secrets-reencrypt` sem o conteúdo da chave
- Recuse a cifra só em testes: `--allow-plaintext-secrets` (nada fica no ambiente)
- Nunca grave em log a chave mestra, senhas ou segredos decifrados
- `--include-secrets` para um pipe ou sem terminal exige `-o`/`--output` ou `--i-understand-secrets-on-stdout` (proteção contra segredos despejados por acidente no stdout). Um corpo JSON leva as senhas em texto claro, mesmo com `-o x.toml`, e só o TOML de `--output-format text` as mantém cifradas, quando o cadastro está cifrado
- Mantenha o `config.toml` com permissão `0600` e restrinja os locais de backup
- Investigue o erro de mudança da chave do servidor (TOFU) antes de usar `--replace-host-key`
- Nunca faça commit de cadastros de hosts com segredos reais
- Nunca faça commit no repositório de arquivos locais de ferramentas (ex.: `.setting.cyber/`), da configuração do Grok (`~/.grok/config.toml`), de `config.toml` / `secrets.key` / `known_hosts` em XDG, nem dos arquivos de senha entregues ao script E2E (`--password-file`, `--sudo-password-file`)
- O E2E com SSH real (G-E2E-05) deve manter as credenciais fora da árvore: prefira `python3 scripts/e2e_real_ssh.py --local-sshd` (sshd sem privilégio no loopback, só Unix), ou as opções de laboratório `--host`, `--port`, `--user` e `--password-file` (mais `--sudo-password-file`, um caminho ou `-` para stdin), ou `$HOME/.grok/config.toml` com `--from-grok-config`
- O script aceita só opções e não lê variáveis de ambiente
- Sem rede ou sem laboratório → SKIP com exit 0. O script recusa configuração do Grok dentro da raiz do repositório
- As senhas de demonstração na documentação pública são só exemplos (ex.: `demo-password-not-real`)
- Nunca as use em hosts reais
- Desligue a elevação com `--disable-sudo` quando a tarefa não deve ganhar privilégios
- Mantenha `tunnel --bind` no loopback, a menos que uma segunda máquina precise mesmo alcançar o túnel
- Qualquer endereço alcançável pela rede exige `--i-accept-network-exposure`, que é a confirmação dessa exposição e não uma formalidade
- Um túnel reverso em `127.0.0.1` atende só o próprio servidor: com `GatewayPorts yes` a porta pode parecer aberta na rede, mas a CLI recusa cada conexão que o servidor informa vir de fora
- Trate `tunnel --remote-socket /var/run/docker.sock` como delegação de privilégio: encaminhar um socket do Docker ou do systemd entrega à porta local toda a autoridade que aquele socket concede no host remoto
- Prefira `tunnel --socks5` no loopback a um túnel fixo aberto à rede quando o agente precisar de vários destinos
- Uma porta local confirmada é melhor que várias expostas
- Rode apenas comandos únicos, que executam e saem
- Nunca espere desta CLI um serviço SSH que fique no ar
- Instale com `--locked`, para que as crates de criptografia não mudem de versão sem querer
- Leia a saída de máquina como JSON, porque o modo texto escapa caracteres de controle para o leitor humano
- Mantenha a pasta de configuração privada: a CLI nunca aplica chmod a uma pasta existente que não seja a XDG padrão, então leia `local.config_dir_exposed` em `ssh-cli doctor --json` e rode `chmod 700` você mesmo quando for `true`
- Depois de atualizar para a 0.5.6 ou mais nova, leia `local.invalid_host_names` em `ssh-cli doctor --json` e conserte cada nome antigo com `ssh-cli vps rename`
- Troque um host entre senha, chave e agente com `vps edit`, que limpa o segredo antigo, em vez do desvio export, edit e import
- Prefira a 0.5.3 ou mais nova, pela integridade do SFTP (G1 corrigiu o envio cortado em 0 bytes), pelos logs limitados à crate do produto (G2/G14: sem despejo de senha pelo russh), pelo piso das dependências (russh 0.67.1, só a partir da 0.5.7), pelo SCP e SFTP que funcionam, pelo erro permanente do ACME (`invalidContact` → exit 64) e pela máscara de três asteriscos (`FIXED_MASK`) mostrada por `vps list` e `vps show`
- Honestidade histórica: a 0.4.1 corrigiu o export com segredos ocultos quando o segredo era vazio (nunca `sshcli-enc:` de um valor vazio) e a saída 0 do túnel depois de abrir a porta
- Por padrão, o `vps export` oculta os segredos: `password` fica como texto vazio e os outros segredos ficam null
- Um segredo vazio deve ser gravado como `""`, e nunca como um valor cifrado `sshcli-enc:` (EXP-001 / 0.4.2)
