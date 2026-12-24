# Contribuindo para ssh-cli


- Leia este documento em [Inglês (en)](CONTRIBUTING.md)


## Boas-vindas
- Obrigado por contribuir com código, documentos, testes ou relatos de bugs
- Cada melhoria fortalece o SSH one-shot em vários hosts para agentes de IA
- Este guia quer levar você do clone ao primeiro teste em menos de 10 minutos


## Início rápido
- Clone o repositório e entre na pasta raiz dele
- Valide uma árvore limpa com os comandos abaixo

```bash
timeout 3600 python3 scripts/check_all_gates.py
```

- Esse comando único roda a bateria inteira, com o gate opcional `cross-targets` também
- Os gates abaixo servem para repetir só um deles, o último é opcional, e os dois últimos limitam o próprio tempo com `--timeout-secs`
- Os scripts exigem Python 3.9+ e só a biblioteca padrão
- No Windows digite `py -3` onde este guia diz `python3`, e ajuste os limites de tempo com flags como `--timeout-secs`, nunca com variáveis de ambiente

```bash
timeout 120 cargo check --all-targets --locked
timeout 300 cargo test --locked --all-features --no-fail-fast
python3 scripts/verify_install_resolve.py
python3 scripts/check_cross_targets.py
```

### Bateria completa de gates (obrigatória antes de declarar uma rodada fechada)
- Rode `scripts/check_all_gates.py` antes de afirmar que qualquer gate está verde
- Ele roda os catorze gates em uma chamada e mostra todos os resultados, e treze são obrigatórios, todos menos o `cross-targets`
- Os catorze são `fmt`, `build-release`, `build-no-default`, `clippy`, `doc`, `test`, `exec-target`, `deny`, `cross-targets`, `advisory-freshness`, `advisory-hits`, `en-identifiers`, `markdown-format` e `install-resolve`
- O gate `test` roda `cargo test --locked --all-features --no-fail-fast`
- `--no-fail-fast` faz uma rodada vermelha mostrar todos os testes que falham em vez de parar no primeiro
- O `scripts/check_advisory_freshness.py` roda na bateria, dentro do `scripts/check_advisory_hits.py`, ou sozinho
- O motivo de ela existir é estrutural, não estético
- `cargo clippy` e `cargo test` param no primeiro alvo que não compila
- Por isso um único arquivo de teste quebrado esconde o estado de todo gate que vem depois dele
- Foi exatamente assim que o inventário local chegou a declarar 835 verdes com quatro gates vermelhos
- Use `--only ID[,ID...]` para um subconjunto e `--list` para ver os ids
- A execução mostra o que pulou, então uma rodada parcial nunca parece completa
- A bateria é sequencial de propósito, porque os gates de cargo compartilham um lock de `target/`

### Gate cross-target (B1 — opcional)
- Rode `scripts/check_cross_targets.py` só quando o mantenedor pedir a checagem de tipos de Windows e macOS, como após uma mudança sob `#[cfg(target_os = ...)]`
- Todo outro gate roda somente para o sistema da própria máquina
- O código atrás de um `cfg` de outro sistema é descartado antes da checagem de tipos, então nunca chega ao `fmt`, ao `clippy`, ao `test` nem ao `deny`
- Um placar verde, portanto, não prova nada sobre Windows ou macOS
- Isso não é hipótese: o alvo Windows já falhou com seis erros enquanto todos os outros gates estavam verdes
- O script checa os tipos de `x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc` e `x86_64-apple-darwin`
- Os três são checados com `--no-default-features`, porque a pilha TLS padrão puxa `aws-lc-sys`, que compila C
- Essa exceção é estrutural (A8) e só checa os tipos do código de Windows e macOS fora das features `ssh-real` e `tls`
- Ela deixa de fora o cliente SSH real, inclusive o trecho do pipe do agente no Windows em `src/ssh/client_connect.rs`
- Não declare em `docs/CROSS_PLATFORM.pt-BR.md` que um alvo Windows ou macOS tem os tipos checados quando esse script não o checa


## Código de Conduta
- Este projeto segue o Contributor Covenant 2.1 em [CODE_OF_CONDUCT.pt-BR.md](CODE_OF_CONDUCT.pt-BR.md)
- Ao participar, você concorda em respeitá-lo
- Denuncie comportamento inaceitável em privado pelo canal descrito nesse arquivo


## Ambiente de desenvolvimento
### Requisitos de toolchain
- O MSRV (Minimum Supported Rust Version, versão mínima suportada do Rust) é Rust 1.89, declarado como `rust-version` em `Cargo.toml` porque o russh 0.67 exige
- Instale o Rust pelo `rustup`, que lê o `rust-toolchain.toml` e usa o canal `stable` com `rustfmt` e `clippy`
- Tenha um compilador C na máquina, porque as features padrão compilam o `aws-lc-sys`
- Instale o `cargo-deny` e o `cargo-audit`, que os gates `deny` e `advisory-hits` chamam
- Mantenha o `Cargo.lock` no repositório, porque este crate entrega uma CLI (interface de linha de comando) binária

### Política de MSRV
- Nunca suba o MSRV sem uma issue que discuta a mudança
- Registre todo aumento de MSRV em `Alterado` nos dois idiomas do CHANGELOG
- Não use recurso de linguagem ou de biblioteca padrão mais novo que o MSRV
- O gate opcional `cross-targets` checa os tipos do código de Windows e macOS sob as mesmas regras de toolchain

### Versões fixas de dependências
- A linha de produto 0.5.7 usa russh 0.67.1 (russh desde a 0.3.8) sem as antigas versões RC de criptografia fixadas por COMPAT
- Não traga de volta versões RC fixas sem uma issue
- Nunca rode `cargo update` às cegas nas dependências de criptografia
- Rode `scripts/verify_install_resolve.py` depois de qualquer mudança de dependência

### Inventário local de auditoria
- O registro local de auditoria (fora do Git, não publicado) guarda as três auditorias que deram origem à 0.5.7
- Os achados são `ACH`, as causas raízes são `RCA` e as tarefas são `TASK`, e os números recomeçam do 1 em cada auditoria
- Não declare FIXED por uma busca no texto desse arquivo (G13/G15), e leia o resultado de cada achado na seção `[0.5.7]` do CHANGELOG
- FIXED exige prova do efeito no destino, como checksums, nome de teste ou comando medido


## Estratégia de branches
- Mantenha `main` como branch de integração
- Use `feature/<short-kebab>` para funcionalidades
- Use `fix/<short-kebab>` para correções de bugs
- Use `docs/<short-kebab>` para trabalho só de documentação
- Use `chore/<short-kebab>` para ferramentas e manutenção


## Convenção de commits
- Siga Conventional Commits 1.0.0 em branches compartilhadas
- Use `feat` para funcionalidades visíveis ao usuário
- Use `fix` para correções de bugs
- Use `docs` para mudanças só de documentação
- Use `test` para mudanças só de testes
- Use `chore` para manutenção
- Nunca adicione linhas `Co-authored-by` para agentes de IA


## Processo de Pull Request
- Passo 1: Abra um PR que explique bem o problema e liste os comandos de validação que você rodou
- Passo 2: Rode `python3 scripts/check_all_gates.py` e peça revisão só depois que os treze gates obrigatórios estiverem verdes
- Passo 3: Adicione um teste de regressão para toda mudança de comportamento, pelo binário real quando o contrato for a CLI
- Passo 4: Inclua a documentação nos dois idiomas quando documentos públicos mudarem
- Passo 5: Adicione uma entrada no CHANGELOG sob `[Unreleased]` nos dois idiomas, com o mesmo número de entradas `BREAKING` em cada um
- Passo 6: Preserve o comportamento one-shot em todo comando do produto
- Passo 7: Não introduza pacote de daemon de longa duração, telemetria nem configuração por variável de ambiente
- Passo 8: Mantenha segredos, inventários reais de hosts e chaves primárias fora do diff


## Testes
- Leia [docs/TESTING.pt-BR.md](docs/TESTING.pt-BR.md) para categorias, perfis e o catálogo completo de suítes
- Prefira testes unitários determinísticos para a montagem dos comandos e a migração de schema
- Use testes de integração em `tests/` para os contratos da CLI
- Inclua as suítes de regressão de gaps quando mexer no que as auditorias cobrem
- Escreva o nome de cada suíte em vez de usar uma faixa, porque uma lista abreviada (`v038 … v051`) não passa na checagem por `contains` e deixa de fora, em silêncio, as suítes do meio
- A conformidade dos documentos fica em `tests/docs_conformance.rs`, separada das suítes de comportamento: editar texto nunca deve deixar o gate de build vermelho sem regressão funcional (G-QA-R03)
- Gates locais obrigatórios antes do PR: `cargo fmt --check` e `cargo test --locked --all-features --no-fail-fast`, mais o clippy como no processo de release
- O E2E com SSH real é opcional quando não há um host de laboratório
- Para o E2E com SSH real na própria máquina (G-E2E-05) prefira `python3 scripts/e2e_real_ssh.py --local-sshd` (só Unix)
- Caso contrário, use `--host`/`--port`/`--user`/`--password-file` com um host de laboratório
- Um mantenedor pode usar `--from-grok-config`, que lê só `$HOME/.grok/config.toml` (Python 3.11+)
- O script aceita só flags, sem variáveis de ambiente (no Windows rode com `py -3`)
- Sem host de laboratório o script sai 0 com SKIP, então pode rodar sem rede
- O binário padrão é `target/release/ssh-cli`
- Matriz oficial E01–E21 (E10–E14 SCP, E15 tunnel porta 0, E16 symlink, E17/E18 checksum SFTP, E19/E20 redução da saída, E21 rotação do keyring em um perfil em uso)
- Prefira o sshd local ou um host de laboratório
- Nunca provoque uma rajada de logins em hosts de produção com fail2ban
- Nunca grave credenciais em log
- Nunca envie a configuração do Grok nem inventários de hosts para este repositório
- Testes que precisam de segredos em claro devem passar `--allow-plaintext-secrets` (flag da CLI, não uma variável de ambiente do produto)
- Nunca deixe testes instáveis que dependem da rede sem timeout

### Suítes de regressão
- `tests/gaps_v035_integration.rs`, `tests/gaps_v037_integration.rs`, `tests/gaps_v038_integration.rs` e `tests/gaps_v039_integration.rs`: as suítes de integração anteriores
- `tests/gaps_v040_integration.rs`: contratos comportamentais de SCP e tunnel
- `tests/gaps_v041_integration.rs` e `tests/gaps_v042_integration.rs`: os fechamentos da 0.4.1 e da 0.4.2
- `tests/gaps_v051_integration.rs`: export, import, wire e secrets
- `tests/gaps_v053_domain_types.rs`, `tests/gaps_v054_error_handling.rs`, `tests/gaps_v055_unsafe_ffi.rs` e `tests/gaps_v057_sftp.rs`: os gates de domínio, erros, unsafe e SFTP da 0.5.x
- `tests/gaps_v058_e2e_residual.rs`: G-E2E residual (erro permanente do ACME, um único `vps-added`, `schema`/`doctor` na raiz, clap sem variável de ambiente, `-v`/`-vv`/`-vvv` graduados, FIXED_MASK, `--use-agent`)
- `tests/gaps_v059_agent_native.rs`: o que a 0.5.4 trouxe para agentes (recusa de `--no-input` em `vps add` e `vps edit`, redução da saída com `--select`/`--filter`/`--limit`/`--count-only`, proteção do `--bind` fora de loopback)
- `tests/gaps_v060_tunnel_modes.rs`: LOTE E, contratos de argumento de `--reverse`/`--socks5`/`--remote-socket` e a prévia do `--dry-run`, ambos pelo binário real
- `tests/gaps_v061_error_taxonomy.rs` e `tests/gaps_v061_scp_durability.rs`: exit codes 69 e 70 com o contrato do envelope, e relato de durabilidade do SCP
- `tests/gaps_v062_component_budget.rs` e `tests/gaps_v062_i18n_reachability.rs`: orçamentos de tamanho de arquivo e de lint e alcance das mensagens
- `tests/gaps_v063_e2e_harness.rs`, `tests/gaps_v063_locale_features.rs` e `tests/gaps_v063_secret_stdin.rs`: a matriz E01–E21 executável, features Cargo de locale e a superfície de entrada de segredos
- `tests/gaps_v064_gate_runner.rs`: contrato de cobertura da bateria, onde todo `scripts/check_*.py` é gate ou exclusão declarada
- `tests/gaps_v065_exec_target_designation.rs` e `tests/gaps_v066_transfer_target_designation.rs`: designação explícita de alvo para `exec` e para `scp` e `sftp`
- `tests/gaps_v067_packaging_reach.rs`, `tests/gaps_v068_source_language.rs` e `tests/gaps_v069_markdown_tables.rs`: alcance do `cargo package`, árvore de fonte em inglês e contagem de colunas de tabelas Markdown
- `tests/gaps_v070_doc_reference_reach.rs` e `tests/gaps_v071_vps_edit_rename.rs`: caminhos do repositório citados por documentos, e `vps rename`, `vps edit --name`, as flags de limpeza e o lock limitado
- `tests/gaps_v072_*.rs`: cinco suítes de veracidade do edit, ida e volta do import, disputa de lock, conformidade de schema e proteção dos arquivos gravados
- `tests/gaps_v073_*.rs`: as quatro suítes da 0.5.6 de troca de autenticação, caracteres aceitos no nome de host, escape de terminal e modo do diretório de configuração
- `tests/gaps_v074_flag_reach.rs`: a suíte da 0.5.6 de alcance de flag, onde toda flag publicada é documentada onde o inventário é prometido e exercitada por um teste de comportamento
- `tests/gaps_v075_markdown_format_gate.rs`: contrato de cobertura do gate de formato Markdown `scripts/check_markdown_format.py`, para que o critério de formatação dos documentos possa falhar
- Suítes de integração e de qualidade: `tests/e2e_cli.rs` roda a CLI de ponta a ponta num `--config-dir` isolado, `tests/i18n_integration.rs` confere a paridade de locale e de mensagens, `tests/proptest_tests.rs` reúne testes property-based, `tests/scp_integration.rs` e `tests/tunnel_integration.rs` conferem o help e os argumentos obrigatórios de `scp` e `tunnel`, `tests/snapshot_tests.rs` fotografa a saída estável com `insta`, `tests/storage_integration.rs` confere o CRUD do registro de VPS e `tests/test_quality.rs` barra testes que passam por construção


## Documentação
- Escreva todo documento público nos dois idiomas
- Atualize o inglês e o `.pt-BR` na mesma entrega
- Abra todo documento público com um link para o outro idioma
- Mantenha o tom persuasivo fora de SKILL.md e dos schemas
- Liste todo schema JSON em `docs/schemas/README.md`

### Política de tradução
- O inglês é o texto canônico e o arquivo `.pt-BR` é o espelho
- Os dois arquivos têm as mesmas seções e os mesmos bullets na mesma ordem
- Comandos, flags, nomes de campo, exit codes e identificadores de código ficam intocados na tradução
- O texto em português do Brasil mantém todos os acentos e sinais diacríticos
- Uma mudança em um idioma não está pronta até o outro idioma recebê-la


## Reportar bugs
- Abra uma issue no GitHub com os passos para reproduzir, a saída esperada e a saída obtida
- Inclua o sistema operacional, a arquitetura, o `ssh-cli --version` e o exit code
- Omita ou mascare segredos em logs e no histórico de comandos
- Reporte vulnerabilidades de segurança em privado, seguindo [SECURITY.pt-BR.md](SECURITY.pt-BR.md), e nunca em issue pública


## Pedir funcionalidades
- Abra uma issue que descreva o fluxo de trabalho do agente e o que falta na automação por SSH, se for o caso
- Prefira funcionalidades que preservem o ciclo one-shot e o cadastro de vários hosts no XDG


## Processo de release
- Mova as entradas de `[Unreleased]` para uma seção nova `[X.Y.Z] - YYYY-MM-DD` nos dois idiomas do CHANGELOG
- Mantenha a ordem de seções Segurança, Adicionado, Alterado, Depreciado, Removido, Corrigido, Interno
- Marque cada mudança incompatível com o prefixo `BREAKING` e uma linha `Migração:`, com a mesma contagem nos dois idiomas
- Atualize os links de rodapé: `[Unreleased]` compara a tag nova com `HEAD`, e cada versão tem seu próprio link de comparação
- Suba a versão SemVer em `Cargo.toml`
- Rode `python3 scripts/check_all_gates.py` e `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps`
- Siga a lista de itens de `docs/RELEASE_CHECKLIST.pt-BR.md`
- Confirme que os documentos bilíngues da raiz (README, SECURITY, INTEGRATIONS, llms*) descrevem o que o CHANGELOG registra para o release
- Os gates rodam localmente, e a matriz E2E é opcional
- Empacote com `cargo package --locked` e simule a publicação quando necessário
- Crie a tag `vX.Y.Z` só depois dos gates de publicação verdes e da autorização explícita do mantenedor
- Prefira `cargo install ssh-cli --locked` nas instruções públicas de instalação
- Nunca publique segredos, inventários reais de hosts ou chaves primárias


## Reconhecimento
- Quem contribui recebe crédito nas notas de release quando quer crédito público
- Pesquisadores de segurança seguem [SECURITY.pt-BR.md](SECURITY.pt-BR.md) para crédito privado


## Perguntas
- Abra uma discussão ou uma issue para dúvidas de processo
- Fale com o mantenedor em daniloaguiarbr@proton.me para coordenação privada
