// SPDX-License-Identifier: MIT OR Apache-2.0
//! Brazilian Portuguese translation table.
//!
//! # Why this is a separate file (C3)
//!
//! Mirrors `en.rs`. Splitting the two tables apart also makes a one-sided
//! edit visible in review: a commit that touches only one locale now shows up
//! as a single-file change instead of hiding inside a 200-line diff.
//!
//! Accented characters are mandatory here — see the pt-BR rules in the crate
//! documentation. `gaps_v062_i18n_reachability` asserts both arms exist.

#![forbid(unsafe_code)]

use super::Message;

/// Brazilian Portuguese translations.
pub(super) fn pt(msg: &Message) -> String {
    match msg {
        Message::VpsRegistryEmpty => "Nenhum VPS cadastrado.".to_string(),
        Message::VpsAdded { name } => format!("VPS '{name}' adicionada com sucesso."),
        Message::VpsAddedWithNewKey { name, key_file } => {
            format!("VPS '{name}' adicionada com sucesso. Chave principal criada em {key_file}")
        }
        Message::VpsRemoved { name } => format!("VPS '{name}' removida com sucesso."),
        Message::VpsDuplicate { name } => format!("VPS '{name}' já está cadastrada."),
        Message::VpsNotFound { name } => format!("VPS '{name}' não encontrada."),
        Message::VpsActiveSelected { name } => format!("VPS ativa: '{name}'."),
        Message::ErrorConfig { detail } => format!("Erro de configuração: {detail}"),
        Message::ErrorSshConnection { detail } => format!("Erro de conexão SSH: {detail}"),
        Message::ErrorAuthentication { detail } => format!("Falha de autenticação SSH: {detail}"),
        Message::ErrorCommandFailed { detail } => {
            format!("Falha na execução do comando: {detail}")
        }
        Message::ErrorHostKeyChanged { detail } => {
            format!("Chave do host remoto mudou: {detail}")
        }
        Message::ErrorTimeout { detail } => format!("Operação excedeu o tempo limite: {detail}"),
        Message::ErrorCancelled => "Operação cancelada por sinal".to_string(),
        Message::ErrorUploadUnfinished { detail } => {
            format!("{detail}; o arquivo no servidor já pode ter mudado")
        }
        Message::ErrorFileNotFound { path } => format!("Arquivo não encontrado: {path}"),
        Message::ErrorUnavailable { service } => format!("Serviço indisponível: {service}"),
        Message::ErrorKeyringUnavailable { key_file } => format!(
            "Primary-key indisponível: o cofre do sistema não respondeu. Destranque ou inicie o \
             cofre, ou use a chave em {key_file} sem --use-keyring; se esse arquivo sumiu, \
             restaure-o"
        ),
        Message::ErrorSoftware { op } => {
            format!("Falha interna em {op}; repetir a operação não resolve")
        }
        Message::ErrorRemoteRefused { detail } => {
            format!("O servidor recusou a operação: {detail}")
        }
        Message::ErrorExitStatusMissing => {
            "O comando remoto terminou sem código de saída.".to_string()
        }
        Message::ErrorIo { detail } => format!("Erro de leitura ou gravação: {detail}"),
        Message::ErrorTls { detail } => format!("Erro de TLS: {detail}"),
        Message::ErrorCrypto { op } => format!("Falha na operação de criptografia: {op}"),
        Message::ErrorChannel { detail } => format!("Falha no canal SSH: {detail}"),
        Message::ErrorSudoDisabled => {
            "sudo e su estão desativados para este host (disable_sudo).".to_string()
        }
        Message::ErrorSuPasswordMissing => {
            "Senha do su não configurada; use `vps edit --su-password-stdin`.".to_string()
        }
        Message::ErrorCommandTooLong { max, len } => {
            format!("Comando longo demais: {len} caracteres; o limite é {max} (max_command_chars)")
        }
        Message::ErrorPartialFailure { detail } => format!("Falha parcial: {detail}"),
        Message::ErrorInvalidArgument { detail } => format!("Argumento inválido: {detail}"),
        Message::ErrorNoActiveVps => {
            // Mirrors the English note: `health-check --use-active` has no command.
            "nenhum VPS ativo; execute `connect <NOME>` antes, ou nomeie o alvo na linha de comando"
                .to_string()
        }
        Message::ErrorUnexpected { detail } => format!("Erro inesperado: {detail}"),
        Message::WarningPrefix => "aviso".to_string(),
        Message::PasswordOnArgvWarning => {
            "um valor com cara de senha foi passado na linha de comando (visível na lista de \
             processos); prefira --*-stdin"
                .to_string()
        }
        Message::TimeoutLooksLikeSeconds { timeout } => format!(
            "--timeout {timeout} são só {timeout}ms (< 1s); a intenção era segundos? \
             Use, por exemplo, --timeout 5000 para 5s"
        ),
        Message::WorkMayBeDone => {
            "parte do trabalho pode ter sido feita; confira antes de repetir o comando".to_string()
        }
        Message::RemoteMayStillRun => {
            "o comando remoto pode continuar em execução; confira o servidor antes de repetir"
                .to_string()
        }
        Message::HostNotAttempted => "não iniciado: a execução parou antes deste host".to_string(),
        Message::HostStepsNotRun => "; os passos seguintes não rodaram".to_string(),
        Message::OutputNotUtf8 => {
            "a saída tinha bytes fora de UTF-8, que foram substituídos; \
             use --json para receber os bytes originais"
                .to_string()
        }
        Message::VpsEdited { name } => format!("VPS '{name}' editada."),
        Message::VpsRenamed { from, to } => format!("VPS '{from}' renomeada para '{to}'."),
        Message::ExportCompleted { path } => format!("exportado para {path}"),
        Message::ImportCompleted => "importação concluída".to_string(),
        Message::PrimaryKeyReady { source, key_file } => {
            format!("primary-key pronta (source={source}; key_file={key_file})")
        }
        Message::ReencryptCompleted { hosts } => {
            format!("re-cifragem concluída para {hosts} host(s)")
        }
        Message::TunnelPressCtrlC => "Pressione Ctrl+C para encerrar.".to_string(),
        Message::HealthCheckOk { name } => format!("Health check bem-sucedido para '{name}'."),
        Message::ScpUploadCompleted { bytes, ms } => {
            format!("Upload concluído: {bytes} bytes em {ms}ms")
        }
        Message::ScpDownloadCompleted { bytes, ms } => {
            format!("Download concluído: {bytes} bytes em {ms}ms")
        }
        Message::SftpUploadCompleted { bytes, ms } => {
            format!("Upload SFTP concluído: {bytes} bytes em {ms}ms")
        }
        Message::SftpDownloadCompleted { bytes, ms } => {
            format!("Download SFTP concluído: {bytes} bytes em {ms}ms")
        }
        Message::TransferSkipped { count } => {
            format!("Itens pulados (links, FIFOs e dispositivos): {count}")
        }
        Message::SftpFsOpDone { op, path, ms } => {
            format!("sftp {op} concluído: {path} ({ms}ms)")
        }
        Message::SftpFsOpDoneTo { op, path, to, ms } => {
            format!("sftp {op} concluído: {path} -> {to} ({ms}ms)")
        }
        Message::LocalePreferenceSaved { lang, path } => {
            format!("preferência de idioma salva: {lang} ({path})")
        }
        Message::LocalePreferenceCleared => "preferência de idioma removida.".to_string(),
        Message::LocaleStatusTitle => "Status do locale:".to_string(),
        Message::TunnelLocalListening {
            bind,
            port,
            remote_host,
            remote_port,
            vps,
            timeout_ms,
        } => format!(
            "Tunnel SSH: {bind}:{port} -> {remote_host}:{remote_port} via {vps} (timeout {timeout_ms}ms)"
        ),
        Message::TunnelSocks5Listening {
            bind,
            port,
            vps,
            timeout_ms,
        } => format!("Proxy SOCKS5: {bind}:{port} via {vps} (timeout {timeout_ms}ms)"),
        Message::TunnelStreamLocalListening {
            bind,
            port,
            socket_path,
            vps,
            timeout_ms,
        } => format!(
            "Tunnel SSH: {bind}:{port} -> unix:{socket_path} via {vps} (timeout {timeout_ms}ms)"
        ),
        Message::TunnelReverseListening {
            remote_bind,
            remote_port,
            local_host,
            local_port,
            vps,
            timeout_ms,
        } => format!(
            "Tunnel reverso: {remote_bind}:{remote_port} (remoto) -> {local_host}:{local_port} \
             via {vps} (timeout {timeout_ms}ms)"
        ),
    }
}
