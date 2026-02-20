/// Status de montagem de uma particao
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PartitionMountStatus {
    Mounted(String), // mountpoint
    Unmounted,
    Unknown,
}

/// Info de uma particao para a tela de reparo
#[derive(Debug, Clone)]
pub struct RepairPartitionInfo {
    pub name: String,
    pub path: String,
    pub size: bytesize::ByteSize,
    pub fstype: String,
    pub mount_status: PartitionMountStatus,
    pub tool_available: bool,
    pub tool_name: String,
}

/// Severidade de uma linha de output
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueSeverity {
    Info,
    Warning,
    Error,
}

/// Uma linha de output classificada
#[derive(Debug, Clone)]
pub struct RepairOutputLine {
    pub text: String,
    pub severity: IssueSeverity,
}

/// Resultado de um diagnostico (dry-run)
#[derive(Debug, Clone)]
pub struct DiagnosisResult {
    pub partition: String,
    pub fstype: String,
    pub tool_used: String,
    pub exit_code: i32,
    pub output_lines: Vec<RepairOutputLine>,
    pub has_errors: bool,
    pub summary: String,
}

/// Resultado de um reparo real
#[derive(Debug, Clone)]
pub struct RepairResult {
    pub partition: String,
    pub fstype: String,
    pub tool_used: String,
    pub exit_code: i32,
    pub output_lines: Vec<RepairOutputLine>,
    pub success: bool,
    pub summary: String,
}
