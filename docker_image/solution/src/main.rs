use std::collections::VecDeque;
use std::io::{self, BufRead, Write};

fn main() {
    let stdin = io::stdin();
    let mut lines = stdin.lock().lines();

    let player_line = match lines.next() {
        Some(Ok(line)) => line,
        _ => return,
    };
    let player_num = parse_player_number(&player_line).unwrap_or(1);
    let char_info = CharInfo::new(player_num);

    let mut board = Board::default();
    let mut rows_to_read: usize = 0;
    let mut skip_column_header = false;

    while let Some(Ok(line)) = lines.next() {
        if let Some((rows, cols)) = parse_board_header(&line) {
            board.reset(rows, cols);
            rows_to_read = rows;
            skip_column_header = true;
            continue;
        }

        if skip_column_header {
            skip_column_header = false;
            continue;
        }

        if rows_to_read > 0 {
            board.push_line(&line);
            rows_to_read -= 1;
            continue;
        }

        if let Some((piece_rows, piece_cols)) = parse_piece_header(&line) {
            let mut raw_piece_lines = Vec::with_capacity(piece_rows);
            for _ in 0..piece_rows {
                match lines.next() {
                    Some(Ok(piece_line)) => raw_piece_lines.push(piece_line.trim_end_matches('\r').to_string()),
                    _ => break,
                }
            }

            let piece = Piece::from_lines(&raw_piece_lines, piece_rows, piece_cols);
            let (row, col) = choose_move(&board, &piece, &char_info)
                .map(|(r, c)| (r as isize, c as isize))
                .unwrap_or((0, 0));
            println!("{} {}", row, col);
            let _ = io::stdout().flush();
        }
    }
}

#[derive(Default)]
struct Board {
    rows: usize,
    cols: usize,
    cells: Vec<Vec<char>>,
}

impl Board {
    fn reset(&mut self, rows: usize, cols: usize) {
        self.rows = rows;
        self.cols = cols;
        self.cells.clear();
    }

    fn push_line(&mut self, raw: &str) {
        let trimmed = raw.trim_end_matches('\r');
        let segment_start = trimmed.len().saturating_sub(self.cols);
        let board_section = &trimmed[segment_start..];
        let mut row: Vec<char> = board_section.chars().collect();
        if row.len() < self.cols {
            row.resize(self.cols, '.');
        }
        self.cells.push(row);
    }
}

#[derive(Clone)]
struct Piece {
    cells: Vec<(usize, usize)>,
    height: usize,
    width: usize,
}

impl Piece {
    fn from_lines(lines: &[String], _rows_hint: usize, _cols_hint: usize) -> Self {
        let mut filled = Vec::new();
        let mut min_r = usize::MAX;
        let mut max_r = 0usize;
        let mut min_c = usize::MAX;
        let mut max_c = 0usize;

        for (r, raw) in lines.iter().enumerate() {
            for (c, ch) in raw.chars().enumerate() {
                if is_piece_cell(ch) {
                    filled.push((r, c));
                    min_r = min_r.min(r);
                    max_r = max_r.max(r);
                    min_c = min_c.min(c);
                    max_c = max_c.max(c);
                }
            }
        }

        if filled.is_empty() {
            return Piece {
                cells: Vec::new(),
                height: 0,
                width: 0,
            };
        }

        let mut normalized = Vec::with_capacity(filled.len());
        for (r, c) in filled {
            normalized.push((r - min_r, c - min_c));
        }
        normalized.sort_unstable();

        Piece {
            cells: normalized,
            height: max_r - min_r + 1,
            width: max_c - min_c + 1,
        }
    }
}

#[derive(Copy, Clone)]
struct CharInfo {
    player: u8,
}

impl CharInfo {
    fn new(player: u8) -> Self {
        Self { player }
    }

    fn is_my(&self, ch: char) -> bool {
        match self.player {
            1 => matches!(ch, 'O' | 'o' | 'A' | 'a' | '@'),
            2 => matches!(ch, 'X' | 'x' | 'S' | 's' | '$'),
            _ => false,
        }
    }

    fn is_opp(&self, ch: char) -> bool {
        match self.player {
            1 => matches!(ch, 'X' | 'x' | 'S' | 's' | '$'),
            2 => matches!(ch, 'O' | 'o' | 'A' | 'a' | '@'),
            _ => false,
        }
    }
}

#[derive(Copy, Clone)]
enum Stage {
    Opening,
    Midgame,
    Endgame,
}

fn determine_stage(board: &Board, info: &CharInfo) -> Stage {
    let mut my_cells = 0usize;
    let mut opp_cells = 0usize;
    let mut empty_cells = 0usize;

    for row in &board.cells {
        for &ch in row {
            if info.is_my(ch) {
                my_cells += 1;
            } else if info.is_opp(ch) {
                opp_cells += 1;
            } else if ch == '.' {
                empty_cells += 1;
            }
        }
    }

    let total_area = board.rows * board.cols;
    if total_area == 0 {
        return Stage::Opening;
    }

    let filled_ratio = (my_cells + opp_cells) as f64 / total_area as f64;
    if filled_ratio < 0.18 {
        Stage::Opening
    } else if empty_cells == 0 {
        Stage::Endgame
    } else if filled_ratio < 0.7 {
        Stage::Midgame
    } else {
        Stage::Endgame
    }
}

fn choose_move(board: &Board, piece: &Piece, info: &CharInfo) -> Option<(usize, usize)> {
    if board.rows == 0 || board.cols == 0 {
        return None;
    }
    if piece.cells.is_empty() {
        return None;
    }
    if board.rows < piece.height || board.cols < piece.width {
        return None;
    }

    let stage = determine_stage(board, info);
    let heat_map = build_heat_map(board, info);
    let mut best_score = f64::NEG_INFINITY;
    let mut best_pos: Option<(usize, usize)> = None;

    for row in 0..=board.rows - piece.height {
        for col in 0..=board.cols - piece.width {
            if let Some(score) = evaluate_move(board, piece, info, stage, &heat_map, row, col) {
                if score > best_score {
                    best_score = score;
                    best_pos = Some((row, col));
                } else if (score - best_score).abs() <= 1e-6 {
                    if let Some((best_row, best_col)) = best_pos {
                        if row < best_row || (row == best_row && col < best_col) {
                            best_pos = Some((row, col));
                        }
                    }
                }
            }
        }
    }

    best_pos
}

fn evaluate_move(
    board: &Board,
    piece: &Piece,
    info: &CharInfo,
    stage: Stage,
    heat_map: &[Vec<i32>],
    row: usize,
    col: usize,
) -> Option<f64> {
    const NEIGHBORS: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
    const DIAGONALS: [(i32, i32); 4] = [(-1, -1), (-1, 1), (1, -1), (1, 1)];

    let mut overlap = 0usize;
    let mut heat_sum: i64 = 0;
    let mut min_heat = i32::MAX;
    let mut empty_adj = Vec::new();
    let mut ally_touch = 0usize;
    let mut enemy_pressure = 0usize;
    let mut diagonal_pressure = 0usize;
    let mut edge_contact = 0usize;
    let mut sum_r = 0f64;
    let mut sum_c = 0f64;

    for &(dr, dc) in &piece.cells {
        let r = row + dr;
        let c = col + dc;
        let cell = board.cells[r][c];

        if info.is_my(cell) {
            overlap += 1;
        } else if info.is_opp(cell) {
            return None;
        } else if cell != '.' && cell != ' ' {
            return None;
        }

        let heat_val = heat_map[r][c];
        heat_sum += heat_val as i64;
        min_heat = min_heat.min(heat_val);

        if r == 0 || c == 0 || r + 1 == board.rows || c + 1 == board.cols {
            edge_contact += 1;
        }

        sum_r += r as f64;
        sum_c += c as f64;

        for (dr_n, dc_n) in NEIGHBORS {
            let nr = r as i32 + dr_n;
            let nc = c as i32 + dc_n;
            if nr < 0 || nc < 0 {
                continue;
            }
            if nr as usize >= board.rows || nc as usize >= board.cols {
                continue;
            }
            let neighbor_cell = board.cells[nr as usize][nc as usize];
            if neighbor_cell == '.' {
                let coord = (nr as usize, nc as usize);
                if !empty_adj.contains(&coord) {
                    empty_adj.push(coord);
                }
            } else if info.is_my(neighbor_cell) {
                ally_touch += 1;
            } else if info.is_opp(neighbor_cell) {
                enemy_pressure += 1;
            }
        }

        for (dr_d, dc_d) in DIAGONALS {
            let nr = r as i32 + dr_d;
            let nc = c as i32 + dc_d;
            if nr < 0 || nc < 0 {
                continue;
            }
            if nr as usize >= board.rows || nc as usize >= board.cols {
                continue;
            }
            let neighbor_cell = board.cells[nr as usize][nc as usize];
            if info.is_opp(neighbor_cell) {
                diagonal_pressure += 1;
            }
        }
    }

    if overlap != 1 {
        return None;
    }

    let cell_count = piece.cells.len() as f64;
    if cell_count == 0.0 {
        return None;
    }

    let avg_r = sum_r / cell_count;
    let avg_c = sum_c / cell_count;
    let center_r = board.rows as f64 / 2.0;
    let center_c = board.cols as f64 / 2.0;
    let center_distance = (avg_r - center_r).abs() + (avg_c - center_c).abs();

    let unique_empty = empty_adj.len() as f64;
    let diag_pressure_f = diagonal_pressure as f64;
    let enemy_pressure_f = enemy_pressure as f64;
    let ally_touch_f = ally_touch as f64;
    let edge_contact_f = edge_contact as f64;

    let score = match stage {
        Stage::Opening => {
            -(min_heat as f64) * 140.0
                - (heat_sum as f64) * 8.0
                + enemy_pressure_f * 5.5
                + diag_pressure_f * 3.0
                + unique_empty * 2.2
                - center_distance * 1.3
                + edge_contact_f * 0.4
                + cell_count * 0.8
        }
        Stage::Midgame => {
            -(min_heat as f64) * 25.0
                - (heat_sum as f64) * 5.5
                + unique_empty * 5.0
                + enemy_pressure_f * 4.0
                + diag_pressure_f * 1.5
                + ally_touch_f * 2.8
                + edge_contact_f * 0.7
                - center_distance * 0.9
                + cell_count * 1.1
        }
        Stage::Endgame => {
            unique_empty * 6.2
                + ally_touch_f * 3.2
                + enemy_pressure_f * 5.0
                + diag_pressure_f * 2.4
                + cell_count * 1.8
                - (min_heat as f64) * 12.0
                - (heat_sum as f64) * 2.0
                + edge_contact_f * 0.5
                - center_distance * 0.4
        }
    };

    Some(score + (1000.0 - min_heat as f64) * 1e-3)
}

fn build_heat_map(board: &Board, info: &CharInfo) -> Vec<Vec<i32>> {
    let mut heat = vec![vec![i32::MAX; board.cols]; board.rows];
    let mut queue = VecDeque::new();

    for r in 0..board.rows {
        for c in 0..board.cols {
            if info.is_opp(board.cells[r][c]) {
                heat[r][c] = 0;
                queue.push_back((r, c));
            }
        }
    }

    if queue.is_empty() {
        let fallback_center_r = board.rows as f64 / 2.0;
        let fallback_center_c = board.cols as f64 / 2.0;
        for r in 0..board.rows {
            for c in 0..board.cols {
                let dist = ((r as f64 - fallback_center_r).abs()
                    + (c as f64 - fallback_center_c).abs())
                .round() as i32;
                heat[r][c] = dist;
            }
        }
        return heat;
    }

    let directions = [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)];
    while let Some((r, c)) = queue.pop_front() {
        let base_cost = heat[r][c];
        for (dr, dc) in directions {
            let nr = r as i32 + dr;
            let nc = c as i32 + dc;
            if nr < 0 || nc < 0 {
                continue;
            }
            if nr as usize >= board.rows || nc as usize >= board.cols {
                continue;
            }
            let nr_usize = nr as usize;
            let nc_usize = nc as usize;
            let next_cost = base_cost + 1;
            if heat[nr_usize][nc_usize] > next_cost {
                heat[nr_usize][nc_usize] = next_cost;
                queue.push_back((nr_usize, nc_usize));
            }
        }
    }

    let max_fallback = (board.rows + board.cols) as i32;
    for row in &mut heat {
        for value in row {
            if *value == i32::MAX {
                *value = max_fallback;
            }
        }
    }

    heat
}

fn parse_board_header(line: &str) -> Option<(usize, usize)> {
    let is_anfield = line.contains("Anfield");
    if !is_anfield && !line.contains("Plateau") {
        return None;
    }

    let mut numbers = Vec::new();
    for token in line.split_whitespace() {
        let token = token.trim_end_matches(':');
        if let Ok(value) = token.parse::<usize>() {
            numbers.push(value);
        }
    }

    if numbers.len() < 2 {
        return None;
    }

    if is_anfield {
        Some((numbers[1], numbers[0]))
    } else {
        Some((numbers[0], numbers[1]))
    }
}

fn parse_piece_header(line: &str) -> Option<(usize, usize)> {
    if !line.starts_with("Piece") {
        return None;
    }

    let mut numbers = Vec::new();
    for token in line.split_whitespace().skip(1) {
        let token = token.trim_end_matches(':');
        if let Ok(value) = token.parse::<usize>() {
            numbers.push(value);
        }
    }

    if numbers.len() < 2 {
        return None;
    }

    Some((numbers[0], numbers[1]))
}

fn parse_player_number(line: &str) -> Option<u8> {
    let marker = line.find('p')?;
    let next_char = line.chars().nth(marker + 1)?;
    next_char.to_digit(10).map(|d| d as u8)
}

fn is_piece_cell(ch: char) -> bool {
    !matches!(ch, '.' | ' ' | '\0')
}
