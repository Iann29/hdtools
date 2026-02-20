use thiserror::Error;

#[derive(Error, Debug)]
pub enum HdError {
    #[error("Dispositivo não encontrado: {0}")]
    DeviceNotFound(String),

    #[error("Permissão negada: {0} (execute com sudo)")]
    PermissionDenied(String),

    #[error("smartctl não encontrado. Instale com: sudo pacman -S smartmontools")]
    SmartctlNotFound,

    #[error("smartctl falhou: {0}")]
    SmartctlError(String),

    #[error("Falha ao ler dispositivo: {0}")]
    ReadError(String),

    #[error("Dispositivo inválido: {0}")]
    InvalidDevice(String),

    #[error("IO: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON: {0}")]
    Json(#[from] serde_json::Error),

    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, HdError>;
