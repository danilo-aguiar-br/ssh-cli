# Checklist de release: ssh-cli


> Gates obrigatórios antes de marcar release. O registro de auditoria é local e só do mantenedor (não publicado).

- Leia este documento em [Inglês (en)](RELEASE_CHECKLIST.md)
- Alvo de release / linha de produto: 0.5.7
- Os comandos `git` deste checklist são passos do mantenedor, rodados à mão no clone dele, porque a pasta de fontes usada para editar este documento não tem repositório git
- Gate histórico: 0.4.1 DOC-041 / honestidade AUD-POST (export vazio, tunnel exit 0, paridade de auth, evento scp-transfer)
- O inventário de auditoria é local e não publicado, porque é ignorado pelo git e excluído do cargo
- Mantenedores podem manter localmente
- Testes não devem afirmar seu texto FIXED (G13/G15)
- Suítes residuais: `tests/gaps_v039_integration.rs` (LOG-001, JSON-001, CLI-004, DOC-003, DENY-002, REL/CHG)
- `tests/gaps_v040_integration.rs` (Secure Copy Protocol (SCP) 0.4.0)
- `tests/gaps_v041_integration.rs` (EXP-001, TUN-002, CLI-005/006, IO-009, REL-006)
- `tests/gaps_v042_integration.rs` (AUD-E2E)
- `tests/gaps_v051_integration.rs` (wire/export/secrets 0.5.2)
- `tests/gaps_v057_sftp.rs` (G-SFTP)
- `tests/gaps_v058_e2e_residual.rs` (residual G-E2E: schema e doctor na raiz, um único `vps-added`, `--use-agent`, variáveis de ambiente fora do help e do clap, ACME 64)
- `tests/gaps_v065_exec_target_designation.rs` (GAP-SSH-EXEC-ARGC-001: a família exec e o `ssh-cli health-check` precisam receber o alvo no argv)
- `tests/gaps_v066_transfer_target_designation.rs` (a mesma regra estendida a `scp` e `sftp`)
- `tests/gaps_v067_packaging_reach.rs` (todo arquivo-fonte deve sobreviver ao `cargo package`, porque um padrão de `.gitignore` que engole diretório de código-fonte é invisível a todo build local)
- `tests/gaps_v068_source_language.rs` (prosa não-ASCII fora de citação, a metade que `scripts/check_en_identifiers.py` não consegue ler)
- `tests/gaps_v069_markdown_tables.rs` (linha de tabela cujos pipes não escapados discordam da linha delimitadora renderiza com colunas fantasma, então nenhum gate de prosa a enxergava)
- `tests/gaps_v070_doc_reference_reach.rs` (documento que nomeia uma suíte que o repositório nunca teve, o que a varredura direta não enxerga)
- `tests/gaps_v071_vps_edit_rename.rs` (rename nativo, oito flags de limpeza, dry-run, espera do lock)
- `tests/gaps_v072_edit_truthfulness.rs`, `tests/gaps_v072_import_roundtrip.rs`, `tests/gaps_v072_lock_contention.rs`, `tests/gaps_v072_schema_conformance.rs` e `tests/gaps_v072_storage_hardening.rs` (`updated` verdadeiro, ida e volta do import, exit 69 do lock, envelopes reais contra os schemas, modos de arquivo)
- `tests/gaps_v073_vps_auth_switch.rs`, `tests/gaps_v073_host_name_charset.rs`, `tests/gaps_v073_terminal_escape.rs` e `tests/gaps_v073_config_dir_mode.rs` (as quatro suítes da 0.5.6: troca de auth, nomes de host estritos, escape de terminal, modo do diretório de config)
- `tests/gaps_v074_flag_reach.rs` e `tests/gaps_v075_markdown_format_gate.rs` (cada flag documentada provada por comportamento, e o gate de formatação mantido na bateria)


## Propósito
- Impedir uma release com gaps abertos, documentos defasados da linha de produto ou exceções na cadeia de suprimentos
- Manter honesta a evidência da release (notas de antes e depois da correção no inventário, sem segredos em logs)
- Alinhar a versão do Cargo, o `--version`, a linha de produto dos documentos, as tags e as âncoras do CHANGELOG


## Gates (obrigatórios)
- Gate 0: bateria de gates com `python3 scripts/check_all_gates.py --only fmt,build-release,build-no-default,clippy,doc,test,exec-target,deny,advisory-freshness,advisory-hits,en-identifiers,markdown-format,install-resolve`, que sai 0 com esses treze gates verdes e só o opcional `cross-targets` pulado
- `--list` imprime os ids dos gates, então conte ali em vez de confiar nesta frase
- Doze dos catorze ids mapeiam para os itens abaixo: `fmt` é o Gate 6b, `build-release` é o Gate 1, `build-no-default` é o Gate 1b, `clippy` é o Gate 2, `test` é o Gate 6, `exec-target` é a suíte de argv perigoso do Gate 7, `deny` é o Gate 4, `cross-targets` é o Gate 4c, `advisory-freshness` é o Gate 4d, `advisory-hits` é o Gate 4e, `en-identifiers` é o Gate 3 e `install-resolve` é o Gate 5, enquanto `doc` e `markdown-format` rodam só dentro da bateria
- O gate `doc` roda `RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps --all-features`, então um aviso de rustdoc ou um link intra-doc quebrado reprova a bateria
- O gate `test` dela roda `cargo test --locked --all-features --no-fail-fast`, então uma rodada vermelha lista todos os testes que falham em vez de parar no primeiro
- O stdout dela traz uma linha por gate separada por tabs, com o id, `pass` ou `fail`, o exit code e os milissegundos, depois uma linha `_summary` com `total=`, `failed=` e `skipped=`
- O exit dela é 0 quando todo gate escolhido passa, 1 quando algum falha e 2 em erro de uso, como um id de gate desconhecido
- Rode isso antes de marcar qualquer item abaixo, porque `cargo clippy` e `cargo test` abortam no primeiro alvo que não compila e um único arquivo de teste quebrado esconde o estado de todo gate atrás dele
- O `scripts/check_advisory_freshness.py` roda na bateria, dentro do `scripts/check_advisory_hits.py` e sozinho no Gate 4d
- Gate 1: build de release com `cargo build --release` sai 0
- `cargo build --locked --release` e `cargo build --locked --all-features` não imprimem linha `warning:`, porque o manifesto não carrega mais `package.homepage`, o `serde_with` sem uso nem um cfg redundante do `human-panic`
- Gate 1b: build sem as features padrão com `cargo build --no-default-features` sai 0 (o caminho Windows, A8)
- Gate 2: clippy limpo com `cargo clippy --all-targets --all-features -- -D warnings -W clippy::doc_markdown` sai 0
- Gate 3: identificadores em inglês com `python3 scripts/check_en_identifiers.py` sai 0
- Gate 4: cadeia de suprimentos (DENY-002) com `cargo deny check`, sem `ignore` de CVE do russh, `yanked = "deny"`, e uma lista `ignore` só com as três exceções do `zbus` 5 (RUSTSEC-2026-0370, RUSTSEC-2026-0371 e RUSTSEC-2026-0372), cada uma com o motivo
- O `cargo deny check` sai 0 sem entrada de `ignore` para o `chrono` (RUSTSEC-2026-0543), que não é mais compilado em nenhum sistema suportado (Linux, macOS e Windows)
- O `chrono` não está mais no `Cargo.lock`, porque a `russh-util` 0.66.0, da `russh` 0.67.1, não o declara
- `cargo audit` sai 0 quando o `cargo-audit` está instalado, e `rg -c 'rust_decimal|rkyv' Cargo.lock Cargo.toml` não acha nada (o RUSTSEC-2026-0235 saiu junto com o `rust_decimal` removido)
- Gate 4b: política de criptografia G-TLS, só com gates locais
  - `deny.toml` bane `openssl`, `openssl-sys`, `native-tls`, `libssh2-sys`, `ring`, `ssh2`, `thrussh` e `libssh-rs`
  - `rustls` é permitido de propósito, porque a feature `tls` padrão (SSH-over-TLS, mTLS, ACME) o usa só com o provider `aws_lc_rs`, o manifesto pede `rustls` 0.23.25 e o `ssh-cli tls provider` imprime o piso de segurança `min_rustls` 0.23.18
  - `cargo tree -i openssl`, `-i native-tls`, `-i ring` e `-i flate2` não informam nenhum pacote
  - Compressão SSH é só `none`, e as features do russh não habilitam `flate2`
  - O SECURITY.pt-BR.md tem a política de transporte e criptografia (G-TLS), em que SSH não é TLS e a base de criptografia é o aws-lc-rs
  - Toda máquina de build precisa de compilador C, porque o `aws-lc-sys` compila C, e a migração para criptografia em Rust puro foi tentada e revertida, então não sobra `[patch.crates-io]` nem pasta `vendor-patches/`
- Gate 4c: checagem de tipos para outros sistemas (B1, opcional), só quando o mantenedor pedir, com `python3 scripts/check_cross_targets.py` (`--timeout-secs N` limita cada chamada do cargo), e sem ela Windows e macOS seguem NÃO VALIDADO
  - Confere os tipos de `x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc` e `x86_64-apple-darwin`
  - Todo outro gate desta lista roda só para o sistema da máquina
  - Código sob `#[cfg(target_os = ...)]` de outro sistema é descartado antes da checagem de tipos e fica invisível para eles
  - O alvo Windows já falhou com seis erros enquanto este checklist inteiro estava verde
  - Os três alvos usam `--no-default-features`, porque a pilha TLS padrão puxa `aws-lc-sys`, que compila C (A8), então o cliente SSH real e o código de TLS ficam sem checagem de tipos ali
  - `docs/CROSS_PLATFORM.pt-BR.md` não pode declarar alvo que este script não verifica, e lista o `aarch64-apple-darwin` como não coberto
- Gate 4d: frescor dos advisories com `python3 scripts/check_advisory_freshness.py` sai 0
  - Ele falha quando o clone do banco RustSec é mais velho que a idade aceita, 7 dias por padrão
  - `--db-root` aponta para a pasta que guarda os clones do cargo-deny
- Gate 4e: advisories que atingem o projeto, com `python3 scripts/check_advisory_hits.py` sai 0
  - Ele roda `cargo audit --json --no-fetch` contra o `Cargo.lock` e falha em qualquer advisory de vulnerabilidade, nomeando pacote, versão, id RUSTSEC e a versão corrigida, e em qualquer crate retirada do crates.io
  - Um advisory que só diz que uma crate está sem manutenção não o reprova, porque o Gate 4 cobre esses
  - O `.cargo/audit.toml` não ignora nenhum advisory, porque a `rsa` 0.10.0 do `Cargo.lock` já traz a correção da RUSTSEC-2023-0071
  - Ele se recusa a rodar sobre banco com mais de 7 dias, então um resultado verde sempre vem de uma base atual e nunca de uma velha
  - A correção que ele espera é subir a versão mínima no `Cargo.toml`, nunca uma entrada em `deny.toml` `[advisories] ignore`
- Gate 5: resolução da instalação com `python3 scripts/verify_install_resolve.py` sai 0, com russh no piso de segurança (0.67.1 ou posterior, por GHSA-ppq4-8rhp-9xrq, GHSA-7qgr-cjxw-6vjf, GHSA-m769-ww2m-fh88 e GHSA-2g9f-8rqf-xc75) e o `Cargo.lock` na 0.67.1
- Gate 6: testes completos com `cargo test --locked --all-features --no-fail-fast` verde: a lib mais todo arquivo de `tests/`
- Gate 6b: formatação (G10) com `cargo fmt --check` sai 0
- Gate 7: suítes residuais de gaps verdes, ou seja, todos os testes em `tests/gaps_v038_integration.rs`, `tests/gaps_v039_integration.rs`, `tests/gaps_v040_integration.rs`, `tests/gaps_v041_integration.rs`, `tests/gaps_v042_integration.rs`, `tests/gaps_v051_integration.rs`, `tests/gaps_v057_sftp.rs`, `tests/gaps_v058_e2e_residual.rs`, `tests/gaps_v064_gate_runner.rs`, `tests/gaps_v065_exec_target_designation.rs`, `tests/gaps_v066_transfer_target_designation.rs`, `tests/gaps_v067_packaging_reach.rs`, `tests/gaps_v068_source_language.rs`, `tests/gaps_v069_markdown_tables.rs`, `tests/gaps_v070_doc_reference_reach.rs`, `tests/gaps_v071_vps_edit_rename.rs`, `tests/gaps_v072_edit_truthfulness.rs`, `tests/gaps_v072_import_roundtrip.rs`, `tests/gaps_v072_lock_contention.rs`, `tests/gaps_v072_schema_conformance.rs`, `tests/gaps_v072_storage_hardening.rs`, `tests/gaps_v073_config_dir_mode.rs`, `tests/gaps_v073_host_name_charset.rs`, `tests/gaps_v073_terminal_escape.rs`, `tests/gaps_v073_vps_auth_switch.rs`, `tests/gaps_v074_flag_reach.rs`, `tests/gaps_v075_markdown_format_gate.rs` e `tests/docs_conformance.rs`
- Isso inclui testes que não se chamam `gap_*`
- Esta lista é o mínimo, porque o Gate 6 roda também todo outro arquivo de `tests/`
- `the_test_gate_stays_locked` em `tests/gaps_v064_gate_runner.rs` falha quando o gate `test` perde `--locked` ou `--no-fail-fast`
- Gate 8: e2e local sem VPS real: help, CRUD fake de VPS e completions se comportam como documentado
- Gate 9: teste rápido em VPS real quando disponível: `ssh-cli health-check` / `ssh-cli exec` mais matriz SCP E10–E14 e SFTP E17/E18 (matriz completa E01–E21) via `python3 scripts/e2e_real_ssh.py`
  - Use `--host --port --user --password-file`, ou `--local-sshd` só no Unix, quando houver credenciais
  - Prefira sshd local ou VPS descartável, sem tempestade de falha de autenticação em produção
  - Registre o resultado em notas locais do mantenedor sem segredos (não publique segredos, e o registro de auditoria é só local)
- Gate 10: inventário não publicado
  - O registro de auditoria NÃO DEVE ser publicado, porque é ignorado pelo git e excluído do cargo (regras no `.gitignore` e no exclude do `Cargo.toml`)
  - `rg -n -F '/gaps.md' .gitignore` deve achar a regra (exit 0)
  - PROIBIDO: testes circulares que afirmam texto FIXED dentro do registro de auditoria (G13/G15)
- Gate 11: evidência honesta de antes e depois da correção para mantenedores (DOC-002 / integridade do inventário), com notas só locais e sem segredos embarcados
- Gate 12: texto da versão (REL-002), em que `ssh-cli --version` bate com a versão do Cargo mais o hash do git e mostra `-dirty` quando a árvore está suja
  - O hash vem da variável `SSH_CLI_COMMIT_HASH` do build, depois do git, depois do `.commit_hash`, depois `unknown`
  - Sem essa variável e sem o git, o arquivo dá o hash puro quando a versão nele é igual à do pacote, e `<hash>-dirty` quando cita outra versão
- Gate 13: commit e tag locais de release (REL-003), um passo do mantenedor no clone dele
  - `git status` limpo no commit de release
  - A mensagem do HEAD é a da Release, e a tag local é `vX.Y.Z` (para 0.5.7: `v0.5.7`)
  - Nenhum push remoto sem autorização
- Gate 13b: atualização do `.commit_hash` (obrigatória depois do commit de release), porque o git fica fora deste diretório e o arquivo só pode guardar o commit de release depois que ele existe
  - Depois do commit de release, grave `<short hash> <version>` (para 0.5.7: o hash curto do commit de release, um espaço, `0.5.7`) em `.commit_hash`
  - Recompile com `cargo build --release` e confirme que `ssh-cli --version` mostra esse hash
  - Até esse passo rodar, um build sem git imprime o hash da release anterior com `-dirty`, porque o arquivo cita outra versão
  - O `unknown` só aparece quando o arquivo falta ou está no formato antigo
- Gate 14: sem telemetria, em que `ssh-cli vps doctor --json` informa `"telemetry": false` sob `local` e não há SDKs de métricas ou telemetria na árvore
- Gate 15: sondas temporárias removidas, sem artefatos `_probe_*` sobrando na árvore
- Gate 16: nível padrão de tracing em error (LOG-001)
  - O nível padrão é error (não info), e o stderr no modo tunnel/JSON é só o envelope (sem avisos INFO como "Tunnel SSH:" / "iniciando tunnel")
  - Verbosidade graduada `-v`/`-vv`/`-vvv` com escopo na crate (G2/G14), e o `RUST_LOG` do ambiente é ignorado
- Gate 17: documentos da linha de produto na versão do Cargo (DOC-003), então todo documento da linha de produto declara 0.5.7
  - `llms.txt`, `llms.pt-BR.txt`, `llms-full.txt`
  - `README.md`, `README.pt-BR.md`
  - `INTEGRATIONS.md`, `INTEGRATIONS.pt-BR.md`
  - `docs/AGENTS.md`, `docs/AGENTS.pt-BR.md`
  - `docs/HOW_TO_USE.md`, `docs/HOW_TO_USE.pt-BR.md`
  - `docs/COOKBOOK.md`, `docs/COOKBOOK.pt-BR.md`
  - `docs/MIGRATION.md`, `docs/MIGRATION.pt-BR.md`
  - `docs/TESTING.md`, `docs/TESTING.pt-BR.md`
  - `docs/CROSS_PLATFORM.md`, `docs/CROSS_PLATFORM.pt-BR.md`
  - `docs/schemas/README.md`
  - `docs/RELEASE_CHECKLIST.md`, `docs/RELEASE_CHECKLIST.pt-BR.md`
- Gate 18: senha vazia em JSON é null (JSON-001)
  - Runtime: `ssh-cli vps show --json` e `ssh-cli vps list --json` em host só-chave emitem `"password": null` (não a string da máscara), e senha não vazia permanece mascarada
  - Schema: `docs/schemas/vps-show.schema.json` (e list via `$ref`) declara `password` como `string` ou `null`
- Gate 19: prazo do health-check (CLI-004), em que `ssh-cli health-check --timeout <ms>` é aceito pelo clap, segue as opções do exec e é coberto por gaps_v039
- Gate 20: âncoras do CHANGELOG (CHG-001)
  - `CHANGELOG.md` tem a seção `## [0.5.7]` e as âncoras de compare/rodapé para 0.5.7
  - As âncoras anteriores 0.5.6 / 0.5.5 / 0.5.4 / 0.5.3 / 0.5.2 / 0.4.x / 0.3.9 ficam conforme necessário
- Gate 21: ensaio do pacote com `cargo package --allow-dirty --list` funciona, e nunca publica sozinho
  - A listagem não tem arquivo `*.sh`, nem arquivo chamado `json`, nem `__pycache__`, nem `*.snap.new`
- Gate 22: DOC-004 / honestidade do SCP (0.4.0+), em que os documentos da linha de produto dizem:
  - SCP só para arquivos regulares (sem diretórios / sem `-r`)
  - Árvores via `sftp --recursive`
  - a 0.3.9 do crates.io anunciava SCP, mas o protocolo estava quebrado
  - Não prometa SCP funcional na 0.3.9
  - `docs/schemas/scp-transfer.schema.json` existe e está indexado (`docs/schemas/README.md`, `llms-full.txt`)
  - sufixo do arquivo parcial de download `.ssh-cli.partial`
  - `ssh-cli tunnel --json` / `tunnel_listening` e/ou o JSON do scp para agentes em README/INTEGRATIONS/AGENTS
  - as skills `skills/ssh-cli-en` e `skills/ssh-cli-pt` ensinam scp-transfer, tunnel_listening, somente arquivos, o arquivo parcial, 32 KiB e a matriz de timeout (DOC-004d)
  - a tabela de versões suportadas do SECURITY marca 0.5.x como linha atual (não 0.3.x)
  - `cargo test --locked --test gaps_v040_integration` + `gaps_v041_integration` verde
- Gate 23: DOC-041 / honestidade AUD-POST (0.4.x histórico), em que os documentos da linha de produto e dos agentes dizem:
  - um `ssh-cli vps export` com segredos ocultos nunca mostra nem espera `sshcli-enc:` em segredos vazios
  - o prazo do tunnel que vence depois do bind sai com exit 0 após `tunnel_listening` (sucesso de uma execução única, não 74)
  - as mesmas flags de autenticação em `ssh-cli tunnel` e `ssh-cli health-check` (`--password-stdin`, troca de chave e passphrase quando se aplica)
  - o schema `scp-transfer` exige `event: "scp-transfer"`
  - `cargo test --locked --test gaps_v041_integration` verde
- Gate 24: DOC-051 / honestidade 0.5.2 (histórico), em que os documentos da linha de produto dizem:
  - o corpo de `ssh-cli vps export` segue o formato resolvido: JSON `event: "vps-export"` em qualquer stdout que não seja TTY
  - TOML somente com `--output-format text`
  - leitura dupla do schema v3 (grava em inglês e lê os nomes antigos em português)
  - schemas de segredos `secrets-init.schema.json` / `secrets-reencrypt.schema.json` indexados
  - `--bind` do tunnel com padrão `127.0.0.1`
  - exit 77 para falha de autenticação
  - exit 65 para `TomlDe` / import ruim
  - flags de segredos `--allow-plaintext-secrets`, `--secrets-key-file`, `--use-keyring` preferidas às variáveis de ambiente
  - Quando o stdout não é um terminal, `--include-secrets` exige `-o` ou `--i-understand-secrets-on-stdout`, e em um terminal ele imprime os segredos na tela. Um corpo JSON leva as senhas em texto claro, mesmo com `-o x.toml`, e só o TOML de `--output-format text` as mantém cifradas quando o cadastro está cifrado
  - `cargo test --locked --test gaps_v042_integration` + `gaps_v051_integration` verde
- Gate 25: DOC-053 / honestidade 0.5.3, em que os documentos da linha de produto dizem:
  - integridade do upload por SFTP corrigida (G1)
  - Prefira 0.5.3+
  - Verifique com `sha256` no destino
  - SETSTAT com atime e mtime (G3), set_metadata que falha fechado (G4), máscara de permissões (G12)
  - verbosidade graduada `-v`/`-vv`/`-vvv` com escopo na crate (G2/G14)
  - `RUST_LOG` ignorado
  - quantidade de itens preservada no cancelamento de um lote (G5/G17)
  - `ssh-cli exec --json` com um único objeto (G8)
  - `sync_data` no SCP (G9)
  - E2E E17/E18 de checksum e árvore por SFTP (G7)
  - sem testes circulares sobre o registro de auditoria (G13/G15)
  - registro de auditoria ignorado pelo git
  - `cargo fmt --check` verde (G10)
  - `cargo test --locked --test gaps_v057_sftp` + `gaps_v058_e2e_residual` verde
  - árvore completa de comandos da CLI documentada em HOW_TO_USE + AGENTS + COOKBOOK (incluindo `ssh-cli locale show`, `ssh-cli locale set` e `ssh-cli locale clear` + `tls mtls/*` / `tls acme/*` completos)
  - G6 `serial_test` / isolamento determinístico da suíte residual
  - G11 linha de base verde (`cargo test --locked --all-features --no-fail-fast` + suítes residuais)
  - G16 identificadores do SCP em inglês (formato de rede, schema e documentos usam nomes em inglês)
  - G18 `set_permissions` que falha fechado no download por SFTP
  - G19 constante nomeada `SFTP_PERM_MASK` (`0o7777`, saída/upload) e `SFTP_PERM_MASK_UNTRUSTED` (`0o0777`, entrada/download, A3)
  - descoberta `ssh-cli commands` documentada (superfície de inventário para agentes)
  - os documentos da linha de produto listam `locale` + a árvore `tls` completa (mtls + acme account/issue/complete/status/list)
- Gate 26: DOC-054 / honestidade 0.5.4, em que os documentos da linha de produto dizem:
  - os quatro modos de `ssh-cli tunnel`: encaminhamento local padrão, `--reverse` (G-TUN-R01), `--socks5` (G-TUN-R02), `--remote-socket <PATH>` (G-TUN-R03)
  - As três flags são mutuamente exclusivas
  - o rótulo JSON `mode` é um de `local` / `reverse` / `socks5` / `streamlocal`
  - `--reverse` com `REMOTE_PORT 0` deixa o servidor alocar e informar a porta
  - Um encaminhamento local não aceita 0
  - `--socks5` e `--remote-socket` omitem `REMOTE_HOST`/`REMOTE_PORT` (passá-los é exit 64)
  - `--remote-socket` exige caminho absoluto
  - um `--bind` roteável exige `--i-accept-network-exposure` (G-TUN-R13), inclusive no encaminhamento local e não só em `--reverse`
  - sob `--reverse` a trava cobre o bind do servidor (o posicional `<remote_host>`), que é comparado como texto e não lido como IP (um erro de digitação dá exit 64, não exit 2)
  - O próprio `--bind` é aceito e descartado em silêncio
  - evento `tunnel_closed` com `reason`, `forwards_served`, `forwards_failed` (desde a 0.5.7), `capacity_waits` separa os finais: `deadline` sai 0, `signal` sai 129, 130 ou 143, e `accept_error` e `session_closed` saem 74
  - redução de payload aplicada antes da serialização: `--select`, `--filter`, `--limit`, `--sort`, `--dedupe-by`, `--count-only`, `--truncate-content`, `--max-output-bytes`
  - `--dry-run` é honrado por `ssh-cli vps remove`, `ssh-cli vps import`, `ssh-cli vps edit`, `ssh-cli vps rename`, `ssh-cli sftp rm`, `ssh-cli sftp rmdir`, `ssh-cli secrets init`, `ssh-cli secrets reencrypt` e somente por esses
  - Nos demais é exit 64
  - seletor de frota `--tags` só em `ssh-cli exec` / `ssh-cli sudo-exec` / `ssh-cli su-exec`, mutuamente exclusivo com `--all` e `--hosts`
  - BREAKING: falha parcial multi-host sai com exit 1 (era 65, G-ERR-R02)
  - A1 aplica o teto de log de 512 caracteres do banner, que já existia, em fronteira de caractere (remove um abort disparável remotamente sob `panic = "abort"`)
  - A2 cria chaves ACME/mTLS em `0600`
  - A3 mascara os modos de entrada com `SFTP_PERM_MASK_UNTRUSTED`
  - `cargo test --locked --test docs_conformance` verde (incluindo os gates da superfície 0.5.4, do seletor de frota e da máscara direcional)
- Gate 27: DOC-056 / honestidade 0.5.6, em que os documentos da linha de produto dizem:
  - `ssh-cli vps rename <NAME> <NEW_NAME>` e `ssh-cli vps edit <NAME> --name <NEW_NAME>` existem, mantêm toda credencial legível sob o nome novo e nunca pedem para digitar um segredo de novo
  - o desvio export/edit/import é obsoleto: o export oculta os segredos e não levava `use_agent`/`agent_socket`, então um host autenticado por agente voltava sem autenticação
  - nove flags de limpeza: `--clear-tags`, `--clear-sudo-password`, `--clear-su-password`, `--no-tls-sni`, `--no-tls-client-cert`, `--no-tls-client-key`, `--no-tls-ca` (desde a 0.5.7), `--no-key` (caminho da chave mais passphrase), `--no-agent-socket`, cada uma conflitando com a flag de valor do próprio campo
  - `ssh-cli vps edit <NAME> --name <NEW_NAME>` e `ssh-cli vps rename` emitem `vps-renamed` (`name`, `previous_name`, `active_rewritten`, `updated`, `target_resolved`, `target_source`)
  - `vps-edited` é emitido só quando nada foi renomeado e não traz `previous_name`
  - Os dois publicam `target_resolved`/`target_source` só depois da busca
  - `updated` está sempre presente: campos cujo valor guardado mudou, na ordem de aplicação, cada um no máximo uma vez, tirados de 20 nomes de campo
  - Vazio quando todo valor pedido já coincidia ou quando a invocação só renomeou o host
  - Uma invocação sem flag de campo, rename ou limpeza sai 64
  - uma edição que não muda nada sai 0 com `vps-edited` e `updated: []` e não regrava o `config.toml`
  - `ssh-cli vps rename` não é idempotente (repetir depois de sucesso sai 66, e `ssh-cli vps show <NEW_NAME>` confirma)
  - `ssh-cli vps edit` troca o método de auth: `--key` limpa a senha e o agente, `--password` e `--password-stdin` limpam a chave, a passphrase dela e o agente, `--use-agent` limpa a senha e a chave, e `updated` lista o que foi limpo
  - uma `--key` diferente descarta a passphrase antiga, `--agent-socket` sozinho implica `--use-agent`, e passphrase sem chave sai 64
  - duas flags de auth primária no mesmo `vps edit` saem 2 no parse
  - nomes de host são estritos: ASCII `[A-Za-z0-9._-]`, começando por alfanumérico, de 1 a 255 bytes, em `ssh-cli vps add`, `ssh-cli vps rename`, `ssh-cli vps edit --name` e `ssh-cli vps import`, enquanto nomes antigos ainda carregam
  - `ssh-cli vps import` lista todos os nomes ruins de uma vez com exit 64 e não grava nada, também sob `--dry-run`
  - buscas que viram alvo (`ssh-cli exec`, `ssh-cli health-check`, `--hosts`, `ssh-cli connect`) recusam caracteres de controle e bidi com exit 64, e `ssh-cli tls mtls import --name` faz o mesmo sem criar diretório
  - o modo texto escapa caracteres de controle e bidi como `\u{1b}` (inclusive nomes remotos de `ssh-cli sftp ls` e `ssh-cli sftp stat`), enquanto o JSON e a saída remota do `ssh-cli exec` não são escapados assim
  - o diretório de config nasce `0700`, um diretório existente fora do padrão nunca recebe chmod, e o `ssh-cli doctor --json` reporta `local.config_dir_permissions`, `local.config_dir_exposed` e `local.invalid_host_names`
  - `--config-dir something.toml` faz da pasta pai o diretório de config, e `ssh-cli vps export -o new/deep/e.json` cria as pastas que faltam `0700`
  - duas tabelas de config que normalizam para o mesmo nome saem 65 com `config has two hosts named ...`
  - os planos de `--dry-run` de `ssh-cli vps edit`, `ssh-cli vps rename` e `ssh-cli vps remove` ecoam `target_resolved`, `target_source`, `host_resolved` e `host_source`
  - os nove `scripts/*.sh` agora são `scripts/*.py` (Python 3.9+, só stdlib, Windows `py -3 scripts/<name>.py`) com flags no lugar de variáveis de ambiente
  - `SshCliError::Unavailable` carrega `UnavailableService`, `paths::validate_and_normalize` devolve `String`, e `Money`, `Brl`, `Usd`, `Currency` e `rust_decimal` saíram (QUEBRA só para quem usa a biblioteca, e o texto no formato de rede não muda)
  - `--dry-run` cobre as oito operações, e `--lock-wait-ms` limita o lock do config em exit 69 `unavailable` em vez de pendurar indefinidamente
  - `ssh-cli commands --json` publica todo argumento com `id`, `long`, `short`, `value_name`, `required`, `repeatable`, `takes_value` e `hidden`
  - o `ssh-cli --help` tem uma seção `Exit status:` (0, 1, 2, 64, 65, 66, 69, 70, 73, 74, 77, 129, 130, 141 e 143), e as 48 folhas de comando mostram `Examples:` no `--help` enquanto o `-h` continua curto
  - as duas skills ensinam as 48 folhas de comando, `ssh-cli vps rename`, a troca de auth, o passo SANITIZE, a regra do `sudo` cru, a regra do TOFU e a forma persistente do `--disable-sudo`, dentro do orçamento de 7000 palavras
  - a versão mínima suportada de Rust (MSRV) é 1.89 porque o `russh` 0.67 a declara, e toda máquina de build precisa de compilador C para o `aws-lc-sys`
  - o `secrets init --keyring` grava no cofre do SO pela `keyring` 4.2.0 com a feature `v1`, sai 69 quando nenhum cofre responde, é escopado por diretório de config, e sai 64 em vez de cunhar uma segunda chave primária num perfil que já tem uma
  - o `--use-keyring` global chega ao `secrets init`, e a chave primária resolve `--secrets-key-file`, depois o keyring com `--use-keyring`, depois o `secrets.key` do XDG, depois a entrada do keyring de um `secrets init --keyring` anterior
  - `--select` e `--truncate-content` reduzem um registro único, as flags de coleção `--filter`, `--limit`, `--sort`, `--dedupe-by`, `--count-only` e `--max-output-bytes` são nomeadas em `agent_shape.ignored` ali, e um array nu reduzido escreve uma linha `agent-shape` em stderr que o `--quiet` suprime
  - os itens de `ssh-cli vps list --select` satisfazem o `vps-list.schema.json`, o `ssh-cli vps list` em texto dimensiona cada coluna pela célula mais larga e mostra `(not set)` na senha de host só com chave, e o `ssh-cli vps show` em texto alinha todos os rótulos
  - `ssh-cli vps import --file` com arquivo ausente sai 66 `file_not_found` como erro permanente, e um `ssh-cli tunnel` parado por SIGHUP, SIGINT ou SIGTERM sai 129, 130 ou 143 com `reason: "signal"`
  - só `SSH_CLI_SECRETS_KEY` e `SSH_CLI_SECRETS_KEY_FILE` são recusadas, e o `--disable-sudo` global posto antes de `ssh-cli vps add` ou `ssh-cli vps edit` grava `disable_sudo` no registro
  - `cargo test --locked --test gaps_v071_vps_edit_rename` e `cargo test --locked --test docs_conformance` verdes
- Gate 27b: DOC-057 / honestidade 0.5.7, em que os documentos da linha de produto dizem:
  - o `ssh-cli exec` envia o comando como foi escrito e quem roda é o shell de login do usuário remoto, sem `sh -c` em volta
  - timeout, Ctrl+C e SIGTERM encerram o processo remoto com TERM, uma espera de até 2 segundos, KILL, outra espera de até 2 segundos e um último KILL com mais 2 segundos, então o processo de fora dá `--timeout` × (1 + número de comandos) + 6 segundos
  - em servidor que se identifica como OpenSSH em Unix, a CLI lista os processos só com o `ps`, escolhe pelo parentesco dentro da mesma conexão, envia o sinal pelo número e confere que nenhum sobrou
  - o `ssh-cli sudo-exec` e o `ssh-cli su-exec` encerram o processo remoto com o mesmo `sudo` ou `su`, enviam a senha só pelo stdin do canal e tentam uma senha errada uma vez só por comando, a menos que um programa auxiliar do login vire root sem sessão própria ou o `ps` não mostre o usuário real, e o `sudo` ainda pode contá-la como duas falhas
  - um envio interrompido por `ssh-cli scp`, ou um por `ssh-cli sftp` sobre um arquivo existente, pode deixar metade do arquivo no servidor e o erro avisa isso, um arquivo novo passa por um nome temporário, e um download não terminado do `ssh-cli sftp` não deixa arquivo `.ssh-cli.partial`
  - dois envios para o mesmo arquivo remoto ao mesmo tempo podem se misturar, e a receita envia com outro nome e troca com `ssh-cli exec` e `mv -f`
  - `ssh-cli sftp rm`, `ssh-cli sftp rmdir`, `ssh-cli sftp mkdir` e `ssh-cli sftp rename` saem com `retryable: false` quando a resposta se perdeu
  - `kill -9`, uma rede morta, um segundo sinal ou, fora do Linux, o terminal fechado podem deixar um arquivo temporário, e o texto diz como apagá-lo
  - agentes decidem por `retryable`, nunca pelo exit 74, e cada host que falha em uma frota traz `error_code` e `retryable`
  - um comando que começou e foi cortado pelo prazo ou por um sinal sai sempre com `retryable: false`, mesmo com o fim confirmado, e o modo texto avisa no stderr quando é um erro em um host
  - `remote_refused`, `exit_status_missing`, `not_attempted`, `session_closed` e `skipped` estão explicados
  - `--password`, `--key` e `--use-agent` na linha de comando não caem para as credenciais salvas, e um segredo vazio ou duas flags `--*-stdin` saem 64
  - o `ssh-cli secrets init --force` nunca deixa o cadastro sem uma chave que o abre, e depois de uma interrupção a mesma chamada de novo termina a troca, desde que ninguém apague o `secrets.key.next`
  - uma chave primária que falta sai 69 quando o keyring do SO não respondeu e 65 quando ele respondeu que não tem a chave, e nenhuma segunda chave nasce
  - `--tls-ca` substitui as CAs públicas de um host, e `--no-tls-ca` volta a elas
  - os comandos `ssh-cli tls acme` que usam a rede obedecem ao `--timeout`, 120000 ms sem ele, e um único sinal os encerra
  - nomes finais iguais, nomes inválidos em uma árvore, destinos especiais e um import que perderia credenciais, configurações de TLS ou o `disable_sudo` saem 64
  - o prefixo `exec </dev/null; ` e a linha de comentário do `--description` em regras do `sudoers`, o limite de um arquivo de login do root que lê a entrada, o `log_input` e os dois limites de um comando forçado, um que grava a entrada e um que confere o começo do comando, estão escritos
  - o `ssh-cli sftp ls` segue a ordem do servidor
  - o texto já impresso é preservado em timeout, sessão perdida ou Ctrl+C, com `exit_code: null` em um host e no resultado do host em uma frota
  - um cancelamento tem `error_code` `cancelled` e o texto `operation cancelled by signal`
  - quando o fim não foi confirmado, `remote_process_may_be_running: true` aparece no envelope de erro, com `retryable: false`, e no item de cada host de uma frota
  - um comando remoto encerrado por sinal dá `exit_code` 128 mais o número do sinal, ou 255, e nunca um sucesso
  - `truncated_stdout` e `truncated_stderr` dizem que a saída pode estar incompleta, em um host e em cada host de uma frota
  - uma sessão que cai antes do código de saída é erro, em um host e em frota
  - uma frota para os passos de um host cujo passo zero sai com 127, e os outros hosts continuam
  - `stdout_base64` e `stderr_base64` só aparecem quando o texto perdeu bytes que não são UTF-8
  - em servidor Windows o `ssh-cli sudo-exec` e o `ssh-cli su-exec` saem com 64 antes de qualquer senha ser enviada, o `--description` não é enviado, o `ssh-cli scp` recusa caminhos inseguros, e a permissão informada é ignorada no download
  - os limites do aborto estão escritos: `sudo` dentro de um `exec` comum sem login root, e `setsid` em um `exec` comum, em que um processo que já perdeu o pai sobra sem o aviso
  - eles também cobrem um comando forçado que ignora o comando pedido, que a listagem executa de novo, servidor sem `ps`, um que não mostra nenhum processo do comando, Dropbear e um servidor OpenSSH que não lista os processos a tempo, em que `remote_process_may_be_running` é `true` a menos que o comando tenha terminado sozinho antes do primeiro sinal
  - Windows e macOS estão marcados NÃO VALIDADO, e nenhum texto diz que esta release foi executada em um deles de verdade
  - as funções removidas de `ssh_cli::ssh::packing`, os métodos do `chrono` removidos de `Rfc3339Utc` e os campos novos das structs são BREAKING para quem usa a biblioteca
  - `cargo test --locked --test docs_conformance` verde
- Gate 27c: conferências à mão das últimas mudanças da 0.5.7, no Linux, com um perfil de teste em um `--config-dir` próprio e um servidor de laboratório do mantenedor, porque nenhum arquivo de `tests/` e nenhum caso de E01–E21 as reproduz
  - Um ponto que ninguém conferiu é registrado como NÃO VALIDADO e nunca como feito
  - Comando cortado pelo prazo: o `ssh-cli exec <VPS> 'sleep 321' --timeout 3000 --json` sai com 74, `ssh_timeout` e `retryable: false`, e depois o `ssh-cli exec <VPS> 'ps -eo args'` não mostra nenhum `sleep 321`
  - Senha depois da marca: `ssh-cli sudo-exec <VPS> 'id -u'` imprime 0 com uma senha do `sudo` guardada, e a linha da marca não aparece no `stdout`
  - Comando forçado: atrás de um `ForceCommand` que ignora o comando pedido, a mesma chamada sai 74 com `remote_refused` ou `ssh_timeout`, e esse comando nunca recebe a senha
  - Cadastro atrás de um link: com o `config.toml` como um link seu, um `ssh-cli vps edit` que muda um campo mantém o link, grava no arquivo apontado e deixa um `config.toml.lock` nas duas pastas
  - Uma gravação por um link para um arquivo de outro usuário, ou para um que não pode ser gravado, sai 74 e não muda nada
  - Chave atrás de um link: o `ssh-cli secrets init --force` sai 64 quando o `secrets.key` é um link, e também quando o `config.toml` é um link e a pasta do arquivo verdadeiro tem outra `secrets.key`
  - Troca de chave cortada no meio: no perfil de teste, renomeie o `secrets.key` para `secrets.key.next`, e o `ssh-cli vps show <NAME>` ainda abre o cadastro
  - Depois o `ssh-cli secrets init --force` sai 0, o `secrets.key.next` some e o `ssh-cli vps show <NAME>` abre de novo. Em um perfil de verdade ninguém renomeia nem apaga esse arquivo
  - Arquivos de `/proc`: o `ssh-cli scp upload <VPS> /proc/version <REMOTE>` sai 64 e deixa o arquivo do servidor como estava, e o `ssh-cli sftp upload <VPS> /proc/version <REMOTE>` envia o conteúdo inteiro
  - Arquivos de `/sys`: o `ssh-cli sftp upload` de um que anuncia mais do que tem sai 74 com `retryable: false`
  - Log que cresce: o `ssh-cli sftp download` de um arquivo que outro processo continua escrevendo termina sozinho, com o tamanho que o arquivo tinha no começo
  - Abertura do `sftp`: com um servidor cujo programa de `sftp` nunca responde, o `ssh-cli sftp ls <VPS> /tmp --timeout 3000` termina em `ssh_timeout` quando esses 3 segundos vencem, e não mais depois de um limite fixo de 10 segundos
  - Erro da frota: o `ssh-cli --lang pt-BR --output-format text exec --hosts <A>,<B> true` com um host fora do ar mostra o erro dele em português, e com `--output-format json` o `error` continua em inglês
  - Import: um arquivo feito sem `--include-secrets` sobre um host que tem uma senha guardada sai 64 e não importa nada, e um arquivo com outra forma de login troca a credencial desse host
- Gate 27d: todo comando responde ao `--help`, conferido com o binário de release e as 48 linhas da seção Lista de comandos para o help
  - Cada linha sai 0 e imprime `Usage:`, as opções do comando e um bloco `Examples:`
  - O `ssh-cli commands --json` publica os mesmos 48 comandos, e os inventários de `docs/AGENTS.pt-BR.md` e `docs/HOW_TO_USE.pt-BR.md` citam cada um
- Gate 27e: o que nunca foi validado está escrito como NÃO VALIDADO no texto da release
  - Windows e macOS, porque nenhum comando desta release rodou em um deles de verdade
  - O Let's Encrypt real, porque nenhum comando desta release rodou contra ele
  - `sudo-rs`, BusyBox, o `su` do shadow, csh, fish, agenix, sops-nix, KWallet, KeePassXC e uma placa de rede física


## Como verificar os resíduos rápido

```bash
cargo test --locked --test gaps_v038_integration
cargo test --locked --test gaps_v039_integration
cargo test --locked --test gaps_v040_integration
cargo test --locked --test gaps_v041_integration
cargo test --locked --test gaps_v042_integration
cargo test --locked --test gaps_v051_integration
cargo test --locked --test gaps_v057_sftp
cargo test --locked --test gaps_v058_e2e_residual
cargo test --locked --test gaps_v064_gate_runner
cargo test --locked --test gaps_v065_exec_target_designation
cargo test --locked --test gaps_v066_transfer_target_designation
cargo test --locked --test gaps_v067_packaging_reach
cargo test --locked --test gaps_v068_source_language
cargo test --locked --test gaps_v069_markdown_tables
cargo test --locked --test gaps_v070_doc_reference_reach
cargo test --locked --test gaps_v071_vps_edit_rename
cargo test --locked --test gaps_v072_edit_truthfulness
cargo test --locked --test gaps_v072_import_roundtrip
cargo test --locked --test gaps_v072_lock_contention
cargo test --locked --test gaps_v072_schema_conformance
cargo test --locked --test gaps_v072_storage_hardening
cargo test --locked --test gaps_v073_vps_auth_switch
cargo test --locked --test gaps_v074_flag_reach
cargo test --locked --test gaps_v075_markdown_format_gate
cargo test --locked --test gaps_v073_host_name_charset
cargo test --locked --test gaps_v073_terminal_escape
cargo test --locked --test gaps_v073_config_dir_mode
cargo test --locked --test docs_conformance
cargo fmt --check
cargo deny check
python3 scripts/check_en_identifiers.py
python3 scripts/check_markdown_format.py
python3 scripts/verify_install_resolve.py
ssh-cli --version
rg -n -F '/gaps.md' .gitignore   # must find the rule (exit 0)
```

- LOG-001: tunnel com `--output-format json` falha sem conectar
- O stderr tem o envelope JSON e nenhum texto INFO
- JSON-001: o JSON do show de um host só com chave contém `"password": null`
- O arquivo de schema aceita null no tipo de password
- CLI-004: `ssh-cli health-check --timeout 50` não é "unexpected argument"
- DOC-003: os arquivos da linha de produto (incluindo este par de checklists) contêm `0.5.7`
- DOC-004: README/INTEGRATIONS/AGENTS/HOW_TO_USE/COOKBOOK/MIGRATION citam SCP só de arquivos e o aviso do protocolo quebrado na 0.3.9
- Schema scp-transfer presente
- DOC-004d: `skills/ssh-cli-en` e `skills/ssh-cli-pt` ensinam scp-transfer, tunnel_listening, somente arquivos, o arquivo parcial, o envio em blocos de 32 KiB e a matriz de timeout
- As avaliações das skills cobrem a superfície
- DOC-041: o export com segredos ocultos não traz `sshcli-enc:` em segredos vazios
- O prazo do tunnel que vence depois do bind sai 0 após `tunnel_listening`
- As mesmas flags de autenticação em tunnel e health documentadas
- O schema scp-transfer exige `event`
- Gaps_v041 verde
- DOC-051: segredos ocultos no export
- O formato segue o --output-format
- Schema v3
- Schemas de segredos
- `--bind` no loopback
- Exit 77
- Flags de segredos
- Include-secrets
- Gaps_v042 + gaps_v051 verdes
- DOC-053 / 0.5.3: integridade do SFTP G1
- Verbosidade G2/G14
- E17/E18
- Registro de auditoria local ignorado pelo git
- `cargo fmt --check`
- Gaps_v057 verde
- Árvore completa da CLI (locale + tls mtls/acme) em HOW_TO_USE/AGENTS/COOKBOOK
- G6 serial_test
- G11 linha de base
- G16 identificadores do SCP em inglês
- G18 set_permissions
- G19 `SFTP_PERM_MASK`
- Descoberta `ssh-cli commands`
- DENY-002: `deny.toml` tem `yanked = "deny"`, uma lista `ignore` só com as três exceções do `zbus` 5, e a política multiple-versions documentada
- CHG-001 / REL: seção `## [0.5.7]` no CHANGELOG + tag local `v0.5.7` sem push não autorizado
- TEST-004 / SCP: gaps_v040 cobre o formato de rede, o schema, o caminho do arquivo parcial, a preservação de modo e hora e o script e2e E10–E14
- AUD-POST / gaps_v041: suíte residual EXP-001, TUN-002, CLI-005/006, IO-009, REL-006 verde
- 0.5.2 / gaps_v051: ida e volta do export com segredos ocultos, JSON `vps-export`, leitura dupla, evento secrets-init, trava do include-secrets, CRUD `vps-added`, comando vazio, import com exit 65
- G-E2E / gaps_v058: `ssh-cli schema` e `ssh-cli doctor` na raiz, um único `vps-added` + `secrets_key_auto_created`, `--use-agent`, `RUST_LOG` do ambiente ignorado, ACME com exit 64
- 0.5.6 / `gaps_v071_vps_edit_rename`, `gaps_v072_edit_truthfulness`, `gaps_v072_import_roundtrip`, `gaps_v072_lock_contention`, `gaps_v072_schema_conformance`, `gaps_v072_storage_hardening`, `gaps_v073_config_dir_mode`, `gaps_v073_host_name_charset`, `gaps_v073_terminal_escape` e `gaps_v073_vps_auth_switch`: rename, troca de auth, nomes estritos, escape de terminal, modo do diretório de config, conformidade de schema
- G10: `cargo fmt --check` verde
- Identificadores em inglês: `scripts/check_en_identifiers.py` sai 0
- Formatação Markdown: `scripts/check_markdown_format.py` sai 0, fechando o que os Gaps 25 e 37 nomeavam como critério de aceitação


## Lista de comandos para o help
- O Gate 27d roda estas 48 linhas, uma por comando, com o binário de release em primeiro lugar no PATH

```bash
ssh-cli vps add --help
ssh-cli vps list --help
ssh-cli vps remove --help
ssh-cli vps rename --help
ssh-cli vps edit --help
ssh-cli vps show --help
ssh-cli vps path --help
ssh-cli vps doctor --help
ssh-cli vps export --help
ssh-cli vps import --help
ssh-cli connect --help
ssh-cli exec --help
ssh-cli sudo-exec --help
ssh-cli su-exec --help
ssh-cli scp upload --help
ssh-cli scp download --help
ssh-cli sftp upload --help
ssh-cli sftp download --help
ssh-cli sftp ls --help
ssh-cli sftp mkdir --help
ssh-cli sftp rmdir --help
ssh-cli sftp rm --help
ssh-cli sftp stat --help
ssh-cli sftp rename --help
ssh-cli tunnel --help
ssh-cli health-check --help
ssh-cli secrets status --help
ssh-cli secrets init --help
ssh-cli secrets reencrypt --help
ssh-cli completions --help
ssh-cli commands --help
ssh-cli schema --help
ssh-cli doctor --help
ssh-cli locale show --help
ssh-cli locale set --help
ssh-cli locale clear --help
ssh-cli tls provider --help
ssh-cli tls paths --help
ssh-cli tls mtls list --help
ssh-cli tls mtls import --help
ssh-cli tls mtls show --help
ssh-cli tls mtls remove --help
ssh-cli tls acme account create --help
ssh-cli tls acme account show --help
ssh-cli tls acme issue --help
ssh-cli tls acme complete --help
ssh-cli tls acme status --help
ssh-cli tls acme list --help
```

- O [TESTING.pt-BR.md](TESTING.pt-BR.md) diz, comando por comando, que teste ou caso com SSH real o roda além do `--help`


## Inventário de suítes
- O Gate 6 roda a lib e estes 50 arquivos de `tests/`, um nome por linha para que nenhuma faixa fique elidida

```text
docs_conformance
e2e_cli
gaps_v035_integration
gaps_v037_integration
gaps_v038_integration
gaps_v039_integration
gaps_v040_integration
gaps_v041_integration
gaps_v042_integration
gaps_v051_integration
gaps_v053_domain_types
gaps_v054_error_handling
gaps_v055_unsafe_ffi
gaps_v057_sftp
gaps_v058_e2e_residual
gaps_v059_agent_native
gaps_v060_tunnel_modes
gaps_v061_error_taxonomy
gaps_v061_scp_durability
gaps_v062_component_budget
gaps_v062_i18n_reachability
gaps_v063_e2e_harness
gaps_v063_locale_features
gaps_v063_secret_stdin
gaps_v064_gate_runner
gaps_v065_exec_target_designation
gaps_v066_transfer_target_designation
gaps_v067_packaging_reach
gaps_v068_source_language
gaps_v069_markdown_tables
gaps_v070_doc_reference_reach
gaps_v071_vps_edit_rename
gaps_v072_edit_truthfulness
gaps_v072_import_roundtrip
gaps_v072_lock_contention
gaps_v072_schema_conformance
gaps_v072_storage_hardening
gaps_v073_config_dir_mode
gaps_v073_host_name_charset
gaps_v073_terminal_escape
gaps_v073_vps_auth_switch
gaps_v074_flag_reach
gaps_v075_markdown_format_gate
i18n_integration
proptest_tests
scp_integration
snapshot_tests
storage_integration
test_quality
tunnel_integration
```


## Política
- PROIBIDO: declarar o inventário Fechado enquanto qualquer gap continuar Aberto
- PROIBIDO: exceção eterna de RUSTSEC / CVE sem acompanhamento fechado na mesma release
- PROIBIDO: `git push` ou publicação no crates.io sem autorização explícita do mantenedor
- PROIBIDO: gravar em log ou colar segredos reais no inventário, nas notas do checklist ou nos logs dos gates
- PROIBIDO: publicar o registro de auditoria ou afirmar seu texto FIXED em testes de produto (G13/G15)
- OBRIGATÓRIO: gravações de várias linhas no inventário ou no CHANGELOG usam atomwrite (ou escrita atômica equivalente)
- OBRIGATÓRIO: Status Resolvido só com código + prova (um teste, um caso com SSH real ou uma conferência do Gate 27c) + nota de versão (evidência do efeito no destino, não o texto FIXED do inventário)


## G-22: Distribuição, SBOM, multi-arch (processo)
- A identidade do produto permanece CLI one-shot (crates.io + tag local)
- Binários para várias arquiteturas e SBOM assinado são gates do processo de release, não recursos do programa
- Os scripts ficam em `scripts/` e nunca fazem push nem publicam

### 28. Binários multi-arch de release (G-22)
- Alvos do `scripts/dist_multiarch.py`:
  - `x86_64-unknown-linux-musl`
  - `aarch64-unknown-linux-musl`
  - `aarch64-unknown-linux-gnu`
- Ferramentas: linker e sysroot locais para cada alvo, sem motor de contêiner
- Matriz de build (local, sem push):

```bash
python3 scripts/dist_multiarch.py
# or a single target:
python3 scripts/dist_multiarch.py --targets x86_64-unknown-linux-musl
```

- Artefatos: `target/dist/ssh-cli-<triple>` com um arquivo `.sha256` ao lado de cada um
- `--targets` aceita lista separada por espaço ou vírgula, `--jobs` limita os builds em paralelo (padrão 2) e `--timeout-secs` limita cada alvo (padrão 3600, `0` para sem limite)
- O stdout traz uma linha por alvo separada por tabs com o alvo, `ok` ou `fail` e o caminho do artefato, e o exit é 0 quando todo alvo compilou, 1 caso contrário e 2 em erro de uso
- Sem `cross` no PATH o script roda `cargo build --release --locked --target <triple>`, e esse é o caminho suportado, porque o `cross` exigiria um motor de contêiner
- Um alvo sem linker e sysroot locais é registrado como NÃO VALIDADO e não bloqueia a release
- PROIBIDO: anexar builds de debug, com símbolos, como “release” sem documentar

### 29. Geração de SBOM (G-22)

```bash
# Preferred: CycloneDX JSON
cargo install cargo-cyclonedx
python3 scripts/generate_sbom.py
# → target/sbom/ssh-cli.cdx.json (or path argument)
```

- Alternativa sem cargo-cyclonedx: o script grava o inventário `cargo tree` num arquivo `.tree.txt` com o nome do caminho de saída e avisa que não é um SBOM CycloneDX
- Assinatura (mantenedor, offline):

```bash
# Example with a local cosign key or with gpg: choose one standard
# cosign sign-blob --key <path-to-cosign.key> --bundle target/sbom/ssh-cli.cdx.json.bundle target/sbom/ssh-cli.cdx.json
# gpg --detach-sign --armor target/sbom/ssh-cli.cdx.json
```

- Anexar SBOM + assinatura + binários multi-arch à página de release da tag `vX.Y.Z` somente após autorização explícita do mantenedor (mesma regra de `git push`)
- A publicação no crates.io permanece separada (`cargo publish`)
- SBOM é evidência de release, não arquivo do crate

### 30. Critérios de aceite G-22 (fechar inventário)
- [ ] `python3 scripts/dist_multiarch.py` produz pelo menos o artefato musl x86_64 + sha256 (ou NÃO VALIDADO quando faltam linker e sysroot locais)
- [ ] `python3 scripts/generate_sbom.py` produz CycloneDX JSON ou o inventário alternativo documentado
- [ ] `python3 scripts/release_attest.py` imprime o checklist de atestado e sai 0, e `--require-cosign` sai 1 quando o `cosign` não está no PATH
- [ ] As notas de release (quando autorizadas) listam os alvos dos binários + o caminho do SBOM
- [ ] Nenhum script faz push nem publica sozinho


## Referência
- Registro de auditoria: inventário somente local do mantenedor (ignorado pelo git / excluído do cargo, não publicado)
- [../Cross.toml](../Cross.toml): imagens de alvo cross-rs, que nenhum gate exige
- [../scripts/dist_multiarch.py](../scripts/dist_multiarch.py): build multi-arch
- [../scripts/generate_sbom.py](../scripts/generate_sbom.py): SBOM / inventário
- [../deny.toml](../deny.toml): política da cadeia de suprimentos
- [../scripts/check_all_gates.py](../scripts/check_all_gates.py): executor da bateria obrigatória de gates (os catorze gates, uma invocação)
- [../scripts/check_cross_targets.py](../scripts/check_cross_targets.py): gate opcional de checagem de tipos de Windows e macOS
- [../scripts/check_advisory_freshness.py](../scripts/check_advisory_freshness.py): gate de frescor do banco de advisories
- [../scripts/check_advisory_hits.py](../scripts/check_advisory_hits.py): gate de advisories que atingem o `Cargo.lock`
- [../scripts/e2e_real_ssh.py](../scripts/e2e_real_ssh.py): matriz E01–E21 com SSH real
- [../scripts/release_attest.py](../scripts/release_attest.py): checklist de atestado da release
- [../scripts/verify_install_resolve.py](../scripts/verify_install_resolve.py): gate que resolve de novo as dependências da instalação
- [../scripts/check_en_identifiers.py](../scripts/check_en_identifiers.py): gate residual de identificadores em inglês
- [../scripts/check_markdown_format.py](../scripts/check_markdown_format.py): gate de formatação do Markdown publicado
- [../tests/gaps_v039_integration.rs](../tests/gaps_v039_integration.rs): gates residuais LOG/JSON/CLI/DOC/DENY/CHG
- [../tests/gaps_v040_integration.rs](../tests/gaps_v040_integration.rs): gates residuais SCP/IO/DOC-004/REL-004
- [../tests/gaps_v041_integration.rs](../tests/gaps_v041_integration.rs): gates residuais EXP-001/TUN-002/CLI-005/006/IO-009/REL-006 (DOC-041)
- [../tests/gaps_v042_integration.rs](../tests/gaps_v042_integration.rs): gates residuais AUD-E2E (TUN-003, IO-010, ENV-001, SCP-024, …)
- [../tests/gaps_v051_integration.rs](../tests/gaps_v051_integration.rs): gates residuais 0.5.2 export/schema v3/secrets
- [../tests/gaps_v057_sftp.rs](../tests/gaps_v057_sftp.rs): gates residuais G-SFTP
- [../tests/gaps_v058_e2e_residual.rs](../tests/gaps_v058_e2e_residual.rs): gates residuais G-E2E (schema e doctor na raiz, um único `vps-added`, `--use-agent`, ACME 64)
- [schemas/vps-show.schema.json](schemas/vps-show.schema.json): password `null` ou a string mascarada
- [schemas/scp-transfer.schema.json](schemas/scp-transfer.schema.json): JSON de sucesso SCP (só arquivos, exige `event`)
- [schemas/tunnel-listening.schema.json](schemas/tunnel-listening.schema.json): evento de bind do tunnel
- [schemas/vps-export.schema.json](schemas/vps-export.schema.json): só `ssh-cli vps export --json` (`event: "vps-export"`)
- [schemas/secrets-init.schema.json](schemas/secrets-init.schema.json): `ssh-cli secrets init --json`
- [schemas/secrets-reencrypt.schema.json](schemas/secrets-reencrypt.schema.json): `ssh-cli secrets reencrypt --json`
- [schemas/README.md](schemas/README.md): índice de schemas (linha de produto 0.5.7)


## Gate residual de docs G-E2E (v0.5.3)
- [ ] `RUST_LOG` do ambiente ignorado, documentado
- Só `-v`/`-vv`/`-vvv` controla a verbosidade (G2/G14)
- [ ] Um único JSON `vps-added` com o campo `secrets_key_auto_created` (família G8)
- [ ] `ssh-cli schema` e `ssh-cli doctor` na raiz documentados
- [ ] `ssh-cli vps add --use-agent` documentado
- [ ] ACME `invalidContact` → exit 64 permanente documentado
- [ ] Export com segredos ocultos limpa os segredos (`password` é string vazia, os outros são `null`) documentado
- [ ] E2E com perfil XDG próprio + SKIP offline documentado em TESTING
- [ ] E2E E17/E18 de checksum e árvore por SFTP documentado (G7)
- [ ] Integridade do SFTP G1 + preferir 0.5.3+ documentado
- [ ] Árvore completa de comandos da CLI (incluindo `locale` + `tls mtls` / `tls acme` completos) documentada em HOW_TO_USE + AGENTS + COOKBOOK
- [ ] Descoberta `ssh-cli commands` documentada
- [ ] G6 `serial_test` / suíte determinística
- [ ] G11 linha de base verde
- [ ] G16 identificadores do SCP em inglês
- [ ] G18 `set_permissions` que falha fechado no download por SFTP
- [ ] G19 constante nomeada `SFTP_PERM_MASK`
- [ ] Os documentos da linha de produto listam `locale` + árvore `tls` completa
- [ ] Registro de auditoria ignorado pelo git (`rg -n -F '/gaps.md' .gitignore` acha a regra)
- [ ] Sem testes circulares de texto FIXED (G13/G15)
- [ ] `cargo fmt --check` nos gates de publicação (G10)
- [ ] Suíte `tests/gaps_v057_sftp.rs` + `tests/gaps_v058_e2e_residual.rs` nos gates de publicação


## Matriz local de sistemas (G-E2E-18)
- Código de produto: `src/platform/{linux,macos,windows}.rs`, em que só o código de Linux é validado rodando scripts locais
- O código de macOS e Windows só tem a checagem de tipos do gate opcional `cross-targets` e não é executado
- Várias arquiteturas na máquina local: `scripts/dist_multiarch.py` quando as ferramentas locais dos alvos estiverem instaladas
- Windows e macOS: NÃO VALIDADO, e a release diz isso
- O Let's Encrypt real: NÃO VALIDADO, porque nenhum gate e nenhum teste fala com um servidor ACME
- Todo gate é um script local rodado à mão, sem nenhum serviço de nuvem no caminho


## Notas de release
### 0.5.7 — release de servidores Windows e aborto real
- O `ssh-cli exec` envia o comando como foi escrito, e um servidor Windows não recebe mais `sh -c`
- Timeout, Ctrl+C ou SIGTERM encerram o processo remoto, e `remote_process_may_be_running` avisa quando isso não foi confirmado
- `ssh-cli scp`, `ssh-cli sftp`, `--description` e elevação seguem regras próprias quando o servidor se identifica como OpenSSH para Windows
- Bytes que não são UTF-8 voltam em `stdout_base64` e `stderr_base64`
- Um comando que começou e foi cortado sai sempre com `retryable: false`, e `--tls-ca` confia em uma CA própria para um host
- A pilha SSH é o russh 0.67.1, e chaves RSA de 2048 bits ou mais funcionam em arquivo ou em agente
- O `ssh-cli sudo-exec` e o `ssh-cli su-exec` só enviam a senha depois de uma marca que o servidor imprime, então um comando forçado que ignora o comando pedido não a recebe
- Um `config.toml` que é um link seu continua link, e o `secrets.key.next` pode ser a única chave que abre o cadastro depois de uma troca cortada no meio, então nunca o apague
- O `ssh-cli scp upload` recusa um arquivo de `/proc`, o `ssh-cli sftp upload` o envia, e um `ssh-cli sftp download` de um log para no tamanho que ele tinha no começo
- O `--timeout` também limita a abertura de uma sessão `sftp`, e o erro de cada host de uma frota segue o idioma escolhido no modo texto
- BREAKING para quem usa a biblioteca: as funções de marca saíram de `ssh_cli::ssh::packing`, structs públicas ganharam campos, `run_tls_command` ganhou `timeout` e `acme_complete` ganhou `deadline`
- Windows, macOS e o Let's Encrypt real: NÃO VALIDADO, porque nenhum comando desta release rodou neles

### 0.5.6 — release de edição e rename
- `ssh-cli vps rename <NAME> <NEW_NAME>` e `ssh-cli vps edit <NAME> --name <NEW>` mudam o nome do host nativamente, com as credenciais intactas
- O registro sela cada segredo com contexto não vinculado, então o dado associado não carrega nome de host e o segredo continua legível sob o nome novo
- Cada gravação cifra de novo com nonce novo, o que é normal e nunca muda o texto claro
- Isso substitui o desvio export/edit/import, que descartava auth de agente em silêncio porque o export não carregava campo de agente
- Oito flags de limpeza removem o campo em vez de sobrescrevê-lo
- `--dry-run` cobre os dois verbos
- O lock do config espera `--lock-wait-ms` limitado e depois sai 69 em vez de pendurar
- `ssh-cli commands --json` publica todo argumento

### 0.5.5 — release de segurança de designação de alvo
- Corrige GAP-SSH-EXEC-ARGC-001: `ssh-cli exec`/`ssh-cli sudo-exec`/`ssh-cli su-exec` decidiam o host alvo pela contagem de posicionais
- Assim `ssh-cli exec <HOST> --step <CMD>` executava o nome do host como binário remoto no host que `ssh-cli connect` selecionara por último
- BREAKING: um único posicional agora é erro de uso
- Alcance o marcador ativo com a nova `--use-active <COMMAND>`
- O envelope de host único ganhou `target_resolved` e `target_source`, então use esses dois nos consumidores novos
- `host_resolved` e `host_source` são os aliases de leitura da 0.5.5
- O envelope também ganhou `active_fallback`, e o `ssh-cli doctor` passa a reportar `local.active_vps`

### 0.5.4 — release de segurança e agent-native
- Corrige DoS remoto pré-auth no banner SSH (A1)
- Impede que bits setuid enviados pelo servidor caiam no arquivo baixado (A3)
- Fecha a janela de leitura pública em chaves privadas ACME/mTLS (A2)
- Adiciona flags de redução de payload aplicadas antes da serialização: `--select`, `--filter`, `--limit`, `--sort`, `--dedupe-by`, `--count-only`, `--truncate-content`, `--max-output-bytes`
- BREAKING: falha parcial multi-host agora sai com exit 1 (era 65)
- BREAKING: `--bind` fora do loopback exige `--i-accept-network-exposure`
- Novo evento `tunnel_closed`
