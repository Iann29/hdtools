use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "hdtools",
    version,
    about = "Ferramenta CLI de diagnóstico de HDD"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand)]
pub enum Command {
    /// Informações do disco (modelo, serial, partições)
    Info {
        /// Dispositivo (ex: /dev/sda). Se omitido, lista externos.
        device: Option<PathBuf>,

        /// Mostra todos os discos (incluindo internos do sistema)
        #[arg(short, long)]
        all: bool,
    },

    /// Atributos SMART e score de saúde
    Smart {
        /// Dispositivo (ex: /dev/sda)
        device: PathBuf,
    },

    /// Surface scan com detecção de bad blocks
    Scan {
        /// Dispositivo (ex: /dev/sda)
        device: PathBuf,

        /// Tamanho do bloco em KiB (padrão: 1024 = 1 MiB)
        #[arg(short, long, default_value = "1024", value_parser = parse_scan_block_size)]
        block_size: u64,
    },

    /// Benchmark sequencial + random IOPS
    Bench {
        /// Dispositivo (ex: /dev/sda)
        device: PathBuf,

        /// Duração do teste em segundos (padrão: 30)
        #[arg(short, long, default_value = "30", value_parser = parse_non_zero_u64)]
        duration: u64,
    },

    /// Monitor de temperatura em tempo real
    Temp {
        /// Dispositivo (ex: /dev/sda)
        device: PathBuf,

        /// Intervalo de atualização em segundos (padrão: 2)
        #[arg(short, long, default_value = "2", value_parser = parse_non_zero_u64)]
        interval: u64,
    },

    /// Relatório consolidado
    Report {
        /// Dispositivo (ex: /dev/sda)
        device: PathBuf,

        /// Arquivo de saída JSON (opcional)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
}

fn parse_non_zero_u64(value: &str) -> std::result::Result<u64, String> {
    let parsed: u64 = value
        .parse()
        .map_err(|_| "valor inválido: esperado inteiro positivo".to_string())?;
    if parsed == 0 {
        return Err("valor inválido: use um inteiro maior que zero".to_string());
    }
    Ok(parsed)
}

fn parse_scan_block_size(value: &str) -> std::result::Result<u64, String> {
    let parsed = parse_non_zero_u64(value)?;
    if parsed < 4 {
        return Err("block-size inválido: mínimo é 4 KiB".to_string());
    }
    if parsed % 4 != 0 {
        return Err("block-size inválido: use múltiplos de 4 KiB".to_string());
    }
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::{parse_non_zero_u64, parse_scan_block_size};

    #[test]
    fn rejects_zero_values() {
        assert!(parse_non_zero_u64("0").is_err());
    }

    #[test]
    fn accepts_valid_scan_block_size() {
        assert_eq!(parse_scan_block_size("1024").unwrap(), 1024);
    }

    #[test]
    fn rejects_scan_block_size_smaller_than_4kib() {
        assert!(parse_scan_block_size("2").is_err());
    }

    #[test]
    fn rejects_scan_block_size_not_multiple_of_4kib() {
        assert!(parse_scan_block_size("6").is_err());
    }
}
