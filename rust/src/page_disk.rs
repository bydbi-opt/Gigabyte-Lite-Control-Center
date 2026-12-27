//! Disk page: read-only drive health, NVMe SMART data, volumes and activity.

use egui::{Align, Color32, Layout, Ui};

use crate::disk::{DiskHealthLevel, DiskInfo, DiskSnapshot};
use crate::ui_app::{format_bytes, App};
use crate::ui_theme::*;
use crate::ui_widgets::*;

fn health_style(level: DiskHealthLevel) -> (Color32, Color32) {
    match level {
        DiskHealthLevel::Good => (GREEN, GREEN_SOFT),
        DiskHealthLevel::Warning => (YELLOW, YELLOW_SOFT),
        DiskHealthLevel::Critical => (RED, RED_SOFT),
        DiskHealthLevel::Unknown => (MUTED, SURFACE),
    }
}

fn health_label(app: &App, level: DiskHealthLevel) -> &'static str {
    match level {
        DiskHealthLevel::Good => app.tr("disk_health_good"),
        DiskHealthLevel::Warning => app.tr("disk_health_warning"),
        DiskHealthLevel::Critical => app.tr("disk_health_critical"),
        DiskHealthLevel::Unknown => app.tr("disk_health_unavailable"),
    }
}

fn counter(v: &crate::disk::WideCounter) -> String {
    format!("{:.0}", v.to_f64())
}

impl App {
    pub fn page_disk(&mut self, ui: &mut Ui) {
        let snap: DiskSnapshot = self.disk_snapshot.lock().map(|d| d.clone()).unwrap_or_default();

        // Read-only notice.
        ui.horizontal(|ui| {
            pill(ui, self.tr("disk_readonly"), GREEN, GREEN_SOFT);
        });
        ui.add_space(8.0);

        if snap.disks.is_empty() {
            card(ui, |ui| {
                section_title(ui, self.tr("disk_no_drives"));
                muted(ui, self.tr("disk_refresh_hint"));
                for e in &snap.errors {
                    ui.label(normal(e, 12.0, RED));
                }
            });
            return;
        }

        if self.selected_disk >= snap.disks.len() {
            self.selected_disk = 0;
        }

        // Drive selector.
        section_title(ui, self.tr("disk_select"));
        let mut selected: Option<usize> = None;
        ui.horizontal_wrapped(|ui| {
            for (i, d) in snap.disks.iter().enumerate() {
                let text = format!("{} · {}", d.display_name(), format_bytes(d.size_bytes as f64));
                if list_row(ui, 280.0, self.selected_disk == i, &text, None).clicked() {
                    selected = Some(i);
                }
            }
        });
        if let Some(i) = selected {
            self.selected_disk = i;
        }
        ui.add_space(10.0);

        let disk: &DiskInfo = &snap.disks[self.selected_disk];
        let level = disk.health_level();
        let (hfg, hbg) = health_style(level);

        // Drive summary.
        card(ui, |ui| {
            ui.horizontal(|ui| {
                section_title(ui, &disk.display_name());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    pill(ui, health_label(self, level), hfg, hbg);
                });
            });
            kv_row(ui, self.tr("disk_capacity"), &format_bytes(disk.size_bytes as f64));
            kv_row(ui, self.tr("disk_interface"), if disk.bus_type.is_empty() { "—" } else { &disk.bus_type });
            kv_row(ui, self.tr("disk_firmware"), if disk.firmware.is_empty() { "—" } else { &disk.firmware });
            kv_row(ui, self.tr("disk_serial"), if disk.serial.is_empty() { "—" } else { &disk.serial });
            kv_row(ui, self.tr("disk_windows_status"), if disk.windows_status.is_empty() { "—" } else { &disk.windows_status });
            kv_row(ui, self.tr("disk_health"), health_label(self, level));
        });
        ui.add_space(10.0);

        // NVMe SMART / health.
        if disk.smart.available {
            let s = &disk.smart;
            card(ui, |ui| {
                section_title(ui, self.tr("disk_nvme_health"));
                ui.add_space(4.0);
                ui.columns(2, |cols| {
                    kv_row(&mut cols[0], self.tr("disk_temperature"), &format!("{} °C", s.temperature_c));
                    kv_row(&mut cols[0], self.tr("disk_life_remaining"), &format!("{}%", (100 - s.percentage_used).clamp(0, 100)));
                    kv_row(&mut cols[0], self.tr("disk_available_spare"), &format!("{}%", s.available_spare));
                    kv_row(&mut cols[0], self.tr("disk_spare_threshold"), &format!("{}%", s.available_spare_threshold));
                    kv_row(&mut cols[0], self.tr("disk_percentage_used"), &format!("{}%", s.percentage_used));
                    kv_row(&mut cols[0], self.tr("disk_data_read"), &format_bytes(s.data_read_bytes()));
                    kv_row(&mut cols[0], self.tr("disk_data_written"), &format_bytes(s.data_written_bytes()));
                    kv_row(&mut cols[0], self.tr("disk_power_on_hours"), &counter(&s.power_on_hours));
                    kv_row(&mut cols[0], self.tr("disk_power_cycles"), &counter(&s.power_cycles));

                    kv_row(&mut cols[1], self.tr("disk_unsafe_shutdowns"), &counter(&s.unsafe_shutdowns));
                    kv_row(&mut cols[1], self.tr("disk_media_errors"), &counter(&s.media_errors));
                    kv_row(&mut cols[1], self.tr("disk_error_log"), &counter(&s.error_log_entries));
                    kv_row(&mut cols[1], self.tr("disk_critical_warning"), &format!("0x{:02X}", s.critical_warning));
                    kv_row(&mut cols[1], self.tr("disk_controller_busy"), &format!("{} min", counter(&s.controller_busy_minutes)));
                    kv_row(&mut cols[1], self.tr("disk_warning_temp_time"), &format!("{} min", s.warning_temp_minutes));
                    kv_row(&mut cols[1], self.tr("disk_critical_temp_time"), &format!("{} min", s.critical_temp_minutes));
                    kv_row(&mut cols[1], self.tr("disk_host_reads"), &counter(&s.host_read_commands));
                    kv_row(&mut cols[1], self.tr("disk_host_writes"), &counter(&s.host_write_commands));
                });
            });
        } else {
            card(ui, |ui| {
                section_title(ui, self.tr("disk_smart_unavailable"));
                let hint = self
                    .tr("disk_smart_unavailable_hint")
                    .replacen("{}", if disk.windows_status.is_empty() { "—" } else { &disk.windows_status }, 1);
                muted(ui, &hint);
            });
        }
        ui.add_space(10.0);

        // Volumes.
        card(ui, |ui| {
            section_title(ui, self.tr("disk_volumes"));
            if disk.volumes.is_empty() {
                muted(ui, self.tr("disk_no_volumes"));
            } else {
                for v in &disk.volumes {
                    let pct = v.used_percent();
                    let title = if v.label.is_empty() {
                        format!("{}:", v.letter)
                    } else {
                        format!("{}: {} ({})", v.letter, v.label, v.file_system)
                    };
                    ui.horizontal(|ui| {
                        ui.label(strong(title, 13.5, TEXT));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(normal(
                                format!("{} {} · {} {}", format_bytes(v.used_bytes() as f64), self.tr("disk_used"), format_bytes(v.free_bytes as f64), self.tr("disk_free")),
                                12.0,
                                MUTED,
                            ));
                        });
                    });
                    let color = if pct >= 90.0 { RED } else if pct >= 75.0 { YELLOW } else { ACCENT };
                    progress_bar(ui, (pct / 100.0) as f32, color);
                    ui.add_space(6.0);
                }
            }
        });
        ui.add_space(10.0);

        // Activity.
        card(ui, |ui| {
            section_title(ui, self.tr("disk_activity_title"));
            if disk.perf.available {
                let p = &disk.perf;
                ui.horizontal(|ui| {
                    ui.label(normal(format!("{}: {}", self.tr("disk_read"), format_bytes(p.read_bytes_per_sec)), 13.0, TEXT));
                    ui.add_space(16.0);
                    ui.label(normal(format!("{}: {}", self.tr("disk_write"), format_bytes(p.write_bytes_per_sec)), 13.0, TEXT));
                    ui.add_space(16.0);
                    ui.label(normal(format!("{}: {:.0}%", self.tr("disk_active_time"), p.busy_percent), 13.0, MUTED));
                    ui.add_space(16.0);
                    ui.label(normal(format!("{}: {:.1}", self.tr("disk_avg_queue"), p.queue_length), 13.0, MUTED));
                });
                ui.add_space(4.0);
                progress_bar(ui, (p.busy_percent / 100.0) as f32, BLUE);
            } else {
                muted(ui, self.tr("disk_no_perf"));
            }
            ui.add_space(4.0);
            muted(ui, self.tr("disk_refresh_hint"));
        });
    }
}
