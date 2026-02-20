#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaType {
    Image,
    Video,
    Audio,
    Document,
}

impl MediaType {
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_ascii_lowercase().as_str() {
            // Imagens
            "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "tiff" | "tif" | "heic" | "raw"
            | "cr2" | "nef" | "arw" | "dng" | "avif" | "jxl" | "ico" | "psd" | "orf" | "rw2"
            | "raf" | "pef" | "srw" => Some(MediaType::Image),
            // Videos
            "mp4" | "avi" | "mkv" | "mov" | "wmv" | "flv" | "webm" | "3gp" | "m4v" | "ts"
            | "mts" | "mpg" | "mpeg" | "vob" | "ogv" | "m2ts" | "rmvb" | "divx" | "asf" => {
                Some(MediaType::Video)
            }
            // Audios
            "mp3" | "wav" | "flac" | "aac" | "ogg" | "wma" | "m4a" | "opus" | "aiff" | "ape"
            | "mid" | "midi" | "wv" | "amr" | "mka" | "ac3" | "dts" => Some(MediaType::Audio),
            // Documentos
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "odp"
            | "txt" | "rtf" | "csv" | "epub" | "djvu" | "mobi" | "azw3" | "pages" | "numbers"
            | "key" => Some(MediaType::Document),
            _ => None,
        }
    }

    /// Valida se os primeiros bytes do arquivo correspondem ao tipo esperado.
    /// Retorna true se o magic bytes bate, ou se nao temos assinatura pra esse formato.
    pub fn validate_magic(path: &std::path::Path, media_type: MediaType) -> bool {
        use std::io::Read;

        // Tenta abrir com O_NOATIME para não alterar atime (pode falhar se não for owner)
        #[cfg(unix)]
        let file_result = {
            let with_noatime = std::fs::OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOATIME)
                .open(path);
            match with_noatime {
                Ok(f) => Ok(f),
                Err(_) => std::fs::File::open(path),
            }
        };
        #[cfg(not(unix))]
        let file_result = std::fs::File::open(path);

        let Ok(mut f) = file_result else {
            return false;
        };

        // Buffer de 512 bytes para cobrir MPEG-TS sync bytes em offset 188 e 376
        let mut buf = [0u8; 512];
        let n = match f.read(&mut buf) {
            Ok(n) => n,
            Err(_) => return false,
        };
        if n < 4 {
            return false;
        }

        match media_type {
            MediaType::Image => is_image_magic(&buf[..n]),
            MediaType::Video => is_video_magic(&buf[..n]),
            MediaType::Audio => is_audio_magic(&buf[..n]),
            MediaType::Document => is_document_magic(&buf[..n]),
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            MediaType::Image => "Imagens",
            MediaType::Video => "Videos",
            MediaType::Audio => "Audios",
            MediaType::Document => "Documentos",
        }
    }

    pub fn folder_name(&self) -> &'static str {
        match self {
            MediaType::Image => "imagens",
            MediaType::Video => "videos",
            MediaType::Audio => "audios",
            MediaType::Document => "documentos",
        }
    }
}

#[derive(Debug, Clone)]
pub struct MediaFile {
    pub path: PathBuf,
    pub media_type: MediaType,
    pub size: u64,
    pub name: String,
}

#[derive(Debug, Clone, Default)]
pub struct MediaScanResult {
    pub images: Vec<MediaFile>,
    pub videos: Vec<MediaFile>,
    pub audios: Vec<MediaFile>,
    pub documents: Vec<MediaFile>,
    pub skipped_unmounted: Vec<String>,
    pub total_size: u64,
    /// Mountpoints que foram montados automaticamente pelo scanner
    pub auto_mounted: Vec<String>,
    /// Primeiro mountpoint disponivel (para usar como destino de copia)
    pub first_mountpoint: Option<String>,
}

impl MediaScanResult {
    pub fn total_files(&self) -> usize {
        self.images.len() + self.videos.len() + self.audios.len() + self.documents.len()
    }

    pub fn size_of(&self, media_type: MediaType) -> u64 {
        let files = match media_type {
            MediaType::Image => &self.images,
            MediaType::Video => &self.videos,
            MediaType::Audio => &self.audios,
            MediaType::Document => &self.documents,
        };
        files.iter().map(|f| f.size).sum()
    }
}

// --- Magic bytes detection ---

fn is_image_magic(buf: &[u8]) -> bool {
    // JPEG: FF D8 FF
    if buf.len() >= 3 && buf[0] == 0xFF && buf[1] == 0xD8 && buf[2] == 0xFF {
        return true;
    }
    // PNG: 89 50 4E 47
    if buf.len() >= 4 && buf[..4] == [0x89, 0x50, 0x4E, 0x47] {
        return true;
    }
    // GIF: GIF87a or GIF89a
    if buf.len() >= 6 && &buf[..3] == b"GIF" {
        return true;
    }
    // BMP: BM
    if buf.len() >= 2 && &buf[..2] == b"BM" {
        return true;
    }
    // WebP: RIFF....WEBP
    if buf.len() >= 12 && &buf[..4] == b"RIFF" && &buf[8..12] == b"WEBP" {
        return true;
    }
    // TIFF: II (little-endian) or MM (big-endian)
    if buf.len() >= 4 && (&buf[..2] == b"II" || &buf[..2] == b"MM") {
        return true;
    }
    // PSD: 8BPS
    if buf.len() >= 4 && &buf[..4] == b"8BPS" {
        return true;
    }
    // HEIF/HEIC: ....ftyp
    if buf.len() >= 12 && &buf[4..8] == b"ftyp" {
        let brand = &buf[8..12];
        if brand == b"heic" || brand == b"heix" || brand == b"mif1" || brand == b"avif" {
            return true;
        }
    }
    // ICO: 00 00 01 00
    if buf.len() >= 4 && buf[..4] == [0x00, 0x00, 0x01, 0x00] {
        return true;
    }
    // AVIF via ftyp (already handled above)
    // CR2/NEF/ARW/DNG use TIFF container (already handled by II/MM)
    false
}

fn is_video_magic(buf: &[u8]) -> bool {
    // MP4/MOV/3GP: ....ftyp — aceita brands de video (audio-only brands ficam com is_audio_magic)
    if buf.len() >= 12 && &buf[4..8] == b"ftyp" {
        let brand = &buf[8..12];
        // Brands exclusivos de audio — NÃO aceitar como video
        let audio_brands: &[&[u8]] = &[b"M4A ", b"M4B ", b"mp4a", b"f4a ", b"aax "];
        if audio_brands.contains(&brand) {
            return false;
        }
        // Todo o resto de ftyp (isom, mp41, mp42, M4V, qt, 3gp, avc1, dash, etc.) é video
        return true;
    }
    // AVI: RIFF....AVI
    if buf.len() >= 12 && &buf[..4] == b"RIFF" && &buf[8..12] == b"AVI " {
        return true;
    }
    // MKV/WebM: 1A 45 DF A3 (EBML)
    if buf.len() >= 4 && buf[..4] == [0x1A, 0x45, 0xDF, 0xA3] {
        return true;
    }
    // FLV: FLV
    if buf.len() >= 3 && &buf[..3] == b"FLV" {
        return true;
    }
    // MPEG-TS: sync byte 0x47 a cada 188 bytes (checa offsets 0, 188 e 376)
    if !buf.is_empty() && buf[0] == 0x47 {
        if buf.len() >= 377 {
            // Buffer grande o suficiente: exige sync byte nos 3 offsets
            if buf[188] == 0x47 && buf[376] == 0x47 {
                return true;
            }
        } else if buf.len() >= 189 {
            // Buffer cobre pelo menos 2 sync bytes
            if buf[188] == 0x47 {
                return true;
            }
        }
        // Apenas 1 sync byte não é suficiente (falso positivo)
    }
    // MPEG-PS: 00 00 01 BA
    if buf.len() >= 4 && buf[..4] == [0x00, 0x00, 0x01, 0xBA] {
        return true;
    }
    // ASF/WMV: 30 26 B2 75
    if buf.len() >= 4 && buf[..4] == [0x30, 0x26, 0xB2, 0x75] {
        return true;
    }
    // OGV: OggS
    if buf.len() >= 4 && &buf[..4] == b"OggS" {
        return true;
    }
    false
}

fn is_audio_magic(buf: &[u8]) -> bool {
    // MP3: FF FB, FF F3, FF F2 (frame sync) or ID3
    if buf.len() >= 3 && &buf[..3] == b"ID3" {
        return true;
    }
    if buf.len() >= 2 && buf[0] == 0xFF && (buf[1] & 0xE0) == 0xE0 {
        return true;
    }
    // WAV: RIFF....WAVE
    if buf.len() >= 12 && &buf[..4] == b"RIFF" && &buf[8..12] == b"WAVE" {
        return true;
    }
    // FLAC: fLaC
    if buf.len() >= 4 && &buf[..4] == b"fLaC" {
        return true;
    }
    // OGG (Vorbis/Opus): OggS
    if buf.len() >= 4 && &buf[..4] == b"OggS" {
        return true;
    }
    // AIFF: FORM....AIFF
    if buf.len() >= 12 && &buf[..4] == b"FORM" && &buf[8..12] == b"AIFF" {
        return true;
    }
    // M4A/AAC: ....ftyp — apenas brands especificos de audio
    if buf.len() >= 12 && &buf[4..8] == b"ftyp" {
        let brand = &buf[8..12];
        let audio_brands: &[&[u8]] = &[b"M4A ", b"M4B ", b"mp4a", b"f4a ", b"aax "];
        if audio_brands.contains(&brand) {
            return true;
        }
        // Brand desconhecido para audio — deixa is_video_magic decidir
        return false;
    }
    // MIDI: MThd
    if buf.len() >= 4 && &buf[..4] == b"MThd" {
        return true;
    }
    // APE: MAC
    if buf.len() >= 4 && &buf[..3] == b"MAC" {
        return true;
    }
    // WMA: ASF header (same as WMV)
    if buf.len() >= 4 && buf[..4] == [0x30, 0x26, 0xB2, 0x75] {
        return true;
    }
    false
}

fn is_document_magic(buf: &[u8]) -> bool {
    // PDF: %PDF
    if buf.len() >= 4 && &buf[..4] == b"%PDF" {
        return true;
    }
    // MS Office (DOC/XLS/PPT): D0 CF 11 E0 (OLE2)
    if buf.len() >= 4 && buf[..4] == [0xD0, 0xCF, 0x11, 0xE0] {
        return true;
    }
    // OOXML (DOCX/XLSX/PPTX) & EPUB & ODT/ODS/ODP: PK (ZIP)
    if buf.len() >= 2 && &buf[..2] == b"PK" {
        return true;
    }
    // RTF: {\rtf
    if buf.len() >= 5 && &buf[..5] == b"{\\rtf" {
        return true;
    }
    // DJVU: AT&T
    if buf.len() >= 4 && &buf[..4] == b"AT&T" {
        return true;
    }
    // TXT/CSV: checa se os bytes parecem texto (ASCII/UTF-8 valido, sem bytes nulos)
    is_text_content(buf)
}

/// Verifica se o buffer parece conter texto legivel (ASCII/UTF-8).
/// Retorna true se todos os bytes sao caracteres imprimiveis ou whitespace comum,
/// e nao contem bytes nulos (que indicariam binario).
fn is_text_content(buf: &[u8]) -> bool {
    if buf.is_empty() {
        return false;
    }
    // Checa ate os primeiros 512 bytes (ou menos se o buffer for menor)
    let check_len = buf.len().min(512);
    for &b in &buf[..check_len] {
        match b {
            // Bytes nulos = provavelmente binario
            0x00 => return false,
            // Whitespace comum: tab, newline, carriage return
            0x09 | 0x0A | 0x0D => {}
            // Caracteres imprimiveis ASCII (space ate ~)
            0x20..=0x7E => {}
            // Bytes UTF-8 multibyte (continuation e lead bytes)
            0x80..=0xFE => {}
            // Outros control chars (0x01-0x08, 0x0B, 0x0C, 0x0E-0x1F, 0x7F, 0xFF) = suspeito
            _ => return false,
        }
    }
    true
}
