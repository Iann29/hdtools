#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatFs {
    ExFAT,
    NTFS,
    Ext4,
    FAT32,
    Btrfs,
    XFS,
}

impl FormatFs {
    pub const ALL: [FormatFs; 6] = [
        FormatFs::ExFAT,
        FormatFs::NTFS,
        FormatFs::Ext4,
        FormatFs::FAT32,
        FormatFs::Btrfs,
        FormatFs::XFS,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            FormatFs::ExFAT => "exFAT",
            FormatFs::NTFS => "NTFS",
            FormatFs::Ext4 => "ext4",
            FormatFs::FAT32 => "FAT32",
            FormatFs::Btrfs => "Btrfs",
            FormatFs::XFS => "XFS",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            FormatFs::ExFAT => {
                "Compativel com Windows/Mac/Linux. Ideal para pendrives e HDs externos"
            }
            FormatFs::NTFS => "Nativo do Windows. Suporte a arquivos grandes e permissoes",
            FormatFs::Ext4 => "Nativo do Linux. Journaling, estavel e rapido",
            FormatFs::FAT32 => "Maximo compativel. Limite de 4 GB por arquivo",
            FormatFs::Btrfs => "Linux avancado. Snapshots, compressao, checksums",
            FormatFs::XFS => "Linux de alto desempenho. Otimo para arquivos grandes",
        }
    }

    pub fn mkfs_tool(&self) -> &'static str {
        match self {
            FormatFs::ExFAT => "mkfs.exfat",
            FormatFs::NTFS => "mkfs.ntfs",
            FormatFs::Ext4 => "mkfs.ext4",
            FormatFs::FAT32 => "mkfs.vfat",
            FormatFs::Btrfs => "mkfs.btrfs",
            FormatFs::XFS => "mkfs.xfs",
        }
    }

    pub fn mkfs_args(&self, partition_path: &str) -> Vec<String> {
        match self {
            FormatFs::ExFAT => vec![partition_path.into()],
            FormatFs::NTFS => vec!["-f".into(), partition_path.into()],
            FormatFs::Ext4 => vec!["-F".into(), partition_path.into()],
            FormatFs::FAT32 => vec!["-F".into(), "32".into(), partition_path.into()],
            FormatFs::Btrfs => vec!["-f".into(), partition_path.into()],
            FormatFs::XFS => vec!["-f".into(), partition_path.into()],
        }
    }
}

#[derive(Debug, Clone)]
pub struct FormatStep {
    pub description: String,
    pub success: bool,
    pub output: String,
}

#[derive(Debug, Clone)]
pub struct FormatResult {
    pub disk_path: String,
    pub partition_path: String,
    pub filesystem: FormatFs,
    pub mount_point: Option<String>,
    pub success: bool,
    pub steps_log: Vec<FormatStep>,
}

#[derive(Debug, Clone)]
pub struct CopySource {
    pub path: String,
    pub files: usize,
    pub bytes: u64,
    pub counted: bool,
}
