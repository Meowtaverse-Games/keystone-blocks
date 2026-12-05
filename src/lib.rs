mod code;
mod colorizer;
mod renderer;
mod rhai;

mod structs;
mod sync;
mod text;
mod utils;
use std::collections::HashSet;

use bevy::prelude::*;
use bevy_egui::egui::{self, Color32};
use code::*;
pub use code::{CodeInspection, CodeLanguage, inspect_code};
use colorizer::colors;
use keystone_lang::{Callee, Direction, Expr, Op, Statement, TypeContext, UnaryOp};
use renderer as render;
pub use structs::VplState;
use structs::*;
pub use sync::CodeSyncStatus;
pub use text::{ENGLISH, English, Message, Texts};
use utils::*;

pub struct VisualProgrammingPlugin;
impl Plugin for VisualProgrammingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<VplState>();
    }
}

pub fn show_vpl_contents(ui: &mut egui::Ui, state: &mut VplState) {
    show_vpl_contents_in(ui, state, &English);
}

pub fn show_vpl_contents_in(ui: &mut egui::Ui, state: &mut VplState, texts: &dyn Texts) {
    state.type_ctx = TypeContext::new();
    let cx = BlockContext {
        type_ctx: state.type_ctx.clone(),
        language: state.language,
        texts,
    };

    let rect = ui.available_rect_before_wrap().intersect(ui.clip_rect());
    let available = rect.size();

    if available.x < available.y {
        show_stacked(ui, rect, state, &cx);
    } else {
        show_side_by_side(ui, rect, state, &cx);
    }
}

fn show_side_by_side(ui: &mut egui::Ui, rect: egui::Rect, state: &mut VplState, cx: &BlockContext) {
    let available = rect.size();
    let width_id = ui.make_persistent_id("vpl_palette_width");
    let measured = ui.data(|d| d.get_temp::<f32>(width_id));
    let palette_width = measured
        .map_or(available.x * 0.35, |w| w + PALETTE_EXTRA_WIDTH)
        .min(available.x * 0.5);

    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Min)),
        |ui| {
            let content_width = ui
                .allocate_ui_with_layout(
                    egui::vec2(palette_width, available.y),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(palette_width);
                        render_palette_panel(
                            ui,
                            &mut state.blocks,
                            state.allowed_commands.as_ref(),
                            cx,
                            false,
                        )
                    },
                )
                .inner;
            ui.data_mut(|d| d.insert_temp(width_id, content_width));

            ui.separator();

            ui.vertical(|ui| {
                render_program_panel(ui, &mut state.blocks, state.allowed_commands.as_ref(), cx);
            });
        },
    );
}

fn show_stacked(ui: &mut egui::Ui, rect: egui::Rect, state: &mut VplState, cx: &BlockContext) {
    let ratio_id = ui.make_persistent_id("vpl_stacked_palette_ratio");
    let ratio = ui
        .data(|d| d.get_temp::<f32>(ratio_id))
        .unwrap_or(STACKED_PALETTE_HEIGHT_RATIO);
    let max_palette_height =
        (rect.height() - STACKED_MIN_HEIGHT - SPLITTER_HEIGHT).max(STACKED_MIN_HEIGHT);
    let palette_height = (rect.height() * ratio).clamp(STACKED_MIN_HEIGHT, max_palette_height);

    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(rect.width(), palette_height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(rect.width());
                    ui.set_height(palette_height);
                    render_palette_panel(
                        ui,
                        &mut state.blocks,
                        state.allowed_commands.as_ref(),
                        cx,
                        true,
                    );
                },
            );

            let splitter = horizontal_splitter(ui, rect.width());
            if splitter.dragged() {
                let new_height = palette_height + splitter.drag_delta().y;
                ui.data_mut(|d| d.insert_temp(ratio_id, new_height / rect.height()));
            }

            render_program_panel(ui, &mut state.blocks, state.allowed_commands.as_ref(), cx);
        },
    );
}

fn horizontal_splitter(ui: &mut egui::Ui, width: f32) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, SPLITTER_HEIGHT), egui::Sense::drag());
    let response = response.on_hover_cursor(egui::CursorIcon::ResizeVertical);

    let visuals = ui.style().interact(&response);
    let stroke = if response.hovered() || response.dragged() {
        visuals.fg_stroke
    } else {
        ui.visuals().widgets.noninteractive.bg_stroke
    };
    let painter = ui.painter();
    painter.hline(rect.x_range(), rect.center().y, stroke);

    let grip = egui::Rect::from_center_size(rect.center(), egui::vec2(36.0, 4.0));
    painter.rect_filled(grip, egui::CornerRadius::same(2), visuals.fg_stroke.color);

    response
}

const STACKED_PALETTE_HEIGHT_RATIO: f32 = 0.4;
const STACKED_MIN_HEIGHT: f32 = 80.0;
const SPLITTER_HEIGHT: f32 = 12.0;

pub fn show_vpl_for_code(
    ui: &mut egui::Ui,
    state: &mut VplState,
    source_id: usize,
    code: &mut String,
    allowed_commands: Option<&HashSet<String>>,
    language: CodeLanguage,
    texts: &dyn Texts,
) -> bool {
    state.language = language;
    if state.allowed_commands.as_ref() != allowed_commands {
        state.allowed_commands = allowed_commands.cloned();
    }
    state.sync_from_code(source_id, code);

    if let CodeSyncStatus::SyntaxError(message) = state.sync_status() {
        show_syntax_error(ui, &message.show(texts), texts);
        return false;
    }

    if let Some(message) = state.write_error() {
        show_write_error(ui, &message.show(texts), texts);
    }
    let disallowed = disallowed_in_program(&state.blocks, state.allowed_commands.as_ref());
    if !disallowed.is_empty() {
        show_disallowed_warning(ui, &disallowed, texts);
    }

    let had_error = state.write_error().is_some();
    show_vpl_contents_in(ui, state, texts);
    let written = state.write_back(code);
    if had_error != state.write_error().is_some() {
        ui.ctx().request_repaint();
    }
    written
}

fn show_write_error(ui: &mut egui::Ui, message: &str, texts: &dyn Texts) {
    ui.label(
        egui::RichText::new(text::show(texts, "vpl-write-error"))
            .color(colors::ERROR)
            .strong(),
    )
    .on_hover_text(egui::RichText::new(message).monospace());
    ui.add_space(4.0);
}

fn show_disallowed_warning(ui: &mut egui::Ui, commands: &[&str], texts: &dyn Texts) {
    let warning = Message::new("vpl-not-allowed-warning").with("commands", commands.join(", "));
    ui.label(
        egui::RichText::new(warning.show(texts))
            .color(colors::ERROR)
            .strong(),
    );
    ui.add_space(4.0);
}

fn show_syntax_error(ui: &mut egui::Ui, message: &str, texts: &dyn Texts) {
    ui.vertical(|ui| {
        ui.label(egui::RichText::new(text::show(texts, "vpl-syntax-error")).strong());
        ui.label(text::show(texts, "vpl-syntax-error-hint"));
        ui.add_space(6.0);
        egui::ScrollArea::vertical()
            .id_salt("vpl_syntax_error_scroll")
            .show(ui, |ui| {
                ui.label(egui::RichText::new(message).monospace().weak());
            });
    });
}

const PALETTE_EXTRA_WIDTH: f32 = 16.0;

pub fn generate_code_from_state(state: &VplState) -> String {
    generate_code(&state.blocks, state.language)
}

// pub fn generate(state: ) {
//     ui.separator();
//
//     state.generated_code = statements_to_string(&state.blocks, 0);
//     ui.heading("GENERATED CODE");
//     ui.code(&state.generated_code);
// }

#[derive(Clone)]
enum PaletteEntry {
    Section(&'static str),
    SubSection(&'static str),
    Stmt(Statement),
    Value(Option<&'static str>, Expr),
}

fn default_palette(allowed: Option<&HashSet<String>>, language: CodeLanguage) -> Vec<PaletteEntry> {
    use PaletteEntry::*;

    let touched = Expr::Call {
        callee: Callee::IsTouched,
        args: vec![],
    };
    let if_cond = if is_expr_allowed(&touched, allowed) {
        touched
    } else {
        Expr::Boolean(true)
    };

    let entries = vec![
        Stmt(Statement::Move(Expr::Direction(Direction::Right))),
        Stmt(Statement::Turn(Expr::Direction(Direction::Left))),
        Stmt(Statement::Dig(Expr::Direction(Direction::Up))),
        Stmt(Statement::Place(Expr::Direction(Direction::Down))),
        Stmt(Statement::Print(Expr::String("hello".to_string()))),
        Stmt(Statement::Sleep(Expr::Float(1.0))),
        Section("vpl-section-variables-events"),
        Stmt(Statement::Let("x".to_string(), Expr::Uint(1))),
        Stmt(Statement::Send(Expr::String("signal".to_string()))),
        Stmt(Statement::Receive(Expr::String("signal".to_string()))),
        Section("vpl-section-nest"),
        Stmt(Statement::If(if_cond.clone(), Vec::new(), None)),
        Stmt(Statement::If(if_cond, Vec::new(), Some(Vec::new()))),
        Stmt(Statement::Loop(Expr::Uint(3), Vec::new())),
        Stmt(Statement::While(Expr::Boolean(true), Vec::new())),
        Section("vpl-section-values"),
        SubSection("vpl-group-literals"),
        Value(Some("vpl-value-boolean"), Expr::Boolean(true)),
        Value(Some("vpl-value-number"), Expr::Uint(0)),
        Value(Some("vpl-value-float"), Expr::Float(0.0)),
        Value(Some("vpl-value-text"), Expr::String("hello".to_string())),
        Value(
            Some("vpl-value-direction"),
            Expr::Direction(Direction::Forward),
        ),
        SubSection("vpl-group-variables"),
        Value(Some("vpl-value-variable"), Expr::Var("x".to_string())),
        SubSection("vpl-group-operators"),
        Value(
            Some("vpl-value-math"),
            Expr::Binary {
                op: Op::Add,
                lhs: Box::new(Expr::Var("x".to_string())),
                rhs: Box::new(Expr::Uint(1)),
            },
        ),
        Value(
            Some("vpl-value-compare"),
            Expr::Binary {
                op: Op::Eq,
                lhs: Box::new(Expr::Var("x".to_string())),
                rhs: Box::new(Expr::Uint(0)),
            },
        ),
        Value(
            Some("vpl-value-logic"),
            Expr::Binary {
                op: Op::And,
                lhs: Box::new(Expr::Boolean(true)),
                rhs: Box::new(Expr::Boolean(true)),
            },
        ),
        Value(
            None,
            Expr::Unary {
                op: UnaryOp::Not,
                exp: Box::new(Expr::Boolean(true)),
            },
        ),
        SubSection("vpl-group-functions"),
        Value(
            None,
            Expr::Call {
                callee: Callee::Rand,
                args: vec![],
            },
        ),
        Value(
            None,
            Expr::Call {
                callee: Callee::Rand,
                args: vec![Box::new(Expr::Uint(10))],
            },
        ),
        Value(
            None,
            Expr::Call {
                callee: Callee::Rand,
                args: vec![Box::new(Expr::Uint(1)), Box::new(Expr::Uint(10))],
            },
        ),
        Value(
            None,
            Expr::Call {
                callee: Callee::IsTouched,
                args: vec![],
            },
        ),
        Value(
            None,
            Expr::Call {
                callee: Callee::IsEmpty,
                args: vec![Box::new(Expr::Direction(Direction::Forward))],
            },
        ),
    ];

    let entries = entries
        .into_iter()
        .filter(|entry| language != CodeLanguage::Rhai || in_rhai(entry))
        .map(|entry| match (language, entry) {
            (
                CodeLanguage::Rhai,
                Value(
                    caption,
                    Expr::Call {
                        callee: Callee::IsEmpty,
                        ..
                    },
                ),
            ) => Value(
                caption,
                Expr::Call {
                    callee: Callee::IsEmpty,
                    args: vec![Box::new(Expr::Direction(Direction::Right))],
                },
            ),
            (_, entry) => entry,
        })
        .filter(|entry| match entry {
            Stmt(stmt) => is_stmt_allowed(stmt, allowed),
            Value(_, expr) => is_expr_allowed(expr, allowed),
            Section(_) | SubSection(_) => true,
        });
    drop_empty_headings(entries.collect())
}

fn in_rhai(entry: &PaletteEntry) -> bool {
    !matches!(
        entry,
        PaletteEntry::Stmt(Statement::Turn(_))
            | PaletteEntry::Value(_, Expr::Direction(_))
            | PaletteEntry::Value(
                _,
                Expr::Call {
                    callee: Callee::Rand,
                    ..
                }
            )
    )
}

fn drop_empty_headings(entries: Vec<PaletteEntry>) -> Vec<PaletteEntry> {
    use PaletteEntry::*;

    let mut result: Vec<PaletteEntry> = Vec::with_capacity(entries.len());
    for entry in entries {
        match entry {
            Section(_) => {
                while matches!(result.last(), Some(Section(_) | SubSection(_))) {
                    result.pop();
                }
            }
            SubSection(_) => {
                if matches!(result.last(), Some(SubSection(_))) {
                    result.pop();
                }
            }
            Stmt(_) | Value(..) => {}
        }
        result.push(entry);
    }
    while matches!(result.last(), Some(Section(_) | SubSection(_))) {
        result.pop();
    }
    result
}

fn render_palette_panel(
    ui: &mut egui::Ui,
    blocks: &mut Vec<Statement>,
    allowed: Option<&HashSet<String>>,
    cx: &BlockContext,
    wrapped: bool,
) -> f32 {
    let mut allowed_key = allowed.map(|set| set.iter().cloned().collect::<Vec<_>>());
    if let Some(key) = &mut allowed_key {
        key.sort();
    }
    let entries_id = ui.make_persistent_id(("vpl_palette_entries", allowed_key, cx.language));
    let mut entries = ui
        .data(|d| d.get_temp::<Vec<PaletteEntry>>(entries_id))
        .unwrap_or_else(|| default_palette(allowed, cx.language));

    let item_width = ui
        .scope(|ui| {
            ui.visuals_mut().widgets.active.bg_fill = Color32::TRANSPARENT;
            ui.visuals_mut().widgets.inactive.bg_fill = Color32::TRANSPARENT;
            ui.visuals_mut().widgets.active.bg_stroke = egui::Stroke::NONE;
            ui.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::NONE;

            let (item_width, dropped) = ui.dnd_drop_zone::<DraggedBlock, _>(
                egui::Frame::NONE.fill(egui::Color32::TRANSPARENT),
                |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("left_palette_scroll")
                        .show(ui, |ui| {
                            let mut item_width: f32 = 0.0;

                            let mut idx = 0;
                            while idx < entries.len() {
                                match &entries[idx] {
                                    PaletteEntry::Section(key) => {
                                        ui.add_space(10.0);
                                        section_label(ui, &cx.text(key));
                                        idx += 1;
                                    }
                                    PaletteEntry::SubSection(key) => {
                                        ui.add_space(4.0);
                                        ui.label(egui::RichText::new(cx.text(key)).weak().small());
                                        idx += 1;
                                    }
                                    PaletteEntry::Stmt(_) | PaletteEntry::Value(..) => {
                                        let start = idx;
                                        while idx < entries.len()
                                            && matches!(
                                                entries[idx],
                                                PaletteEntry::Stmt(_) | PaletteEntry::Value(..)
                                            )
                                        {
                                            idx += 1;
                                        }
                                        let mut render_run = |ui: &mut egui::Ui| {
                                            for (offset, entry) in
                                                entries[start..idx].iter_mut().enumerate()
                                            {
                                                let entry_idx = start + offset;
                                                let width_id =
                                                    entries_id.with(("width", entry_idx));
                                                if wrapped
                                                    && let Some(prev_width) =
                                                        ui.data(|d| d.get_temp::<f32>(width_id))
                                                    && ui.cursor().min.x > ui.max_rect().min.x
                                                    && ui.available_size_before_wrap().x
                                                        < prev_width
                                                {
                                                    ui.end_row();
                                                }
                                                let width = render_palette_entry(
                                                    ui,
                                                    entry,
                                                    entries_id.with(entry_idx),
                                                    blocks,
                                                    cx,
                                                );
                                                ui.data_mut(|d| d.insert_temp(width_id, width));
                                                item_width = item_width.max(width);
                                            }
                                        };
                                        if wrapped {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.spacing_mut().item_spacing.y = 4.0;
                                                render_run(ui);
                                            });
                                        } else {
                                            render_run(ui);
                                        }
                                    }
                                }
                            }

                            // ui.add_space(20.0);
                            // if ui.button("🗑️ CLEAR ALL").clicked() {
                            //     blocks.clear();
                            // }

                            item_width
                        })
                        .inner
                },
            );
            if let Some(payload) = dropped
                && let DraggedBlock::MoveStatement { path } = payload.as_ref()
            {
                remove_statement_at_path(blocks, path);
            }
            item_width.inner
        })
        .inner;

    ui.data_mut(|d| d.insert_temp(entries_id, entries));
    item_width
}

fn render_palette_entry(
    ui: &mut egui::Ui,
    entry: &mut PaletteEntry,
    block_id: egui::Id,
    blocks: &mut Vec<Statement>,
    cx: &BlockContext,
) -> f32 {
    match entry {
        PaletteEntry::Stmt(stmt) => render::palette_block(ui, stmt, block_id, blocks, cx),
        PaletteEntry::Value(caption, expr) => {
            let caption = caption.map(|key| cx.text(key));
            render::palette_expr_block(ui, caption.as_deref(), expr, block_id, cx)
        }
        PaletteEntry::Section(_) | PaletteEntry::SubSection(_) => 0.0,
    }
}

fn section_label(ui: &mut egui::Ui, text: &str) {
    ui.separator();
    ui.label(egui::RichText::new(text).weak());
}

fn render_program_panel(
    ui: &mut egui::Ui,
    blocks: &mut Vec<Statement>,
    allowed: Option<&HashSet<String>>,
    cx: &BlockContext,
) {
    egui::ScrollArea::both()
        .id_salt("right_program_scroll")
        .show(ui, |ui| {
            let mut drop_target = None;

            render::block_list(ui, blocks, Vec::new(), &mut drop_target, cx, allowed);

            if let Some(target) = drop_target
                && let Some(marker) = target.marker
            {
                render::paint_drop_marker(ui, marker);

                if ui.input(|i| i.pointer.any_released())
                    && let Some(payload) = egui::DragAndDrop::take_payload::<DraggedBlock>(ui.ctx())
                {
                    apply_drop(blocks, payload.as_ref(), target);
                }
            }
        });
}

fn apply_drop(blocks: &mut Vec<Statement>, payload: &DraggedBlock, target: DropTarget) {
    match payload {
        DraggedBlock::NewStatement(stmt) => {
            insert_statement_at_path(blocks, &target.list_path, target.insert_idx, stmt.clone());
        }
        DraggedBlock::MoveStatement { path } => {
            handle_move_request(
                blocks,
                MoveRequest {
                    src_path: path.clone(),
                    target_path: target.list_path,
                    insert_idx: target.insert_idx,
                },
            );
        }
    }
}

fn handle_move_request(blocks: &mut Vec<Statement>, req: MoveRequest) {
    if let Some(moved_block) = remove_statement_at_path(blocks, &req.src_path) {
        let mut target_path = req.target_path;
        let mut insert_idx = req.insert_idx;

        if req.src_path.len() == target_path.len() + 1 && req.src_path.starts_with(&target_path) {
            let src_idx = *req.src_path.last().unwrap();
            if src_idx < insert_idx {
                insert_idx = insert_idx.saturating_sub(1);
            }
        } else {
            let src_depth = req.src_path.len();
            for i in 0..target_path.len().min(src_depth) {
                if req.src_path[..i] == target_path[..i] {
                    let src_idx = req.src_path[i];
                    let target_idx = target_path[i];

                    if i == src_depth - 1 {
                        if src_idx < target_idx && target_idx != ELSE_BRANCH {
                            target_path[i] -= 1;
                        }
                        break;
                    } else if src_idx != target_idx {
                        break;
                    }
                }
            }
        }

        insert_statement_at_path(blocks, &target_path, insert_idx, moved_block);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allowed(commands: &[&str]) -> HashSet<String> {
        commands.iter().map(|c| c.to_string()).collect()
    }

    fn palette_code(allowed: Option<&HashSet<String>>) -> Vec<String> {
        default_palette(allowed, CodeLanguage::Keystone)
            .into_iter()
            .filter_map(|entry| match entry {
                PaletteEntry::Stmt(stmt) => Some(statements_to_string(&[stmt], 0)),
                PaletteEntry::Value(_, expr) => Some(expr.to_code()),
                PaletteEntry::Section(_) | PaletteEntry::SubSection(_) => None,
            })
            .collect()
    }

    fn uses(code: &[String], word: &str) -> bool {
        code.iter().any(|c| c.contains(word))
    }

    fn mv(direction: Direction) -> Statement {
        Statement::Move(Expr::Direction(direction))
    }

    fn if_else_program() -> Vec<Statement> {
        vec![Statement::If(
            Expr::Boolean(true),
            vec![mv(Direction::Left), mv(Direction::Right)],
            Some(vec![mv(Direction::Up)]),
        )]
    }

    fn branches(blocks: &[Statement]) -> (&[Statement], &[Statement]) {
        let Statement::If(_, then_body, Some(else_body)) = &blocks[0] else {
            panic!("expected an if-else block, got {blocks:?}");
        };
        (then_body, else_body)
    }

    #[test]
    fn rhai_palette_offers_only_what_the_game_rhai_can_run() {
        let palette = default_palette(None, CodeLanguage::Rhai);
        let has = |pred: &dyn Fn(&PaletteEntry) -> bool| palette.iter().any(pred);
        assert!(!has(&|e| matches!(
            e,
            PaletteEntry::Stmt(Statement::Turn(_))
        )));
        assert!(!has(&|e| matches!(
            e,
            PaletteEntry::Value(_, Expr::Direction(_))
        )));
        assert!(!has(&|e| matches!(
            e,
            PaletteEntry::Value(
                _,
                Expr::Call {
                    callee: Callee::Rand,
                    ..
                }
            )
        )));
        assert!(has(&|e| matches!(
            e,
            PaletteEntry::Stmt(Statement::Move(_))
        )));

        for entry in &palette {
            let stmt = match entry {
                PaletteEntry::Stmt(stmt) => stmt.clone(),
                PaletteEntry::Value(_, expr) => Statement::Print(expr.clone()),
                PaletteEntry::Section(_) | PaletteEntry::SubSection(_) => continue,
            };
            let mut blocks = vec![Statement::Let("x".to_string(), Expr::Uint(0))];
            blocks.push(stmt);
            let code = generate_code(&blocks, CodeLanguage::Rhai);
            assert_eq!(
                parse_code(&code, CodeLanguage::Rhai).map(|p| p.statements),
                Ok(blocks),
                "palette entry can't be written as Rhai:\n{code}"
            );
        }
    }

    #[test]
    fn keystone_palette_is_unchanged_by_rhai_support() {
        let palette = default_palette(None, CodeLanguage::Keystone);
        assert!(
            palette
                .iter()
                .any(|e| matches!(e, PaletteEntry::Stmt(Statement::Turn(_))))
        );
        assert!(palette.iter().any(|e| matches!(
            e,
            PaletteEntry::Value(
                _,
                Expr::Call {
                    callee: Callee::Rand,
                    ..
                }
            )
        )));
    }

    #[test]
    fn palette_offers_if_with_and_without_else() {
        let palette = default_palette(None, CodeLanguage::Keystone);
        let ifs: Vec<_> = palette
            .iter()
            .filter_map(|entry| match entry {
                PaletteEntry::Stmt(Statement::If(_, _, else_body)) => Some(else_body.is_some()),
                _ => None,
            })
            .collect();
        assert_eq!(ifs, [false, true]);
    }

    #[test]
    fn blocks_can_be_inserted_into_and_removed_from_the_else_branch() {
        let mut blocks = if_else_program();
        insert_statement_at_path(&mut blocks, &[0, ELSE_BRANCH], 0, mv(Direction::Down));
        assert_eq!(
            branches(&blocks).1,
            [mv(Direction::Down), mv(Direction::Up)]
        );

        assert_eq!(
            remove_statement_at_path(&mut blocks, &[0, ELSE_BRANCH, 1]),
            Some(mv(Direction::Up))
        );
        assert_eq!(branches(&blocks).1, [mv(Direction::Down)]);
        assert_eq!(
            branches(&blocks).0.len(),
            2,
            "then-branch must be untouched"
        );
    }

    #[test]
    fn else_path_on_a_block_without_else_does_nothing() {
        let mut blocks = vec![Statement::Loop(Expr::Uint(1), vec![mv(Direction::Left)])];
        let before = blocks.clone();
        insert_statement_at_path(&mut blocks, &[0, ELSE_BRANCH], 0, mv(Direction::Down));
        assert_eq!(
            remove_statement_at_path(&mut blocks, &[0, ELSE_BRANCH, 0]),
            None
        );
        assert_eq!(blocks, before);
    }

    #[test]
    fn moving_from_then_to_else_keeps_the_else_branch_path() {
        let mut blocks = if_else_program();
        handle_move_request(
            &mut blocks,
            MoveRequest {
                src_path: vec![0, 0],
                target_path: vec![0, ELSE_BRANCH],
                insert_idx: 1,
            },
        );
        let (then_body, else_body) = branches(&blocks);
        assert_eq!(then_body, [mv(Direction::Right)]);
        assert_eq!(else_body, [mv(Direction::Up), mv(Direction::Left)]);
    }

    #[test]
    fn moving_from_else_to_then_and_within_else() {
        let mut blocks = if_else_program();
        handle_move_request(
            &mut blocks,
            MoveRequest {
                src_path: vec![0, ELSE_BRANCH, 0],
                target_path: vec![0],
                insert_idx: 1,
            },
        );
        let (then_body, else_body) = branches(&blocks);
        assert_eq!(
            then_body,
            [mv(Direction::Left), mv(Direction::Up), mv(Direction::Right)]
        );
        assert!(else_body.is_empty());

        let mut blocks = vec![Statement::If(
            Expr::Boolean(true),
            vec![],
            Some(vec![
                mv(Direction::Left),
                mv(Direction::Right),
                mv(Direction::Up),
            ]),
        )];
        handle_move_request(
            &mut blocks,
            MoveRequest {
                src_path: vec![0, ELSE_BRANCH, 0],
                target_path: vec![0, ELSE_BRANCH],
                insert_idx: 3,
            },
        );
        assert_eq!(
            branches(&blocks).1,
            [mv(Direction::Right), mv(Direction::Up), mv(Direction::Left)]
        );
    }

    #[test]
    fn moving_a_top_level_block_before_an_if_keeps_its_else_reachable() {
        let mut blocks = vec![mv(Direction::Down)];
        blocks.extend(if_else_program());
        handle_move_request(
            &mut blocks,
            MoveRequest {
                src_path: vec![0],
                target_path: vec![1, ELSE_BRANCH],
                insert_idx: 0,
            },
        );
        assert_eq!(
            branches(&blocks).1,
            [mv(Direction::Down), mv(Direction::Up)]
        );
    }

    #[test]
    fn an_if_cannot_be_dropped_into_its_own_else_branch() {
        assert!(is_ancestor(&[0], &[0, ELSE_BRANCH]));
        assert!(is_ancestor(&[0], &[0, ELSE_BRANCH, 1]));
        assert!(!is_ancestor(&[0, ELSE_BRANCH, 0], &[0]));
    }

    #[test]
    fn disallowed_commands_in_else_branches_are_reported() {
        let only_move = allowed(&["move"]);
        let program = keystone_lang::parse(
            "if true\n  move left\nelse if is_touched()\n  move up\nelse\n  dig down\nend",
        )
        .unwrap();
        assert_eq!(
            disallowed_in_program(&program, Some(&only_move)),
            ["dig", "is_touched"]
        );
        assert!(!is_stmt_allowed(&program[0], Some(&only_move)));
    }

    #[test]
    fn unrestricted_palette_shows_everything() {
        let code = palette_code(None);
        for word in [
            "move",
            "sleep",
            "dig",
            "place",
            "is_touched",
            "is_empty",
            "send",
            "receive",
        ] {
            assert!(uses(&code, word), "{word} is missing");
        }
    }

    #[test]
    fn palette_hides_commands_the_stone_cannot_use() {
        let code = palette_code(Some(&allowed(&["move", "sleep"])));
        assert!(uses(&code, "move") && uses(&code, "sleep"));
        for word in ["dig", "place", "is_touched", "is_empty", "send", "receive"] {
            assert!(!uses(&code, word), "{word} should be hidden");
        }
        for word in ["turn", "print", "if true", "loop", "while", "rand("] {
            assert!(uses(&code, word), "{word} is missing");
        }
        let code = palette_code(Some(&allowed(&["move", "is_touched", "is_empty", "place"])));
        assert!(uses(&code, "place") && uses(&code, "if is_touched()"));
        assert!(!uses(&code, "dig") && !uses(&code, "sleep"));
        let code = palette_code(Some(&allowed(&["move", "send", "receive"])));
        assert!(uses(&code, "send") && uses(&code, "receive"));
    }

    #[test]
    fn palette_has_no_empty_headings() {
        let entries = default_palette(Some(&allowed(&[])), CodeLanguage::Keystone);
        for pair in entries.windows(2) {
            let heading_then_heading = matches!(pair[0], PaletteEntry::Section(_))
                && matches!(pair[1], PaletteEntry::Section(_));
            let sub_then_heading = matches!(pair[0], PaletteEntry::SubSection(_))
                && matches!(
                    pair[1],
                    PaletteEntry::Section(_) | PaletteEntry::SubSection(_)
                );
            assert!(!heading_then_heading && !sub_then_heading);
        }
        assert!(!matches!(
            entries.last(),
            Some(PaletteEntry::Section(_) | PaletteEntry::SubSection(_))
        ));
    }

    #[test]
    fn reports_only_the_blocks_that_use_disallowed_commands() {
        let only_move = allowed(&["move"]);
        let program = keystone_lang::parse(
            "loop 3\n  dig down\n  move left\nend\nif is_touched()\n  sleep 1.0\nend",
        )
        .unwrap();

        assert!(disallowed_in_stmt(&program[0], Some(&only_move)).is_empty());
        let Statement::Loop(_, body) = &program[0] else {
            unreachable!()
        };
        assert_eq!(disallowed_in_stmt(&body[0], Some(&only_move)), ["dig"]);
        assert!(disallowed_in_stmt(&body[1], Some(&only_move)).is_empty());
        assert_eq!(
            disallowed_in_stmt(&program[1], Some(&only_move)),
            ["is_touched"]
        );

        assert_eq!(
            disallowed_in_program(&program, Some(&only_move)),
            ["dig", "is_touched", "sleep"]
        );
        assert!(disallowed_in_program(&program, None).is_empty());
    }

    #[test]
    fn nested_blocks_are_checked() {
        let only_move = allowed(&["move"]);
        let dig_in_loop = Statement::Loop(
            Expr::Uint(3),
            vec![Statement::Dig(Expr::Direction(Direction::Down))],
        );
        assert!(!is_stmt_allowed(&dig_in_loop, Some(&only_move)));
        assert!(is_stmt_allowed(&dig_in_loop, None));

        let not_empty = Expr::Unary {
            op: UnaryOp::Not,
            exp: Box::new(Expr::Call {
                callee: Callee::IsEmpty,
                args: vec![Box::new(Expr::Direction(Direction::Left))],
            }),
        };
        assert!(!is_expr_allowed(&not_empty, Some(&only_move)));
    }
}
