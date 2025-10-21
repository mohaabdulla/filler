use std::io::{self, BufRead, Write};
use std::collections::{VecDeque, HashSet};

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
    player_num: u8,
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

#[derive(Debug, Clone)]
struct BFSState {
    distance: usize,
    territory_control: f64,
    expansion_potential: usize,
}

impl GameState {
    fn new(player_num: u8, field: Vec<Vec<Cell>>) -> Self {
        let field_height = field.len();
        let field_width = if field_height > 0 { field[0].len() } else { 0 };
        GameState {
            player_num,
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

    fn calculate_territory_control(&self) -> (Vec<Vec<i32>>, Vec<Vec<i32>>) {
        let mut my_control = vec![vec![-1000; self.field_width]; self.field_height];
        let mut opp_control = vec![vec![-1000; self.field_width]; self.field_height];
        
        // BFS from our pieces
        let mut queue = VecDeque::new();
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.is_my_cell(self.field[r][c]) {
                    queue.push_back((r, c, 0));
                    my_control[r][c] = 0;
                }
            }
        }
        
        while let Some((r, c, dist)) = queue.pop_front() {
            for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1)].iter() {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    let nr = nr as usize;
                    let nc = nc as usize;
                    
                    if !self.is_opponent_cell(self.field[nr][nc]) && my_control[nr][nc] == -1000 {
                        my_control[nr][nc] = dist + 1;
                        queue.push_back((nr, nc, dist + 1));
                    }
                }
            }
        }
        
        // BFS from opponent pieces
        queue.clear();
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.is_opponent_cell(self.field[r][c]) {
                    queue.push_back((r, c, 0));
                    opp_control[r][c] = 0;
                }
            }
        }
        
        while let Some((r, c, dist)) = queue.pop_front() {
            for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1)].iter() {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    let nr = nr as usize;
                    let nc = nc as usize;
                    
                    if !self.is_my_cell(self.field[nr][nc]) && opp_control[nr][nc] == -1000 {
                        opp_control[nr][nc] = dist + 1;
                        queue.push_back((nr, nc, dist + 1));
                    }
                }
            }
        }
        
        (my_control, opp_control)
    }

    fn bfs_expansion_potential(&self, start_r: usize, start_c: usize, max_depth: usize) -> BFSState {
        let mut visited = vec![vec![false; self.field_width]; self.field_height];
        let mut queue = VecDeque::new();
        let mut territory_control = 0.0;
        let mut expansion_potential = 0;
        
        queue.push_back((start_r, start_c, 0));
        visited[start_r][start_c] = true;
        
        while let Some((r, c, depth)) = queue.pop_front() {
            if depth > max_depth {
                continue;
            }
            
            // Calculate control value based on distance
            let control_value = 1.0 / (depth + 1) as f64;
            territory_control += control_value;
            
            if depth == max_depth {
                expansion_potential += 1;
                continue;
            }
            
            for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1)].iter() {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    let nr = nr as usize;
                    let nc = nc as usize;
                    
                    if !visited[nr][nc] && self.field[nr][nc] == Cell::Empty {
                        visited[nr][nc] = true;
                        queue.push_back((nr, nc, depth + 1));
                    }
                }
            }
        }
        
        BFSState {
            distance: max_depth,
            territory_control,
            expansion_potential,
        }
    }

    fn find_critical_paths(&self) -> Vec<(usize, usize)> {
        let mut critical_positions = Vec::new();
        let mut visited = vec![vec![false; self.field_width]; self.field_height];
        
        // Find choke points and expansion corridors
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.field[r][c] == Cell::Empty && !visited[r][c] {
                    let mut empty_neighbors = 0;
                    let mut my_neighbors = 0;
                    let mut opp_neighbors = 0;
                    
                    for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1)].iter() {
                        let nr = r as i32 + dr;
                        let nc = c as i32 + dc;
                        
                        if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                            let cell = self.field[nr as usize][nc as usize];
                            if cell == Cell::Empty {
                                empty_neighbors += 1;
                            } else if self.is_my_cell(cell) {
                                my_neighbors += 1;
                            } else if self.is_opponent_cell(cell) {
                                opp_neighbors += 1;
                            }
                        }
                    }
                    
                    // Critical if it's a choke point or adjacent to both players
                    if (empty_neighbors <= 2 && (my_neighbors > 0 || opp_neighbors > 0)) ||
                       (my_neighbors > 0 && opp_neighbors > 0) {
                        critical_positions.push((r, c));
                        visited[r][c] = true;
                    }
                }
            }
        }
        
        critical_positions
    }

    fn calculate_strategic_value(&self, piece: &Piece, row: i32, col: i32) -> f64 {
        let mut strategic_value = 0.0;
        
        for pr in 0..piece.height {
            for pc in 0..piece.width {
                if !piece.shape[pr][pc] {
                    continue;
                }
                
                let fr = row + pr as i32;
                let fc = col + pc as i32;
                
                if fr >= 0 && fc >= 0 && (fr as usize) < self.field_height && (fc as usize) < self.field_width {
                    let r = fr as usize;
                    let c = fc as usize;
                    
                    // BFS analysis for expansion potential
                    let bfs_state = self.bfs_expansion_potential(r, c, 4);
                    strategic_value += bfs_state.territory_control * 15.0;
                    strategic_value += bfs_state.expansion_potential as f64 * 5.0;
                    
                    // Check if this position blocks opponent expansion heavily
                    let mut opponent_neighbors = 0;
                    for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1)].iter() {
                        let nr = r as i32 + dr;
                        let nc = c as i32 + dc;
                        
                        if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                            if self.is_opponent_cell(self.field[nr as usize][nc as usize]) {
                                opponent_neighbors += 1;
                                // Punish opponent's expansion from adjacent cells
                                let opp_bfs = self.bfs_expansion_potential(nr as usize, nc as usize, 3);
                                strategic_value += (15.0 - opp_bfs.territory_control) * 8.0;
                            }
                        }
                    }
                    
                    // Extra bonus for being next to multiple opponent pieces
                    if opponent_neighbors >= 2 {
                        strategic_value += 100.0;
                    }
                }
            }
        }
        
        strategic_value
    }

    fn simulate_placement(&self, piece: &Piece, row: i32, col: i32) -> Vec<Vec<Cell>> {
        let mut new_field = self.field.clone();
        
        for pr in 0..piece.height {
            for pc in 0..piece.width {
                if !piece.shape[pr][pc] {
                    continue;
                }
                
                let fr = row + pr as i32;
                let fc = col + pc as i32;
                
                if fr >= 0 && fc >= 0 && (fr as usize) < self.field_height && (fc as usize) < self.field_width {
                    let r = fr as usize;
                    let c = fc as usize;
                    if !self.is_my_cell(new_field[r][c]) {
                        new_field[r][c] = Cell::MyPiece;
                    }
                }
            }
        }
        
        new_field
    }

    fn count_reachable_from_field(&self, field: &[Vec<Cell>]) -> (usize, usize) {
        let mut my_reachable = 0;
        let mut opp_reachable = 0;
        let mut visited = vec![vec![false; self.field_width]; self.field_height];
        
        // BFS from my pieces
        let mut queue = VecDeque::new();
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.is_my_cell(field[r][c]) {
                    queue.push_back((r, c, true));
                    visited[r][c] = true;
                }
            }
        }
        
        while let Some((r, c, _)) = queue.pop_front() {
            if field[r][c] == Cell::Empty {
                my_reachable += 1;
            }
            
            for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1)].iter() {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    let nr = nr as usize;
                    let nc = nc as usize;
                    
                    if !visited[nr][nc] && !self.is_opponent_cell(field[nr][nc]) {
                        visited[nr][nc] = true;
                        queue.push_back((nr, nc, true));
                    }
                }
            }
        }
        
        // BFS from opponent pieces
        visited = vec![vec![false; self.field_width]; self.field_height];
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.is_opponent_cell(field[r][c]) {
                    queue.push_back((r, c, false));
                    visited[r][c] = true;
                }
            }
        }
        
        while let Some((r, c, _)) = queue.pop_front() {
            if field[r][c] == Cell::Empty {
                opp_reachable += 1;
            }
            
            for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1)].iter() {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    let nr = nr as usize;
                    let nc = nc as usize;
                    
                    if !visited[nr][nc] && !self.is_my_cell(field[nr][nc]) {
                        visited[nr][nc] = true;
                        queue.push_back((nr, nc, false));
                    }
                }
            }
        }
        
        (my_reachable, opp_reachable)
    }

    fn count_accessible_territory(&self, from_positions: &[(usize, usize)]) -> usize {
        let mut visited = vec![vec![false; self.field_width]; self.field_height];
        let mut queue = VecDeque::new();
        let mut count = 0;
        
        for &(r, c) in from_positions {
            queue.push_back((r, c));
            visited[r][c] = true;
        }
        
        while let Some((r, c)) = queue.pop_front() {
            if self.field[r][c] == Cell::Empty {
                count += 1;
            }
            
            for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1)].iter() {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    let nr = nr as usize;
                    let nc = nc as usize;
                    
                    if !visited[nr][nc] && !self.is_opponent_cell(self.field[nr][nc]) {
                        visited[nr][nc] = true;
                        queue.push_back((nr, nc));
                    }
                }
            }
        }
        
        count
    }

    fn count_my_pieces(&self) -> usize {
        let mut count = 0;
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.is_my_cell(self.field[r][c]) {
                    count += 1;
                }
            }
        }
        count
    }

    fn count_opponent_pieces(&self) -> usize {
        let mut count = 0;
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.is_opponent_cell(self.field[r][c]) {
                    count += 1;
                }
            }
        }
        count
    }

    fn find_best_position(&self, piece: &Piece) -> Option<(usize, usize)> {
        let (my_control, opp_control) = self.calculate_territory_control();
        let critical_positions = self.find_critical_paths();
        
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

        let my_piece_count = self.count_my_pieces();
        let opp_piece_count = self.count_opponent_pieces();
        
        // Determine game phase
        let total_cells = self.field_height * self.field_width;
        let filled_ratio = (my_piece_count + opp_piece_count) as f64 / total_cells as f64;
        let is_early_game = filled_ratio < 0.1;
        let is_mid_game = filled_ratio >= 0.1 && filled_ratio < 0.5;
        let is_end_game = filled_ratio >= 0.5;
        let is_behind = my_piece_count < opp_piece_count;

        // For each of our positions, try placing the piece
        for (my_row, my_col) in my_positions.iter() {
            for pr in 0..piece.height {
                for pc in 0..piece.width {
                    if !piece.shape[pr][pc] {
                        continue;
                    }
                    
                    let row = my_row - pr as i32;
                    let col = my_col - pc as i32;
                    
                    if self.can_place_piece(piece, row, col) {
                        let mut score = self.evaluate_position(piece, row, col, &my_control, &opp_control);
                        
                        // Add BFS-based strategic value
                        let strategic_value = self.calculate_strategic_value(piece, row, col);
                        score += strategic_value;
                        
                        // Game phase specific strategies
                        if is_early_game {
                            // Early: expand fast and control center
                            score += self.evaluate_early_game_strategy(piece, row, col) * 2.0;
                        } else if is_mid_game {
                            // Mid: aggressive territory control and blocking
                            score += self.evaluate_mid_game_strategy(piece, row, col, &opp_control) * 1.5;
                        } else if is_end_game {
                            // End: grab every possible cell aggressively
                            score += self.evaluate_end_game_strategy(piece, row, col) * 2.0;
                        }
                        
                        // If behind, play more aggressively
                        if is_behind {
                            score += self.evaluate_aggressive_strategy(piece, row, col, &opp_control) * 1.5;
                        }
                        
                        // Critical position bonus
                        for &(cr, cc) in &critical_positions {
                            for pr2 in 0..piece.height {
                                for pc2 in 0..piece.width {
                                    if piece.shape[pr2][pc2] {
                                        let fr = row + pr2 as i32;
                                        let fc = col + pc2 as i32;
                                        if fr == cr as i32 && fc == cc as i32 {
                                            score += 80.0; // Higher bonus for critical positions
                                        }
                                    }
                                }
                            }
                        }
                        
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

fn evaluate_mid_game_strategy(&self, piece: &Piece, row: i32, col: i32, opp_control: &[Vec<i32>]) -> f64 {
    let mut score = 0.0;

    // Mid game: focus on blocking opponent and territorial expansion
    let mut blocking_score = 0.0;
    let mut cells_claimed = 0;

    // Aggressive moves that directly challenge the opponent's territory
    let mut aggressive_moves = 0;

    for pr in 0..piece.height {
        for pc in 0..piece.width {
            if !piece.shape[pr][pc] {
                continue;
            }

            let fr = row + pr as i32;
            let fc = col + pc as i32;

            if fr >= 0 && fc >= 0 && (fr as usize) < self.field_height && (fc as usize) < self.field_width {
                let r = fr as usize;
                let c = fc as usize;

                if self.field[r][c] == Cell::Empty {
                    cells_claimed += 1;

                    // High value for positions that directly challenge opponent territory
                    if opp_control[r][c] > 0 && opp_control[r][c] < 5 {
                        aggressive_moves += 1;
                    }

                    // Count opponent neighbors to prioritize blocking
                    let mut opp_neighbors = 0;
                    for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1)].iter() {
                        let nr = r as i32 + dr;
                        let nc = c as i32 + dc;
                        if nr >= 0 && nc >= 0 && (nr as usize) < self.field_height && (nc as usize) < self.field_width {
                            if self.is_opponent_cell(self.field[nr as usize][nc as usize]) {
                                opp_neighbors += 1;
                            }
                        }
                    }
                    blocking_score += opp_neighbors as f64 * 15.0;
                }
            }
        }
    }

    // Prioritize aggressive moves that challenge opponent territory
    score += aggressive_moves as f64 * 50.0;

    score += blocking_score;
    score += cells_claimed as f64 * 50.0;

    score
}

    fn evaluate_end_game_strategy(&self, piece: &Piece, row: i32, col: i32) -> f64 {
        let mut score = 0.0;
        let mut new_cells = 0;
        
        // End game: maximize territory gain
        for pr in 0..piece.height {
            for pc in 0..piece.width {
                if !piece.shape[pr][pc] {
                    continue;
                }
                
                let fr = row + pr as i32;
                let fc = col + pc as i32;
                
                if fr >= 0 && fc >= 0 && (fr as usize) < self.field_height && (fc as usize) < self.field_width {
                    let r = fr as usize;
                    let c = fc as usize;
                    
                    if self.field[r][c] == Cell::Empty {
                        new_cells += 1;
                        
                        // Extra bonus for filling in gaps
                        let mut surrounded = 0;
                        for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1)].iter() {
                            let nr = r as i32 + dr;
                            let nc = c as i32 + dc;
                            if nr >= 0 && nc >= 0 && (nr as usize) < self.field_height && (nc as usize) < self.field_width {
                                if self.is_my_cell(self.field[nr as usize][nc as usize]) {
                                    surrounded += 1;
                                }
                            }
                        }
                        score += surrounded as f64 * 10.0;
                    }
                }
            }
        }
        
        // Prioritize moves that claim the most territory
        score += new_cells as f64 * 200.0;
        
        score
    }

    fn evaluate_aggressive_strategy(&self, piece: &Piece, row: i32, col: i32, opp_control: &[Vec<i32>]) -> f64 {
        let mut score = 0.0;
        
        // Aggressive: push toward opponent territory
        for pr in 0..piece.height {
            for pc in 0..piece.width {
                if !piece.shape[pr][pc] {
                    continue;
                }
                
                let fr = row + pr as i32;
                let fc = col + pc as i32;
                
                if fr >= 0 && fc >= 0 && (fr as usize) < self.field_height && (fc as usize) < self.field_width {
                    let r = fr as usize;
                    let c = fc as usize;
                    
                    // Heavily prioritize cells close to opponent
                    if opp_control[r][c] > 0 && opp_control[r][c] < 8 {
                        score += 150.0 / (opp_control[r][c] as f64 + 0.5);
                    }
                    
                    // Bonus for directly adjacent to opponent
                    for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1)].iter() {
                        let nr = r as i32 + dr;
                        let nc = c as i32 + dc;
                        if nr >= 0 && nc >= 0 && (nr as usize) < self.field_height && (nc as usize) < self.field_width {
                            if self.is_opponent_cell(self.field[nr as usize][nc as usize]) {
                                score += 80.0;
                            }
                        }
                    }
                }
            }
        }
        
        score
    }

fn evaluate_early_game_strategy(&self, piece: &Piece, row: i32, col: i32) -> f64 {
    let mut score = 0.0;

    // Early game: rapid expansion and space control
    let center_r = self.field_height as i32 / 2;
    let center_c = self.field_width as i32 / 2;

    let mut avg_r = 0;
    let mut avg_c = 0;
    let mut count = 0;

    for pr in 0..piece.height {
        for pc in 0..piece.width {
            if !piece.shape[pr][pc] {
                continue;
            }

            let fr = row + pr as i32;
            let fc = col + pc as i32;

            if fr >= 0 && fc >= 0 && (fr as usize) < self.field_height && (fc as usize) < self.field_width {
                avg_r += fr;
                avg_c += fc;
                count += 1;

                // Prioritize moves that go deeper into the map
                let distance_to_center = ((fr - center_r).abs() + (fc - center_c).abs()) as f64;
                let max_distance = (center_r + center_c) as f64;
                score += (max_distance - distance_to_center) * 10.0;
            }
        }
    }

    if count > 0 {
        avg_r /= count;
        avg_c /= count;

        // Prefer moves toward center
        let dist_to_center = ((avg_r - center_r).abs() + (avg_c - center_c).abs()) as f64;
        let max_dist = (center_r + center_c) as f64;
        score += (max_dist - dist_to_center) * 8.0;
    }

    // Bonus for spreading out and claiming large areas
    let mut empty_around = 0;
    let mut cells_claimed = 0;

    for pr in 0..piece.height {
        for pc in 0..piece.width {
            if !piece.shape[pr][pc] {
                continue;
            }

            let fr = row + pr as i32;
            let fc = col + pc as i32;

            if fr >= 0 && fc >= 0 && (fr as usize) < self.field_height && (fc as usize) < self.field_width {
                let r = fr as usize;
                let c = fc as usize;

                if self.field[r][c] == Cell::Empty {
                    cells_claimed += 1;

                    // Count empty cells around the piece
                    let mut neighbors = 0;
                    for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1)].iter() {
                        let nr = r as i32 + dr;
                        let nc = c as i32 + dc;
                        if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                            if self.field[nr as usize][nc as usize] == Cell::Empty {
                                neighbors += 1;
                            }
                        }
                    }

                    // Bonus for claiming large areas
                    if neighbors > 4 {
                        empty_around += 1;
                    }
                }
            }
        }
    }

    // Prioritize moves that claim large areas
    score += empty_around as f64 * 50.0;

    score
}

    fn evaluate_position(&self, piece: &Piece, row: i32, col: i32, 
                        my_control: &[Vec<i32>], opp_control: &[Vec<i32>]) -> f64 {
        let mut score = 0.0;
        let mut piece_cells = Vec::new();
        let mut new_cells_count = 0;
        
        // Simulate the placement to check reachable territory
        let new_field = self.simulate_placement(piece, row, col);
        let (my_reachable, opp_reachable) = self.count_reachable_from_field(&new_field);
        
        // THE KEY METRIC: Territory advantage is paramount
        // We want to maximize the territory we can still reach
        let territory_advantage = my_reachable as i32 - opp_reachable as i32;
        score += territory_advantage as f64 * 100.0;
        
        // Also important: our absolute reachable territory
        score += my_reachable as f64 * 20.0;
        
        // Secondary: penalty if we're cutting ourselves off
        if my_reachable < 10 && opp_reachable > my_reachable * 2 {
            score -= 5000.0; // Avoid moves that trap us
        }
        
        // Analyze piece placement for additional bonuses
        for pr in 0..piece.height {
            for pc in 0..piece.width {
                if !piece.shape[pr][pc] {
                    continue;
                }
                
                let fr = row + pr as i32;
                let fc = col + pc as i32;
                
                if fr >= 0 && fc >= 0 && (fr as usize) < self.field_height && (fc as usize) < self.field_width {
                    let r = fr as usize;
                    let c = fc as usize;
                    piece_cells.push((r, c));
                    
                    if !self.is_my_cell(self.field[r][c]) {
                        new_cells_count += 1;
                        
                        // Moderate bonus for new territory
                        score += 50.0;
                        
                        // Check if we're in disputed/opponent territory  
                        if opp_control[r][c] > 0 && opp_control[r][c] < 10 {
                            score += 100.0 / (opp_control[r][c] as f64 + 1.0);
                        }
                    }
                }
            }
        }
        
        // Connectivity - important to stay together
        let connectivity = self.calculate_connectivity_bonus(&piece_cells);
        score += connectivity * 50.0;
        
        // Tiebreaker
        score -= row as f64 * 0.001 + col as f64 * 0.0001;

        score
    }
    
    fn calculate_connectivity_bonus(&self, piece_cells: &[(usize, usize)]) -> f64 {
        let mut bonus = 0.0;
        
        for &(r, c) in piece_cells {
            let mut connections = 0;
            for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1)].iter() {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && (nr as usize) < self.field_height && (nc as usize) < self.field_width {
                    if self.is_my_cell(self.field[nr as usize][nc as usize]) {
                        connections += 1;
                    }
                }
            }
            bonus += connections as f64;
        }
        
        bonus / piece_cells.len() as f64
    }
    
    fn calculate_center_bonus(&self, piece_cells: &[(usize, usize)]) -> f64 {
        let center_x = self.field_width as f64 / 2.0;
        let center_y = self.field_height as f64 / 2.0;
        
        let mut total_distance = 0.0;
        for &(r, c) in piece_cells {
            let dist_x = (c as f64 - center_x).abs();
            let dist_y = (r as f64 - center_y).abs();
            total_distance += dist_x + dist_y;
        }
        
        let avg_distance = total_distance / piece_cells.len() as f64;
        let max_possible_distance = center_x + center_y;
        
        // Higher bonus for being closer to center
        (max_possible_distance - avg_distance) / max_possible_distance
    }
}

// ... (parsing functions remain the same)

fn parse_player_line(line: &str) -> Option<u8> {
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
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() >= 3 && parts[0] == "Anfield" {
        let width = parts[1].parse::<usize>().ok()?;
        let height = parts[2].trim_end_matches(':').parse::<usize>().ok()?;
        return Some((height, width));
    }
    None
}

fn parse_piece_header(line: &str) -> Option<(usize, usize)> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() >= 3 && parts[0] == "Piece" {
        let width = parts[1].parse::<usize>().ok()?;
        let height = parts[2].trim_end_matches(':').parse::<usize>().ok()?;
        return Some((height, width));
    }
    None
}

fn parse_field_row(line: &str, player_num: u8) -> Option<Vec<Cell>> {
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
        return;
    };

    loop {
        let (field_height, _field_width) = if let Some(Ok(line)) = lines.next() {
            if let Some(dims) = parse_field_header(&line) {
                dims
            } else {
                eprintln!("Failed to parse field header");
                println!("0 0");
                return;
            }
        } else {
            return;
        };

        if let Some(Ok(_)) = lines.next() {
            // Skip column numbers
        } else {
            eprintln!("Unexpected end of input after field header");
            println!("0 0");
            return;
        }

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

        let (piece_height, piece_width) = if let Some(Ok(line)) = lines.next() {
            if let Some(dims) = parse_piece_header(&line) {
                dims
            } else {
                eprintln!("Failed to parse piece header");
                println!("0 0");
                return;
            }
        } else {
            return;
        };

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

        let game_state = GameState::new(player_num, field);
        let piece = Piece {
            shape: piece_shape,
            height: piece_height,
            width: piece_width,
        };

        if let Some((row, col)) = game_state.find_best_position(&piece) {
            println!("{} {}", col, row);
            io::stdout().flush().unwrap();
        } else {
            println!("0 0");
            io::stdout().flush().unwrap();
        }
    }
}