//! Import wizard (1PUX, JSON, CSV with column mapping) and export actions.
use std::path::{Path, PathBuf};

use av_core::{
    CsvMapping, CsvPreview, ImportResult, ItemDraft, export_csv, export_vault_json,
    import_1password_csv, import_1pux, import_bitwarden_csv, import_bitwarden_json,
    import_csv_with_mapping, import_vault_json, preview_csv,
};
use gpui::{
    AnyElement, ClickEvent, Context, PathPromptOptions, SharedString, div, prelude::*, px, rgb,
};

use super::{AppView, components};
use crate::{i18n::t, t_fmt, theme};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImportSource {
    OnePux,
    BitwardenJson,
    BitwardenCsv,
    OnePasswordCsv,
    AgentVaultJson,
    GenericCsv,
}

impl ImportSource {
    pub(crate) const ALL: [ImportSource; 6] = [
        ImportSource::OnePux,
        ImportSource::BitwardenJson,
        ImportSource::BitwardenCsv,
        ImportSource::OnePasswordCsv,
        ImportSource::AgentVaultJson,
        ImportSource::GenericCsv,
    ];

    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::OnePux => "1pux",
            Self::BitwardenJson => "bitwarden-json",
            Self::BitwardenCsv => "bitwarden-csv",
            Self::OnePasswordCsv => "1password-csv",
            Self::AgentVaultJson => "agentvault-json",
            Self::GenericCsv => "csv",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::OnePux => "1Password 1PUX (.1pux)",
            Self::BitwardenJson => t("Bitwarden JSON", "Bitwarden JSON"),
            Self::BitwardenCsv => t("Bitwarden CSV", "Bitwarden CSV"),
            Self::OnePasswordCsv => t("1Password CSV", "1Password CSV"),
            Self::AgentVaultJson => t("AgentVault JSON", "AgentVault JSON"),
            Self::GenericCsv => t(
                "CSV genérico (asistente de mapeo)",
                "Generic CSV (mapping wizard)",
            ),
        }
    }

    pub(crate) fn description(self) -> &'static str {
        match self {
            Self::OnePux => t(
                "Exportación completa de 1Password (.1pux).",
                "Full 1Password export (.1pux).",
            ),
            Self::BitwardenJson => t("Exportación JSON de Bitwarden.", "Bitwarden JSON export."),
            Self::BitwardenCsv => t("Exportación CSV de Bitwarden.", "Bitwarden CSV export."),
            Self::OnePasswordCsv => t(
                "CSV de 1Password con columnas estándar.",
                "1Password CSV with standard columns.",
            ),
            Self::AgentVaultJson => t(
                "Copia JSON portable de AgentVault.",
                "AgentVault portable JSON backup.",
            ),
            Self::GenericCsv => t(
                "Elige qué columna corresponde a cada campo.",
                "Choose which column maps to each field.",
            ),
        }
    }
}

#[derive(Default)]
pub(crate) struct ImportWizardState {
    pub(crate) source: Option<ImportSource>,
    pub(crate) result: Option<ImportResult>,
    pub(crate) csv_text: String,
    pub(crate) preview: Option<CsvPreview>,
    pub(crate) mapping: CsvMapping,
    pub(crate) open_field: Option<usize>,
    pub(crate) busy: bool,
    pub(crate) error: Option<String>,
}

enum ProcessedSource {
    Ready(ImportResult),
    Csv {
        text: String,
        preview: CsvPreview,
        mapping: CsvMapping,
    },
}

fn process_source(source: ImportSource, path: &Path) -> Result<ProcessedSource, String> {
    let bytes = std::fs::read(path).map_err(|err| format!("{}: {err}", path.display()))?;
    if source == ImportSource::OnePux {
        return import_1pux(&bytes)
            .map(ProcessedSource::Ready)
            .map_err(|err| err.to_string());
    }
    let text = String::from_utf8(bytes).map_err(|_| format!("{} no es UTF-8", path.display()))?;
    match source {
        ImportSource::OnePux => unreachable!(),
        ImportSource::BitwardenJson => import_bitwarden_json(&text)
            .map(ProcessedSource::Ready)
            .map_err(|err| err.to_string()),
        ImportSource::BitwardenCsv => import_bitwarden_csv(&text)
            .map(ProcessedSource::Ready)
            .map_err(|err| err.to_string()),
        ImportSource::OnePasswordCsv => import_1password_csv(&text)
            .map(ProcessedSource::Ready)
            .map_err(|err| err.to_string()),
        ImportSource::AgentVaultJson => import_vault_json(&text)
            .map(ProcessedSource::Ready)
            .map_err(|err| err.to_string()),
        ImportSource::GenericCsv => {
            let preview = preview_csv(&text, 5).map_err(|err| err.to_string())?;
            let mapping = CsvMapping::detect(&preview.headers);
            Ok(ProcessedSource::Csv {
                text,
                preview,
                mapping,
            })
        }
    }
}

const MAPPING_FIELDS: usize = 9;

fn mapping_label(index: usize) -> &'static str {
    match index {
        0 => t("Título (obligatorio)", "Title (required)"),
        1 => t("Tipo (login/nota)", "Type (login/note)"),
        2 => t("Usuario", "Username"),
        3 => t("Contraseña / secreto", "Password / secret"),
        4 => t("URL", "URL"),
        5 => t("TOTP", "TOTP"),
        6 => t("Notas", "Notes"),
        7 => t("Favorito", "Favorite"),
        _ => t("Etiquetas", "Tags"),
    }
}

fn mapping_value(mapping: &CsvMapping, index: usize) -> Option<usize> {
    match index {
        0 => mapping.title,
        1 => mapping.kind,
        2 => mapping.username,
        3 => mapping.secret,
        4 => mapping.url,
        5 => mapping.totp,
        6 => mapping.notes,
        7 => mapping.favorite,
        _ => mapping.tags,
    }
}

fn set_mapping_value(mapping: &mut CsvMapping, index: usize, value: Option<usize>) {
    match index {
        0 => mapping.title = value,
        1 => mapping.kind = value,
        2 => mapping.username = value,
        3 => mapping.secret = value,
        4 => mapping.url = value,
        5 => mapping.totp = value,
        6 => mapping.notes = value,
        7 => mapping.favorite = value,
        _ => mapping.tags = value,
    }
}

impl AppView {
    pub(crate) fn open_import_wizard(&mut self, cx: &mut Context<Self>) {
        if self.screen != super::Screen::Unlocked {
            return;
        }
        self.import_wizard = Some(ImportWizardState::default());
        self.active_field = None;
        cx.notify();
    }

    pub(crate) fn close_import_wizard(&mut self, cx: &mut Context<Self>) {
        self.import_wizard = None;
        cx.notify();
    }

    pub(crate) fn begin_import_choice(&mut self, source: ImportSource, cx: &mut Context<Self>) {
        if let Some(wizard) = self.import_wizard.as_mut() {
            if wizard.busy {
                return;
            }
            wizard.source = Some(source);
            wizard.busy = true;
            wizard.error = None;
            wizard.result = None;
            wizard.preview = None;
            wizard.open_field = None;
        }
        cx.notify();
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(SharedString::from(t(
                "Selecciona un archivo para importar",
                "Choose a file to import",
            ))),
        });
        cx.spawn(async move |this, cx| {
            let selection = receiver.await;
            let path = match selection {
                Ok(Ok(Some(mut paths))) => paths.pop(),
                Ok(Ok(None)) => {
                    this.update(cx, |app, cx| {
                        if let Some(wizard) = app.import_wizard.as_mut() {
                            wizard.busy = false;
                            wizard.source = None;
                        }
                        cx.notify();
                    })
                    .ok();
                    return;
                }
                Ok(Err(err)) => {
                    this.update(cx, |app, cx| {
                        if let Some(wizard) = app.import_wizard.as_mut() {
                            wizard.busy = false;
                            wizard.error = Some(err.to_string());
                        }
                        cx.notify();
                    })
                    .ok();
                    return;
                }
                Err(err) => {
                    this.update(cx, |app, cx| {
                        if let Some(wizard) = app.import_wizard.as_mut() {
                            wizard.busy = false;
                            wizard.error = Some(err.to_string());
                        }
                        cx.notify();
                    })
                    .ok();
                    return;
                }
            };
            let Some(path) = path else {
                return;
            };
            let processed = cx
                .background_executor()
                .spawn(async move { process_source(source, &path) })
                .await;
            this.update(cx, |app, cx| {
                let Some(wizard) = app.import_wizard.as_mut() else {
                    return;
                };
                wizard.busy = false;
                match processed {
                    Ok(ProcessedSource::Ready(result)) => {
                        wizard.result = Some(result);
                    }
                    Ok(ProcessedSource::Csv {
                        text,
                        preview,
                        mapping,
                    }) => {
                        wizard.csv_text = text;
                        wizard.preview = Some(preview);
                        wizard.mapping = mapping;
                    }
                    Err(err) => wizard.error = Some(err),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn submit_csv_mapping(&mut self, cx: &mut Context<Self>) {
        let Some(wizard) = self.import_wizard.as_mut() else {
            return;
        };
        if wizard.busy {
            return;
        }
        if wizard.mapping.title.is_none() {
            wizard.error = Some(
                t(
                    "Selecciona una columna para el título.",
                    "Select a column for the title.",
                )
                .to_string(),
            );
            cx.notify();
            return;
        }
        let text = wizard.csv_text.clone();
        let mapping = wizard.mapping.clone();
        match import_csv_with_mapping(&text, &mapping) {
            Ok(result) => {
                wizard.result = Some(result);
                wizard.error = None;
            }
            Err(err) => wizard.error = Some(err.to_string()),
        }
        cx.notify();
    }

    pub(crate) fn confirm_import(&mut self, cx: &mut Context<Self>) {
        let Some(wizard) = self.import_wizard.as_mut() else {
            return;
        };
        let Some(result) = wizard.result.take() else {
            return;
        };
        let drafts = result.drafts;
        let count = drafts.len();
        let mut imported = 0usize;
        let mut failed = 0usize;
        let mut save_error = None;
        if let Some(session) = self.session.as_mut() {
            for draft in drafts {
                match session.add_item(draft) {
                    Ok(_) => imported += 1,
                    Err(_) => failed += 1,
                }
            }
            if imported > 0
                && let Err(err) = session.save()
            {
                save_error = Some(super::friendly_error(&err));
            }
        }
        self.import_wizard = None;
        if imported > 0 {
            self.selected_filter = super::Filter::All;
            self.site_icons.failed.clear();
            self.queue_site_icons(cx);
        }
        if let Some(err) = save_error {
            self.show_toast(err, cx);
        } else if failed > 0 {
            self.show_toast(
                t_fmt!(
                    "Importados {} elementos · {} fallidos.",
                    "Imported {} items · {} failed.",
                    imported,
                    failed
                ),
                cx,
            );
        } else {
            self.show_toast(
                t_fmt!("Importados {} elementos.", "Imported {} items.", count),
                cx,
            );
        }
        cx.notify();
    }

    pub(crate) fn export_vault_dialog(&mut self, as_csv: bool, cx: &mut Context<Self>) {
        if self.screen != super::Screen::Unlocked || self.session.is_none() {
            return;
        }
        let suggested = if as_csv {
            "agentvault-export.csv"
        } else {
            "agentvault-export.json"
        };
        let directory = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let receiver = cx.prompt_for_new_path(&directory, Some(suggested));
        cx.spawn(async move |this, cx| {
            let selection = receiver.await;
            let path = match selection {
                Ok(Ok(Some(path))) => path,
                Ok(Ok(None)) => return,
                Ok(Err(err)) => {
                    this.update(cx, |app, cx| {
                        app.show_toast(
                            t_fmt!(
                                "No se pudo abrir el diálogo: {}",
                                "Could not open the dialog: {}",
                                err
                            ),
                            cx,
                        );
                    })
                    .ok();
                    return;
                }
                Err(err) => {
                    this.update(cx, |app, cx| {
                        app.show_toast(
                            t_fmt!(
                                "No se pudo abrir el diálogo: {}",
                                "Could not open the dialog: {}",
                                err
                            ),
                            cx,
                        );
                    })
                    .ok();
                    return;
                }
            };
            let exported = this.update(cx, |app, _| {
                let vault = app.session.as_ref()?.vault().clone();
                Some(if as_csv {
                    export_csv(&vault)
                } else {
                    export_vault_json(&vault)
                })
            });
            let Ok(Some(output)) = exported else {
                return;
            };
            let result = cx
                .background_executor()
                .spawn(async move {
                    output
                        .map_err(|err| err.to_string())
                        .and_then(|text| std::fs::write(&path, text).map_err(|err| err.to_string()))
                })
                .await;
            this.update(cx, |app, cx| match result {
                Ok(()) => app.show_toast(
                    t(
                        "Exportado · contiene secretos en texto plano, guárdalo de forma segura.",
                        "Exported · it contains plaintext secrets, store it safely.",
                    ),
                    cx,
                ),
                Err(err) => app.show_toast(
                    t_fmt!("No se pudo exportar: {}", "Could not export: {}", err),
                    cx,
                ),
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn render_import_wizard(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(wizard) = self.import_wizard.as_ref() else {
            return div().into_any_element();
        };
        let body: AnyElement = if let Some(result) = wizard.result.as_ref() {
            self.render_import_ready(result, cx)
        } else if let Some(preview) = wizard.preview.as_ref() {
            self.render_csv_mapping(wizard, preview, cx)
        } else {
            self.render_import_choose(wizard, cx)
        };

        let card = div()
            .id("import-wizard-card")
            .w_full()
            .max_w(px(660.0))
            .max_h(px((self.viewport_height - 56.0).max(420.0)))
            .flex()
            .flex_col()
            .rounded(px(24.0))
            .bg(theme::card_gradient())
            .border_1()
            .border_color(theme::tint(0.10))
            .shadow(theme::shadow_modal())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .px(px(24.0))
                    .py(px(18.0))
                    .border_b_1()
                    .border_color(theme::tint(0.06))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(38.0))
                                    .rounded(px(12.0))
                                    .bg(theme::alpha(theme::mint(), 0.11))
                                    .border_1()
                                    .border_color(theme::alpha(theme::mint(), 0.22))
                                    .child(components::icon(
                                        "icons/plus.svg",
                                        18.0,
                                        rgb(theme::mint()),
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.0))
                                    .child(
                                        div()
                                            .text_size(px(18.0))
                                            .font_weight(theme::WEIGHT_SEMIBOLD)
                                            .text_color(rgb(theme::text()))
                                            .child(t("Importar datos", "Import data")),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(rgb(theme::muted()))
                                            .child(t(
                                                "1PUX, Bitwarden, 1Password, AgentVault o CSV con mapeo",
                                                "1PUX, Bitwarden, 1Password, AgentVault or mapped CSV",
                                            )),
                                    ),
                            ),
                    )
                    .child(components::icon_button(
                        "import-close",
                        "icons/close.svg",
                        16.0,
                        rgb(theme::muted()),
                        cx.listener(|this, _, _, cx| this.close_import_wizard(cx)),
                    )),
            )
            .child(body);

        div()
            .id("import-backdrop")
            .occlude()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .px(px(16.0))
            .bg(theme::scrim(0.74))
            .on_click(cx.listener(|this, _, _, cx| this.close_import_wizard(cx)))
            .child(card)
            .into_any_element()
    }

    fn render_import_choose(
        &self,
        wizard: &ImportWizardState,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let error = wizard.error.as_ref().map(|error| {
            div()
                .px(px(14.0))
                .py(px(10.0))
                .rounded(px(12.0))
                .bg(theme::alpha(theme::danger(), 0.10))
                .border_1()
                .border_color(theme::alpha(theme::danger(), 0.25))
                .text_size(px(12.0))
                .text_color(rgb(theme::danger_soft()))
                .child(error.clone())
        });
        let rows: Vec<AnyElement> = ImportSource::ALL
            .iter()
            .map(|source| {
                let source = *source;
                let busy = wizard.busy && wizard.source == Some(source);
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .px(px(14.0))
                    .py(px(12.0))
                    .rounded(px(13.0))
                    .bg(theme::tint(0.03))
                    .border_1()
                    .border_color(theme::tint(0.07))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(theme::WEIGHT_SEMIBOLD)
                                    .text_color(rgb(theme::text()))
                                    .child(source.label()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(rgb(theme::muted()))
                                    .child(source.description()),
                            ),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("import-source-{}", source.id())))
                            .role(gpui::Role::Button)
                            .aria_label(source.label())
                            .px(px(11.0))
                            .py(px(6.0))
                            .rounded(px(9.0))
                            .bg(theme::alpha(theme::mint(), 0.12))
                            .border_1()
                            .border_color(theme::alpha(theme::mint(), 0.25))
                            .text_size(px(11.0))
                            .font_weight(theme::WEIGHT_SEMIBOLD)
                            .text_color(rgb(theme::mint()))
                            .cursor_pointer()
                            .hover(|style| style.bg(theme::alpha(theme::mint(), 0.18)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.begin_import_choice(source, cx)
                            }))
                            .child(if busy {
                                t("Leyendo…", "Reading…")
                            } else {
                                t("Elegir archivo", "Choose file")
                            }),
                    )
                    .into_any_element()
            })
            .collect();
        div()
            .id("import-scroll")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .px(px(24.0))
            .py(px(18.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .when_some(error, |element, error| element.child(error))
            .children(rows)
            .child(
                div()
                    .pt(px(4.0))
                    .text_size(px(11.0))
                    .line_height(px(16.0))
                    .text_color(rgb(theme::muted()))
                    .child(t(
                        "Los archivos se leen solo en tu equipo; nada se envía a la red. Los elementos se guardarán cifrados al confirmar.",
                        "Files are read on your device only; nothing is uploaded. Items are stored encrypted when you confirm.",
                    )),
            )
            .into_any_element()
    }

    fn render_csv_mapping(
        &self,
        wizard: &ImportWizardState,
        preview: &CsvPreview,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let sample = preview.rows.first();
        let mut rows: Vec<AnyElement> = Vec::new();
        for field_index in 0..MAPPING_FIELDS {
            let selected = mapping_value(&wizard.mapping, field_index);
            let selected_label = selected
                .and_then(|index| preview.headers.get(index))
                .cloned()
                .unwrap_or_else(|| t("Sin asignar", "Not mapped").to_string());
            let sample_value = selected
                .and_then(|index| sample.and_then(|row| row.get(index)))
                .map(|value| {
                    if field_index == 3 {
                        "••••••".to_string()
                    } else if value.chars().count() > 40 {
                        format!("{}…", value.chars().take(40).collect::<String>())
                    } else {
                        value.clone()
                    }
                });
            let open = wizard.open_field == Some(field_index);
            let mut row = div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .px(px(12.0))
                .py(px(9.0))
                .rounded(px(12.0))
                .bg(theme::tint(0.03))
                .border_1()
                .border_color(theme::tint(0.07));
            row = row.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .flex_1()
                            .min_w(px(0.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(theme::WEIGHT_SEMIBOLD)
                                    .text_color(rgb(theme::text_soft()))
                                    .child(mapping_label(field_index)),
                            )
                            .when_some(sample_value, |element, value| {
                                element.child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(rgb(theme::faint()))
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .child(value),
                                )
                            }),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("import-map-{field_index}")))
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded(px(8.0))
                            .bg(theme::tint(0.05))
                            .border_1()
                            .border_color(if field_index == 0 && selected.is_none() {
                                theme::alpha(theme::danger(), 0.5)
                            } else {
                                theme::tint(0.08)
                            })
                            .text_size(px(11.0))
                            .font_weight(theme::WEIGHT_SEMIBOLD)
                            .text_color(rgb(theme::text()))
                            .cursor_pointer()
                            .hover(|style| style.bg(theme::tint(0.09)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(wizard) = this.import_wizard.as_mut() {
                                    wizard.open_field = if wizard.open_field == Some(field_index) {
                                        None
                                    } else {
                                        Some(field_index)
                                    };
                                }
                                cx.notify();
                            }))
                            .child(selected_label),
                    ),
            );
            if open {
                let mut options: Vec<AnyElement> = Vec::new();
                options.push(map_option(
                    format!("import-map-{field_index}-none"),
                    t("Sin asignar", "Not mapped").to_string(),
                    selected.is_none(),
                    cx.listener(move |this, _, _, cx| {
                        if let Some(wizard) = this.import_wizard.as_mut() {
                            set_mapping_value(&mut wizard.mapping, field_index, None);
                            wizard.open_field = None;
                            wizard.error = None;
                        }
                        cx.notify();
                    }),
                ));
                for (header_index, header) in preview.headers.iter().enumerate() {
                    let label = header.clone();
                    options.push(map_option(
                        format!("import-map-{field_index}-{header_index}"),
                        label,
                        selected == Some(header_index),
                        cx.listener(move |this, _, _, cx| {
                            if let Some(wizard) = this.import_wizard.as_mut() {
                                set_mapping_value(
                                    &mut wizard.mapping,
                                    field_index,
                                    Some(header_index),
                                );
                                wizard.open_field = None;
                                wizard.error = None;
                            }
                            cx.notify();
                        }),
                    ));
                }
                row = row.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .mt(px(2.0))
                        .children(options),
                );
            }
            rows.push(row.into_any_element());
        }
        let error = wizard.error.as_ref().map(|error| {
            div()
                .text_size(px(11.5))
                .text_color(rgb(theme::danger_soft()))
                .child(error.clone())
        });
        let total = preview.total_rows;
        div()
            .id("import-mapping-scroll")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .px(px(24.0))
            .py(px(16.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(rgb(theme::muted()))
                    .child(t_fmt!(
                        "{} filas detectadas · {} columnas. Asigna las columnas necesarias.",
                        "{} rows detected · {} columns. Map the required columns.",
                        total,
                        preview.headers.len()
                    )),
            )
            .children(rows)
            .when_some(error, |element, error| element.child(error))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .pt(px(8.0))
                    .child(components::ghost_button(
                        "import-back",
                        t("Volver", "Back"),
                        cx.listener(|this, _, _, cx| {
                            if let Some(wizard) = this.import_wizard.as_mut() {
                                wizard.preview = None;
                                wizard.csv_text.clear();
                                wizard.open_field = None;
                                wizard.error = None;
                            }
                            cx.notify();
                        }),
                    ))
                    .child(div().w(px(180.0)).child(components::primary_button(
                        "import-mapping-submit",
                        t("Continuar", "Continue"),
                        Some("icons/check.svg"),
                        wizard.mapping.title.is_some() && !wizard.busy,
                        wizard.busy,
                        cx.listener(|this, _, _, cx| this.submit_csv_mapping(cx)),
                    ))),
            )
            .into_any_element()
    }

    fn render_import_ready(&self, result: &ImportResult, cx: &mut Context<Self>) -> AnyElement {
        let preview: Vec<AnyElement> = result
            .drafts
            .iter()
            .take(10)
            .map(draft_preview_row)
            .collect();
        let warnings: Vec<AnyElement> = result
            .warnings
            .iter()
            .take(4)
            .map(|warning| {
                div()
                    .text_size(px(10.5))
                    .text_color(rgb(theme::amber()))
                    .child(format!("• {warning}"))
                    .into_any_element()
            })
            .collect();
        let count = result.drafts.len();
        div()
            .id("import-ready-scroll")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .px(px(24.0))
            .py(px(16.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .text_size(px(13.0))
                    .font_weight(theme::WEIGHT_SEMIBOLD)
                    .text_color(rgb(theme::text()))
                    .child(t_fmt!(
                        "{} elementos listos para importar",
                        "{} items ready to import",
                        count
                    )),
            )
            .when(result.skipped > 0, |element| {
                element.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(rgb(theme::amber()))
                        .child(t_fmt!(
                            "{} elementos omitidos",
                            "{} items skipped",
                            result.skipped
                        )),
                )
            })
            .children(preview)
            .when(!warnings.is_empty(), |element| {
                element.child(div().flex().flex_col().gap(px(3.0)).children(warnings))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .pt(px(8.0))
                    .child(components::ghost_button(
                        "import-ready-cancel",
                        t("Cancelar", "Cancel"),
                        cx.listener(|this, _, _, cx| this.close_import_wizard(cx)),
                    ))
                    .child(div().w(px(200.0)).child(components::primary_button(
                        "import-ready-confirm",
                        t_fmt!("Importar {} elementos", "Import {} items", count),
                        Some("icons/check.svg"),
                        count > 0,
                        false,
                        cx.listener(|this, _, _, cx| this.confirm_import(cx)),
                    ))),
            )
            .into_any_element()
    }
}

fn map_option(
    id: impl Into<SharedString>,
    label: String,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id.into())
        .role(gpui::Role::Button)
        .aria_label(label.clone())
        .aria_selected(active)
        .w_full()
        .px(px(10.0))
        .py(px(6.0))
        .rounded(px(8.0))
        .bg(if active {
            theme::alpha(theme::mint(), 0.12)
        } else {
            theme::tint(0.03)
        })
        .border_1()
        .border_color(if active {
            theme::alpha(theme::mint(), 0.25)
        } else {
            theme::tint(0.06)
        })
        .text_size(px(11.0))
        .text_color(rgb(if active {
            theme::mint()
        } else {
            theme::text_soft()
        }))
        .cursor_pointer()
        .hover(|style| style.bg(theme::tint(0.08)))
        .on_click(on_click)
        .child(label)
        .into_any_element()
}

fn draft_preview_row(draft: &ItemDraft) -> AnyElement {
    let kind = draft.data.kind();
    div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .px(px(12.0))
        .py(px(8.0))
        .rounded(px(11.0))
        .bg(theme::tint(0.03))
        .border_1()
        .border_color(theme::tint(0.06))
        .child(components::kind_tile(kind, 28.0))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_size(px(12.0))
                .font_weight(theme::WEIGHT_SEMIBOLD)
                .text_color(rgb(theme::text()))
                .whitespace_nowrap()
                .text_ellipsis()
                .child(draft.title.clone()),
        )
        .child(
            div()
                .text_size(px(10.5))
                .text_color(rgb(theme::muted()))
                .child(theme::kind_label(kind)),
        )
        .into_any_element()
}
