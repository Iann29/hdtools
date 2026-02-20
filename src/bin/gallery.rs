use eframe::egui;
use rayon::prelude::*;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let media_path = args
        .get(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 800.0])
            .with_title("hdtools-gallery"),
        ..Default::default()
    };

    eframe::run_native(
        "hdtools-gallery",
        options,
        Box::new(move |_cc| Ok(Box::new(GalleryApp::new(media_path)))),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MediaTab {
    Images,
    Videos,
    Audios,
    Documents,
}

impl MediaTab {
    fn label(&self) -> &'static str {
        match self {
            MediaTab::Images => "Imagens",
            MediaTab::Videos => "Videos",
            MediaTab::Audios => "Audios",
            MediaTab::Documents => "Documentos",
        }
    }

    fn folder(&self) -> &'static str {
        match self {
            MediaTab::Images => "imagens",
            MediaTab::Videos => "videos",
            MediaTab::Audios => "audios",
            MediaTab::Documents => "documentos",
        }
    }
}

struct MediaEntry {
    path: PathBuf,
    name: String,
    size: u64,
}

enum ThumbResult {
    Generated,
    AllDone,
}

struct GalleryApp {
    tab: MediaTab,
    images: Vec<MediaEntry>,
    videos: Vec<MediaEntry>,
    audios: Vec<MediaEntry>,
    documents: Vec<MediaEntry>,
    search: String,
    thumb_size: f32,
    selected: Option<usize>,

    // Cache de indices filtrados (invalida quando search/tab muda)
    cached_filter: Option<(String, MediaTab, Vec<usize>)>,

    // LRU cache de texturas carregadas
    texture_cache: HashMap<PathBuf, egui::TextureHandle>,
    texture_lru: VecDeque<PathBuf>,
    max_textures: usize,

    // Estado de geracao de thumbnails
    thumb_dir: PathBuf,
    thumb_gen_rx: Option<mpsc::Receiver<ThumbResult>>,
    thumb_gen_total: usize,
    thumb_gen_done: usize,
    thumbs_ready: bool,
}

impl GalleryApp {
    fn new(base_path: PathBuf) -> Self {
        let images = scan_folder(&base_path, MediaTab::Images);
        let videos = scan_folder(&base_path, MediaTab::Videos);
        let audios = scan_folder(&base_path, MediaTab::Audios);
        let documents = scan_folder(&base_path, MediaTab::Documents);

        let thumb_dir = base_path.join(".thumbs");

        // Verificar quais thumbnails precisam ser gerados
        let pending_count = images
            .iter()
            .filter(|e| !thumb_path(&thumb_dir, &e.path).exists())
            .count();

        let thumbs_ready = pending_count == 0;
        let thumb_gen_total = pending_count;

        // Iniciar geracao de thumbnails em background se necessario
        let thumb_gen_rx = if pending_count > 0 {
            let (tx, rx) = mpsc::channel();
            let paths: Vec<PathBuf> = images.iter().map(|e| e.path.clone()).collect();
            let td = thumb_dir.clone();
            std::thread::spawn(move || {
                generate_thumbnails(paths, td, tx);
            });
            Some(rx)
        } else {
            None
        };

        Self {
            tab: MediaTab::Images,
            images,
            videos,
            audios,
            documents,
            search: String::new(),
            thumb_size: 150.0,
            selected: None,
            cached_filter: None,
            texture_cache: HashMap::new(),
            texture_lru: VecDeque::new(),
            max_textures: 200,
            thumb_dir,
            thumb_gen_rx,
            thumb_gen_total,
            thumb_gen_done: 0,
            thumbs_ready,
        }
    }

    fn files_for_tab(&self, tab: MediaTab) -> &[MediaEntry] {
        match tab {
            MediaTab::Images => &self.images,
            MediaTab::Videos => &self.videos,
            MediaTab::Audios => &self.audios,
            MediaTab::Documents => &self.documents,
        }
    }

    fn get_filtered_indices(&mut self, tab: MediaTab) -> Vec<usize> {
        let search = self.search.clone();
        if let Some((ref cached_search, cached_tab, ref indices)) = self.cached_filter {
            if *cached_search == search && cached_tab == tab {
                return indices.clone();
            }
        }
        let files = self.files_for_tab(tab);
        let query = search.to_lowercase();
        let indices: Vec<usize> = files
            .iter()
            .enumerate()
            .filter(|(_, f)| query.is_empty() || f.name.to_lowercase().contains(&query))
            .map(|(i, _)| i)
            .collect();
        self.cached_filter = Some((search, tab, indices.clone()));
        indices
    }

    fn poll_thumb_generation(&mut self, ctx: &egui::Context) {
        if self.thumbs_ready {
            return;
        }

        if let Some(ref rx) = self.thumb_gen_rx {
            while let Ok(result) = rx.try_recv() {
                match result {
                    ThumbResult::Generated => {
                        self.thumb_gen_done += 1;
                    }
                    ThumbResult::AllDone => {
                        self.thumbs_ready = true;
                        self.thumb_gen_rx = None;
                        break;
                    }
                }
            }
            ctx.request_repaint();
        }
    }

    fn get_or_load_texture(
        &mut self,
        ctx: &egui::Context,
        file_path: &Path,
    ) -> Option<egui::TextureHandle> {
        // Ja no cache?
        if let Some(tex) = self.texture_cache.get(file_path) {
            // Move para o final da LRU (mais recente)
            self.texture_lru.retain(|p| p != file_path);
            self.texture_lru.push_back(file_path.to_path_buf());
            return Some(tex.clone());
        }

        // Carregar thumbnail do disco
        let tp = thumb_path(&self.thumb_dir, file_path);
        if !tp.exists() {
            return None;
        }

        let img = image::open(&tp).ok()?;
        let rgba = img.to_rgba8();
        let size = [rgba.width() as usize, rgba.height() as usize];
        let pixels = rgba.into_raw();

        let texture = ctx.load_texture(
            file_path.to_string_lossy(),
            egui::ColorImage::from_rgba_unmultiplied(size, &pixels),
            egui::TextureOptions::LINEAR,
        );

        // Evict se cache cheio
        while self.texture_cache.len() >= self.max_textures {
            if let Some(oldest) = self.texture_lru.pop_front() {
                self.texture_cache.remove(&oldest);
            } else {
                break;
            }
        }

        self.texture_cache
            .insert(file_path.to_path_buf(), texture.clone());
        self.texture_lru.push_back(file_path.to_path_buf());
        Some(texture)
    }
}

impl eframe::App for GalleryApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Verificar progresso da geracao de thumbnails
        self.poll_thumb_generation(ctx);

        // Top bar
        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let prev_tab = self.tab;
                for tab in &[
                    MediaTab::Images,
                    MediaTab::Videos,
                    MediaTab::Audios,
                    MediaTab::Documents,
                ] {
                    let count = self.files_for_tab(*tab).len();
                    let label = format!("{} ({})", tab.label(), count);
                    if ui.selectable_label(self.tab == *tab, &label).clicked() {
                        self.tab = *tab;
                        self.selected = None;
                    }
                }

                if self.tab != prev_tab {
                    self.cached_filter = None;
                }

                ui.separator();
                ui.label("Busca:");
                let prev_search = self.search.clone();
                ui.text_edit_singleline(&mut self.search);
                if self.search != prev_search {
                    self.cached_filter = None;
                }

                ui.separator();
                ui.label("Tamanho:");
                ui.add(egui::Slider::new(&mut self.thumb_size, 80.0..=400.0).show_value(false));
            });
        });

        // Bottom bar
        let current_tab = self.tab;
        let filtered_bottom = self.get_filtered_indices(current_tab);
        let total_count = self.files_for_tab(current_tab).len();

        egui::TopBottomPanel::bottom("bottom_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!(
                    "{} arquivos | {} no total",
                    filtered_bottom.len(),
                    total_count,
                ));

                if let Some(idx) = self.selected {
                    if let Some(file) = self.files_for_tab(current_tab).get(idx) {
                        ui.separator();
                        ui.label(&file.name);
                        ui.label(format_size(file.size));
                    }
                }
            });
        });

        // Central area
        let tab = self.tab;
        let filtered = self.get_filtered_indices(tab);
        let thumb_size = self.thumb_size;
        let thumbs_ready = self.thumbs_ready;
        let thumb_gen_done = self.thumb_gen_done;
        let thumb_gen_total = self.thumb_gen_total;

        egui::CentralPanel::default().show(ctx, |ui| {
            // Mostrar barra de progresso se thumbnails estao sendo gerados
            if !thumbs_ready && tab == MediaTab::Images && thumb_gen_total > 0 {
                ui.vertical_centered(|ui| {
                    ui.add_space(ui.available_height() / 3.0);
                    ui.heading("Gerando thumbnails...");
                    ui.add_space(8.0);

                    let progress = thumb_gen_done as f32 / thumb_gen_total as f32;
                    let bar = egui::ProgressBar::new(progress)
                        .text(format!("{} / {}", thumb_gen_done, thumb_gen_total));
                    ui.add(bar);
                    ui.add_space(4.0);
                    ui.label(format!("{}% concluido", (progress * 100.0) as u32));
                    ui.add_space(16.0);
                    ui.label(
                        egui::RichText::new(
                            "Na proxima execucao, a galeria abrira instantaneamente.",
                        )
                        .small()
                        .color(egui::Color32::GRAY),
                    );
                });
                return;
            }

            if filtered.is_empty() {
                ui.centered_and_justified(|ui| {
                    if self.files_for_tab(tab).is_empty() {
                        ui.label("Nenhum arquivo encontrado nesta categoria.");
                    } else {
                        ui.label("Nenhum resultado para a busca.");
                    }
                });
                return;
            }

            match tab {
                MediaTab::Images => {
                    draw_image_grid(ui, self, &filtered, thumb_size);
                }
                MediaTab::Videos => {
                    draw_file_list(ui, &self.videos, &filtered, &mut self.selected);
                }
                MediaTab::Audios => {
                    draw_file_list(ui, &self.audios, &filtered, &mut self.selected);
                }
                MediaTab::Documents => {
                    draw_file_list(ui, &self.documents, &filtered, &mut self.selected);
                }
            }
        });
    }
}

fn draw_image_grid(ui: &mut egui::Ui, app: &mut GalleryApp, indices: &[usize], thumb_size: f32) {
    let spacing = 4.0;
    let cell_width = thumb_size + spacing;
    let cols = ((ui.available_width() / cell_width).floor() as usize).max(1);
    let total_rows = indices.len().div_ceil(cols);
    let row_height = thumb_size + 24.0; // thumb + label

    egui::ScrollArea::vertical().show_rows(ui, row_height, total_rows, |ui, row_range| {
        for row in row_range {
            ui.horizontal(|ui| {
                let start = row * cols;
                let end = (start + cols).min(indices.len());
                for &idx in indices.iter().take(end).skip(start) {
                    render_thumbnail_cell(ui, app, idx, thumb_size);
                }
            });
        }
    });
}

fn render_thumbnail_cell(ui: &mut egui::Ui, app: &mut GalleryApp, idx: usize, thumb_size: f32) {
    let file_path = app.images[idx].path.clone();
    let file_name = app.images[idx].name.clone();
    let is_selected = app.selected == Some(idx);

    let response = ui.vertical(|ui| {
        // Alocar espaco fixo para a celula
        let (cell_rect, resp) =
            ui.allocate_exact_size(egui::vec2(thumb_size, thumb_size), egui::Sense::click());

        if let Some(texture) = app.get_or_load_texture(ui.ctx(), &file_path) {
            let tex_size = texture.size_vec2();
            if tex_size.x > 0.0 && tex_size.y > 0.0 {
                // Calcular rect preservando aspect ratio, centralizado na celula
                let scale = (thumb_size / tex_size.x).min(thumb_size / tex_size.y);
                let w = tex_size.x * scale;
                let h = tex_size.y * scale;
                let x_off = (thumb_size - w) / 2.0;
                let y_off = (thumb_size - h) / 2.0;

                let paint_rect = egui::Rect::from_min_size(
                    egui::pos2(cell_rect.left() + x_off, cell_rect.top() + y_off),
                    egui::vec2(w, h),
                );

                // Pintar textura diretamente (sem widget Image)
                ui.painter().image(
                    texture.id(),
                    paint_rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            } else {
                // Textura com tamanho zero - mostrar placeholder
                ui.painter()
                    .rect_filled(cell_rect, 4.0, egui::Color32::from_gray(40));
            }
        } else {
            // Placeholder enquanto thumbnail nao esta pronto
            ui.painter()
                .rect_filled(cell_rect, 4.0, egui::Color32::from_gray(40));
            ui.painter().text(
                cell_rect.center(),
                egui::Align2::CENTER_CENTER,
                "...",
                egui::FontId::default(),
                egui::Color32::GRAY,
            );
        };

        // Highlight de selecao
        if is_selected {
            let rect = cell_rect.expand(2.0);
            ui.painter().rect_stroke(
                rect,
                4.0,
                egui::Stroke::new(2.0, egui::Color32::from_rgb(100, 150, 255)),
                egui::StrokeKind::Outside,
            );
        }

        // Label truncada
        let label = truncate_name(&file_name, 20);
        ui.label(
            egui::RichText::new(label)
                .small()
                .color(egui::Color32::GRAY),
        );

        resp
    });

    if response.inner.clicked() {
        app.selected = Some(idx);
    }
    if response.inner.double_clicked() {
        open_with_system(&file_path);
    }
}

fn draw_file_list(
    ui: &mut egui::Ui,
    files: &[MediaEntry],
    indices: &[usize],
    selected: &mut Option<usize>,
) {
    let row_height = 24.0;
    egui::ScrollArea::vertical().show_rows(ui, row_height, indices.len(), |ui, row_range| {
        for row in row_range {
            let idx = indices[row];
            let file = &files[idx];
            let is_selected = *selected == Some(idx);

            let resp = ui.selectable_label(
                is_selected,
                format!("{}    {}", file.name, format_size(file.size)),
            );

            if resp.clicked() {
                *selected = Some(idx);
            }
            if resp.double_clicked() {
                open_with_system(&file.path);
            }
        }
    });
}

// --- Thumbnail generation ---

fn generate_thumbnails(images: Vec<PathBuf>, thumb_dir: PathBuf, tx: mpsc::Sender<ThumbResult>) {
    std::fs::create_dir_all(&thumb_dir).ok();

    let pending: Vec<PathBuf> = images
        .into_iter()
        .filter(|p| !thumb_path(&thumb_dir, p).exists())
        .collect();

    pending.par_iter().for_each(|path| {
        if let Ok(img) = image::open(path) {
            let thumb = img.thumbnail(200, 200);
            let dest = thumb_path(&thumb_dir, path);
            let _ = thumb.save_with_format(&dest, image::ImageFormat::Jpeg);
            let _ = tx.send(ThumbResult::Generated);
        } else {
            // Contar como feito mesmo que falhe (para o progresso nao travar)
            let _ = tx.send(ThumbResult::Generated);
        }
    });
    let _ = tx.send(ThumbResult::AllDone);
}

fn thumb_path(thumb_dir: &Path, original: &Path) -> PathBuf {
    let hash = simple_hash(original);
    thumb_dir.join(format!("{hash}.jpg"))
}

fn simple_hash(path: &Path) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut hasher);
    hasher.finish()
}

// --- Utilities ---

fn scan_folder(base: &Path, tab: MediaTab) -> Vec<MediaEntry> {
    let dir = base.join(tab.folder());
    let mut entries = Vec::new();

    if !dir.exists() {
        return entries;
    }

    if let Ok(read_dir) = std::fs::read_dir(&dir) {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("?")
                .to_string();
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            entries.push(MediaEntry { path, name, size });
        }
    }

    entries.sort_by(|a, b| a.name.cmp(&b.name));
    entries
}

fn truncate_name(name: &str, max_len: usize) -> String {
    if name.len() > max_len {
        format!("{}...", &name[..max_len.saturating_sub(3)])
    } else {
        name.to_string()
    }
}

fn open_with_system(path: &Path) {
    let _ = std::process::Command::new("xdg-open")
        .arg(path)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

fn format_size(bytes: u64) -> String {
    if bytes >= 1_073_741_824 {
        format!("{:.1} GB", bytes as f64 / 1_073_741_824.0)
    } else if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}
