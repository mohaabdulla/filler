use std::io::{self, BufRead, Write};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Cell {
    Empty,
    MyPiece,
    MyLast,
    OpponentPiece,
    OpponentLast,
}

#[derive(Debug)]
struct GameState {
    _player_num: u8,
    field: Vec<Vec<Cell>>,
    field_height: usize,
    field_width: usize,
}

#[derive(Debug)]
struct Piece {
    shape: Vec<Vec<bool>>,
    height: usize,
    width: usize,
}

impl GameState {
    fn new(player_num: u8, field: Vec<Vec<Cell>>) -> Self {
        let field_height = field.len();
        let field_width = if field_height > 0 { field[0].len() } else { 0 };
        GameState {
            _player_num: player_num,
            field,
            field_height,
            field_width,
        }
    }

    fn is_my_cell(&self, cell: Cell) -> bool {
        matches!(cell, Cell::MyPiece | Cell::MyLast)
    }

    fn is_opponent_cell(&self, cell: Cell) -> bool {
        matches!(cell, Cell::OpponentPiece | Cell::OpponentLast)
    }

    fn can_place_piece(&self, piece: &Piece, row: i32, col: i32) -> bool {
        let mut overlaps = 0;

        for pr in 0..piece.height {
            for pc in 0..piece.width {
                if !piece.shape[pr][pc] {
                    continue;
                }

                let fr = row + pr as i32;
                let fc = col + pc as i32;

                // Out of bounds
                if fr < 0 || fc < 0 || fr >= self.field_height as i32 || fc >= self.field_width as i32 {
                    return false;
                }

                let field_cell = self.field[fr as usize][fc as usize];

                // Check if overlapping with opponent
                if self.is_opponent_cell(field_cell) {
                    return false;
                }

                // Count overlaps with our own pieces
                if self.is_my_cell(field_cell) {
                    overlaps += 1;
                }
            }
        }

        // Must overlap exactly one cell
        overlaps == 1
    }

    fn find_best_position(&self, piece: &Piece) -> Option<(usize, usize)> {
        let mut best_score = f64::NEG_INFINITY;
        let mut best_pos: Option<(usize, usize)> = None;

        // Find all our territory positions to speed up search
        let mut my_positions = Vec::new();
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.is_my_cell(self.field[r][c]) {
                    my_positions.push((r as i32, c as i32));
                }
            }
        }

        // Cache opponent positions for distance calculations
        let mut opp_positions = Vec::new();
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.is_opponent_cell(self.field[r][c]) {
                    opp_positions.push((r as i32, c as i32));
                }
            }
        }

        // For each of our positions, try placing the piece such that
        // at least one cell of the piece overlaps with it
        for (my_row, my_col) in my_positions.iter() {
            for pr in 0..piece.height {
                for pc in 0..piece.width {
                    if !piece.shape[pr][pc] {
                        continue;
                    }
                    
                    // Try to place piece so that piece[pr][pc] is at my_row, my_col
                    let row = my_row - pr as i32;
                    let col = my_col - pc as i32;
                    
                    if self.can_place_piece(piece, row, col) {
                        let score = self.evaluate_position(piece, row, col, &opp_positions);
                        if score > best_score {
                            best_score = score;
                            best_pos = Some((row as usize, col as usize));
                        }
                    }
                }
            }
        }

        best_pos
    }

    fn evaluate_position(&self, piece: &Piece, row: i32, col: i32, opp_positions: &[(i32, i32)]) -> f64 {
        let mut score = 0.0;
        
        // Count new cells we're claiming
        let mut new_cells = 0;
        let mut piece_cells = Vec::new();
        
        for pr in 0..piece.height {
            for pc in 0..piece.width {
                if !piece.shape[pr][pc] {
                    continue;
                }
                
                let fr = row + pr as i32;
                let fc = col + pc as i32;
                
                if fr >= 0 && fc >= 0 && (fr as usize) < self.field_height && (fc as usize) < self.field_width {
                    piece_cells.push((fr, fc));
                    if !self.is_my_cell(self.field[fr as usize][fc as usize]) {
                        new_cells += 1;
                    }
                }
            }
        }
        
        // Strong preference for claiming more territory
        score += new_cells as f64 * 150.0;
        
        // Calculate average distance to opponent territory
        if !opp_positions.is_empty() && !piece_cells.is_empty() {
            let mut total_dist = 0.0;
            let mut min_dist = f64::INFINITY;
            
            for (pr, pc) in &piece_cells {
                for (opp_r, opp_c) in opp_positions {
                    let dist = ((*pr - opp_r).pow(2) + (*pc - opp_c).pow(2)) as f64;
                    total_dist += dist;
                    if dist < min_dist {
                        min_dist = dist;
                    }
                }
            }
            
            let avg_dist = total_dist / (piece_cells.len() * opp_positions.len()) as f64;
            
            // Prefer to be closer to opponent (aggressive strategy)
            score -= avg_dist.sqrt() * 10.0;
            
            // Extra bonus for being very close to opponent
            if min_dist < 25.0 {
                score += (25.0 - min_dist) * 3.0;
            }
        }
        
        // Bonus for blocking opponent expansion
        for (pr, pc) in &piece_cells {
            let mut adj_opp = 0;
            let mut adj_empty = 0;
            
            for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (-1, 1), (1, -1), (1, 1)].iter() {
                let nr = pr + dr;
                let nc = pc + dc;
                
                if nr >= 0 && nc >= 0 && (nr as usize) < self.field_height && (nc as usize) < self.field_width {
                    let cell = self.field[nr as usize][nc as usize];
                    if self.is_opponent_cell(cell) {
                        adj_opp += 1;
                    } else if cell == Cell::Empty {
                        adj_empty += 1;
                    }
                }
            }
            
            // Reward adjacent to opponent (blocking/attacking)
            score += adj_opp as f64 * 8.0;
            
            // Small reward for expansion potential
            score += adj_empty as f64 * 1.0;
        }
        
        // Tiebreaker - prefer upper-left slightly
        score -= row as f64 * 0.001 + col as f64 * 0.0001;

        score
    }
}

fn parse_player_line(line: &str) -> Option<u8> {
    // Format: $$$ exec p1 : [path] or $$$ exec p2 : [path]
    if line.starts_with("$$$") && line.contains(" p") {
        if line.contains(" p1 ") {
            return Some(1);
        } else if line.contains(" p2 ") {
            return Some(2);
        }
    }
    None
}

fn parse_field_header(line: &str) -> Option<(usize, usize)> {
    // Format: Anfield WIDTH HEIGHT:
    // Note: The format is "Anfield WIDTH HEIGHT:" but we return (height, width) for internal use
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() >= 3 && parts[0] == "Anfield" {
        let width = parts[1].parse::<usize>().ok()?;
        let height = parts[2].trim_end_matches(':').parse::<usize>().ok()?;
        return Some((height, width)); // Return (height, width)
    }
    None
}

fn parse_piece_header(line: &str) -> Option<(usize, usize)> {
    // Format: Piece WIDTH HEIGHT:
    // Note: Returns (height, width) for internal use
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() >= 3 && parts[0] == "Piece" {
        let width = parts[1].parse::<usize>().ok()?;
        let height = parts[2].trim_end_matches(':').parse::<usize>().ok()?;
        return Some((height, width)); // Return (height, width)
    }
    None
}

fn parse_field_row(line: &str, player_num: u8) -> Option<Vec<Cell>> {
    // Format: 000 ....................
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() < 2 {
        return None;
    }

    let row_data = parts[1];
    let mut cells = Vec::new();

    for ch in row_data.chars() {
        let cell = match ch {
            '.' => Cell::Empty,
            '@' => {
                if player_num == 1 {
                    Cell::MyLast
                } else {
                    Cell::OpponentLast
                }
            }
            'a' => {
                if player_num == 1 {
                    Cell::MyPiece
                } else {
                    Cell::OpponentPiece
                }
            }
            '$' => {
                if player_num == 2 {
                    Cell::MyLast
                } else {
                    Cell::OpponentLast
                }
            }
            's' => {
                if player_num == 2 {
                    Cell::MyPiece
                } else {
                    Cell::OpponentPiece
                }
            }
            _ => Cell::Empty,
        };
        cells.push(cell);
    }

    Some(cells)
}

fn parse_piece_row(line: &str) -> Option<Vec<bool>> {
    // Format: .OO. or ###. etc
    let mut cells = Vec::new();
    for ch in line.chars() {
        match ch {
            '.' => cells.push(false),
            'O' | '*' | '#' => cells.push(true),
            _ => {}
        }
    }
    if cells.is_empty() {
        None
    } else {
        Some(cells)
    }
}

fn main() {
    let stdin = io::stdin();
    let mut lines = stdin.lock().lines();

    // Read player identification line (only once at start)
    let player_num = if let Some(Ok(line)) = lines.next() {
        if let Some(num) = parse_player_line(&line) {
            num
        } else {
            eprintln!("Failed to parse player number");
            println!("0 0");
            io::stdout().flush().unwrap();
            return;
        }
    } else {
        return; // No input
    };

    loop {
        // Read field header
        let (field_height, _field_width) = if let Some(Ok(line)) = lines.next() {
            if let Some(dims) = parse_field_header(&line) {
                dims
            } else {
                eprintln!("Failed to parse field header");
                println!("0 0");
                return;
            }
        } else {
            return; // No more input
        };

        // Skip the column numbers line
        if let Some(Ok(_)) = lines.next() {
            // Column numbers line, just skip it
        } else {
            eprintln!("Unexpected end of input after field header");
            println!("0 0");
            return;
        }

        // Read field
        let mut field = Vec::new();
        for _ in 0..field_height {
            if let Some(Ok(line)) = lines.next() {
                if let Some(row) = parse_field_row(&line, player_num) {
                    field.push(row);
                } else {
                    eprintln!("Failed to parse field row");
                    println!("0 0");
                    io::stdout().flush().unwrap();
                    return;
                }
            } else {
                eprintln!("Unexpected end of input while reading field");
                println!("0 0");
                io::stdout().flush().unwrap();
                return;
            }
        }

        // Read piece header
        let (piece_height, piece_width) = if let Some(Ok(line)) = lines.next() {
            if let Some(dims) = parse_piece_header(&line) {
                dims
            } else {
                eprintln!("Failed to parse piece header");
                println!("0 0");
                return;
            }
        } else {
            return; // No more input
        };

        // Read piece
        let mut piece_shape = Vec::new();
        for _ in 0..piece_height {
            if let Some(Ok(line)) = lines.next() {
                if let Some(row) = parse_piece_row(&line) {
                    piece_shape.push(row);
                } else {
                    eprintln!("Failed to parse piece row");
                    println!("0 0");
                    return;
                }
            } else {
                eprintln!("Unexpected end of input while reading piece");
                println!("0 0");
                return;
            }
        }

        // Create game state and piece
        let game_state = GameState::new(player_num, field);
        let piece = Piece {
            shape: piece_shape,
            height: piece_height,
            width: piece_width,
        };

        // Find best position
        if let Some((row, col)) = game_state.find_best_position(&piece) {
            println!("{} {}", col, row);
            io::stdout().flush().unwrap();
        } else {
            // No valid position found
            println!("0 0");
            io::stdout().flush().unwrap();
        }
    }
}
