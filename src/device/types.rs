use bytesize::ByteSize;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct DiskDevice {
    pub name: String,
    pub path: String,
    pub alias: Option<String>,
    pub model: String,
    pub serial: String,
    pub firmware: String,
    pub size: ByteSize,
    pub logical_block_size: u64,
    pub physical_block_size: u64,
    pub rotational: bool,
    pub transport: String,
    pub partitions: Vec<Partition>,
}

const FRUIT_NAMES: &[&str] = &[
    "banana", "melancia", "morango", "manga", "kiwi", "abacaxi", "laranja", "uva", "pera",
    "cereja", "goiaba", "caju", "jambo", "pitanga", "acerola", "coco", "lima", "amora", "figo",
    "romã",
];

pub fn fruit_name(index: usize) -> &'static str {
    FRUIT_NAMES[index % FRUIT_NAMES.len()]
}

#[derive(Debug, Clone, Serialize)]
pub struct Partition {
    pub name: String,
    pub path: String,
    pub size: ByteSize,
    pub fstype: Option<String>,
    pub mountpoint: Option<String>,
}
