use std::io::{self, BufRead, Write};
use std::collections::{VecDeque, HashSet};
use std::time::Instant;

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
    dist_me: Vec<Vec<i16>>,
    dist_opp: Vec<Vec<i16>>,
    center_heat: Vec<Vec<i32>>,
    voronoi: Vec<Vec<i8>>,
    toward_heat: Vec<Vec<i32>>,
    geodesic_toward_heat: Vec<Vec<i32>>,
    empty_neighbor_count: Vec<Vec<u8>>,
    my_centroid: (i32, i32),
    opp_centroid: (i32, i32),
}

#[derive(Debug, Clone)]
struct Piece {
    shape: Vec<Vec<bool>>,
    height: usize,
    width: usize,
    ones: Vec<(i32, i32)>, // Filled offsets relative to top-left
    min_row: usize,
    min_col: usize,
    max_row: usize,
    max_col: usize,
}

impl GameState {
    fn new(player_num: u8, field: Vec<Vec<Cell>>) -> Self {
        let field_height = field.len();
        let field_width = if field_height > 0 { field[0].len() } else { 0 };
        
        let mut state = GameState {
            player_num,
            field,
            field_height,
            field_width,
            dist_me: vec![vec![i16::MAX; field_width]; field_height],
            dist_opp: vec![vec![i16::MAX; field_width]; field_height],
            center_heat: vec![vec![0; field_width]; field_height],
            voronoi: vec![vec![0; field_width]; field_height],
            toward_heat: vec![vec![0; field_width]; field_height],
            geodesic_toward_heat: vec![vec![0; field_width]; field_height],
            empty_neighbor_count: vec![vec![0; field_width]; field_height],
            my_centroid: (0, 0),
            opp_centroid: (0, 0),
        };
        
        state.precompute_distance_maps();
        state.precompute_center_heat();
        state.compute_centroids();
        state.build_voronoi();
        state.build_toward_heat();
        state.build_geodesic_toward_heat();
        state.build_empty_neighbor_count();
        state
    }
    
    fn precompute_distance_maps(&mut self) {
        // Multi-source BFS from my cells
        let mut queue = VecDeque::new();
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.is_my_cell(self.field[r][c]) {
                    self.dist_me[r][c] = 0;
                    queue.push_back((r, c, 0i16));
                }
            }
        }
        
        while let Some((r, c, dist)) = queue.pop_front() {
            for &(dr, dc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    let nr = nr as usize;
                    let nc = nc as usize;
                    
                    if self.field[nr][nc] == Cell::Empty && self.dist_me[nr][nc] > dist + 1 {
                        self.dist_me[nr][nc] = dist + 1;
                        queue.push_back((nr, nc, dist + 1));
                    }
                }
            }
        }
        
        // Multi-source BFS from opponent cells
        queue.clear();
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.is_opponent_cell(self.field[r][c]) {
                    self.dist_opp[r][c] = 0;
                    queue.push_back((r, c, 0i16));
                }
            }
        }
        
        while let Some((r, c, dist)) = queue.pop_front() {
            for &(dr, dc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    let nr = nr as usize;
                    let nc = nc as usize;
                    
                    if self.field[nr][nc] == Cell::Empty && self.dist_opp[nr][nc] > dist + 1 {
                        self.dist_opp[nr][nc] = dist + 1;
                        queue.push_back((nr, nc, dist + 1));
                    }
                }
            }
        }
    }
    
    fn precompute_center_heat(&mut self) {
        let center_r = self.field_height as i32 / 2;
        let center_c = self.field_width as i32 / 2;
        let max_dist = center_r + center_c;
        
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                let dist = (r as i32 - center_r).abs() + (c as i32 - center_c).abs();
                self.center_heat[r][c] = (max_dist - dist).max(0);
            }
        }
    }
    
    fn compute_centroids(&mut self) {
        let mut my_sum_r = 0i64;
        let mut my_sum_c = 0i64;
        let mut my_count = 0i64;
        let mut opp_sum_r = 0i64;
        let mut opp_sum_c = 0i64;
        let mut opp_count = 0i64;
        
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.is_my_cell(self.field[r][c]) {
                    my_sum_r += r as i64;
                    my_sum_c += c as i64;
                    my_count += 1;
                } else if self.is_opponent_cell(self.field[r][c]) {
                    opp_sum_r += r as i64;
                    opp_sum_c += c as i64;
                    opp_count += 1;
                }
            }
        }
        
        self.my_centroid = if my_count > 0 {
            ((my_sum_r / my_count) as i32, (my_sum_c / my_count) as i32)
        } else {
            (self.field_height as i32 / 2, self.field_width as i32 / 2)
        };
        
        self.opp_centroid = if opp_count > 0 {
            ((opp_sum_r / opp_count) as i32, (opp_sum_c / opp_count) as i32)
        } else {
            (self.field_height as i32 / 2, self.field_width as i32 / 2)
        };
    }
    
    fn build_voronoi(&mut self) {
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                let dme = self.dist_me[r][c];
                let dopp = self.dist_opp[r][c];
                
                self.voronoi[r][c] = if dme >= i16::MAX && dopp >= i16::MAX {
                    0 // Unreachable
                } else if dopp > dme {
                    1 // My territory
                } else if dopp == dme {
                    0 // Contested
                } else {
                    -1 // Opponent territory
                };
            }
        }
    }
    
    fn build_dist_maps_on(&self, buffer: &Vec<Vec<Cell>>, dist_me: &mut Vec<Vec<i16>>, dist_opp: &mut Vec<Vec<i16>>) {
        // Reset
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                dist_me[r][c] = i16::MAX;
                dist_opp[r][c] = i16::MAX;
            }
        }
        
        let mut queue = VecDeque::new();
        
        // BFS from my cells
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.is_my_cell(buffer[r][c]) {
                    dist_me[r][c] = 0;
                    queue.push_back((r, c, 0i16));
                }
            }
        }
        
        while let Some((r, c, dist)) = queue.pop_front() {
            for &(dr, dc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    let nr = nr as usize;
                    let nc = nc as usize;
                    
                    if buffer[nr][nc] == Cell::Empty && dist_me[nr][nc] > dist + 1 {
                        dist_me[nr][nc] = dist + 1;
                        queue.push_back((nr, nc, dist + 1));
                    }
                }
            }
        }
        
        // BFS from opponent cells
        queue.clear();
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.is_opponent_cell(buffer[r][c]) {
                    dist_opp[r][c] = 0;
                    queue.push_back((r, c, 0i16));
                }
            }
        }
        
        while let Some((r, c, dist)) = queue.pop_front() {
            for &(dr, dc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    let nr = nr as usize;
                    let nc = nc as usize;
                    
                    if buffer[nr][nc] == Cell::Empty && dist_opp[nr][nc] > dist + 1 {
                        dist_opp[nr][nc] = dist + 1;
                        queue.push_back((nr, nc, dist + 1));
                    }
                }
            }
        }
    }
    
    fn voronoi_delta_band(&self, buffer: &Vec<Vec<Cell>>, new_my_seeds: &[(usize, usize)], radius: i16, 
                          dist_me: &Vec<Vec<i16>>, dist_opp: &Vec<Vec<i16>>) -> i32 {
        let mut visited_me = vec![vec![false; self.field_width]; self.field_height];
        let mut visited_opp = vec![vec![false; self.field_width]; self.field_height];
        let mut queue = VecDeque::new();
        
        // BFS from new_my_seeds
        for &(r, c) in new_my_seeds {
            queue.push_back((r, c, 0i16));
            visited_me[r][c] = true;
        }
        
        while let Some((r, c, depth)) = queue.pop_front() {
            if depth >= radius {
                continue;
            }
            
            for &(dr, dc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    let nr = nr as usize;
                    let nc = nc as usize;
                    
                    if !visited_me[nr][nc] && buffer[nr][nc] == Cell::Empty {
                        visited_me[nr][nc] = true;
                        queue.push_back((nr, nc, depth + 1));
                    }
                }
            }
        }
        
        // BFS from opponent cells
        queue.clear();
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.is_opponent_cell(buffer[r][c]) {
                    queue.push_back((r, c, 0i16));
                    visited_opp[r][c] = true;
                }
            }
        }
        
        while let Some((r, c, depth)) = queue.pop_front() {
            if depth >= radius {
                continue;
            }
            
            for &(dr, dc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    let nr = nr as usize;
                    let nc = nc as usize;
                    
                    if !visited_opp[nr][nc] && buffer[nr][nc] == Cell::Empty {
                        visited_opp[nr][nc] = true;
                        queue.push_back((nr, nc, depth + 1));
                    }
                }
            }
        }
        
        // Count within band
        let mut my_wins = 0;
        let mut opp_wins = 0;
        
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if (visited_me[r][c] || visited_opp[r][c]) && buffer[r][c] == Cell::Empty {
                    let dme = dist_me[r][c];
                    let dopp = dist_opp[r][c];
                    
                    if dme < dopp {
                        my_wins += 1;
                    } else if dopp < dme {
                        opp_wins += 1;
                    }
                }
            }
        }
        
        my_wins - opp_wins
    }
    
    fn reachable_count_from_frontier(&self, buffer: &Vec<Vec<Cell>>, seeds: &[(usize, usize)]) -> usize {
        let mut visited = vec![vec![false; self.field_width]; self.field_height];
        let mut queue = VecDeque::new();
        let mut count = 0;
        
        for &(r, c) in seeds {
            if buffer[r][c] == Cell::Empty && !visited[r][c] {
                queue.push_back((r, c));
                visited[r][c] = true;
            }
        }
        
        while let Some((r, c)) = queue.pop_front() {
            count += 1;
            
            for &(dr, dc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    let nr = nr as usize;
                    let nc = nc as usize;
                    
                    if !visited[nr][nc] && buffer[nr][nc] == Cell::Empty {
                        visited[nr][nc] = true;
                        queue.push_back((nr, nc));
                    }
                }
            }
        }
        
        count
    }
    
    fn build_geodesic_toward_heat(&mut self) {
        // Find nearest opponent cell from my centroid
        let mut queue = VecDeque::new();
        let mut visited = vec![vec![false; self.field_width]; self.field_height];
        let mut parent = vec![vec![None; self.field_width]; self.field_height];
        
        let start = (self.my_centroid.0 as usize, self.my_centroid.1 as usize);
        if start.0 >= self.field_height || start.1 >= self.field_width {
            return;
        }
        
        queue.push_back(start);
        visited[start.0][start.1] = true;
        
        let mut target = None;
        
        while let Some((r, c)) = queue.pop_front() {
            if self.is_opponent_cell(self.field[r][c]) {
                target = Some((r, c));
                break;
            }
            
            for &(dr, dc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    let nr = nr as usize;
                    let nc = nc as usize;
                    
                    if !visited[nr][nc] {
                        visited[nr][nc] = true;
                        parent[nr][nc] = Some((r, c));
                        queue.push_back((nr, nc));
                    }
                }
            }
        }
        
        if target.is_none() {
            return;
        }
        
        // Trace path back
        let mut path = Vec::new();
        let mut current = target.unwrap();
        path.push(current);
        
        while let Some(p) = parent[current.0][current.1] {
            path.push(p);
            current = p;
            if path.len() > 1000 {
                break;
            }
        }
        
        // Build heat map along corridor
        for &(pr, pc) in &path {
            for r in pr.saturating_sub(3)..=(pr + 3).min(self.field_height - 1) {
                for c in pc.saturating_sub(3)..=(pc + 3).min(self.field_width - 1) {
                    let dist = ((r as i32 - pr as i32).abs() + (c as i32 - pc as i32).abs()) as i32;
                    let heat = (6 - dist).max(0);
                    self.geodesic_toward_heat[r][c] = self.geodesic_toward_heat[r][c].max(heat);
                }
            }
        }
    }
    
    fn build_toward_heat(&mut self) {
        let dr = self.opp_centroid.0 - self.my_centroid.0;
        let dc = self.opp_centroid.1 - self.my_centroid.1;
        
        if dr == 0 && dc == 0 {
            // No direction, keep all zeros
            return;
        }
        
        let norm = ((dr * dr + dc * dc) as f64).sqrt();
        let dir_r = dr as f64 / norm;
        let dir_c = dc as f64 / norm;
        
        let mut min_proj = f64::MAX;
        let mut max_proj = f64::MIN;
        
        // First pass: find min/max projection
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                let rel_r = r as f64 - self.my_centroid.0 as f64;
                let rel_c = c as f64 - self.my_centroid.1 as f64;
                let proj = rel_r * dir_r + rel_c * dir_c;
                min_proj = min_proj.min(proj);
                max_proj = max_proj.max(proj);
            }
        }
        
        let range = if max_proj > min_proj { max_proj - min_proj } else { 1.0 };
        
        // Second pass: normalize to 0..16
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                let rel_r = r as f64 - self.my_centroid.0 as f64;
                let rel_c = c as f64 - self.my_centroid.1 as f64;
                let proj = rel_r * dir_r + rel_c * dir_c;
                let normalized = ((proj - min_proj) / range * 16.0) as i32;
                self.toward_heat[r][c] = normalized.clamp(0, 16);
            }
        }
    }
    
    fn build_empty_neighbor_count(&mut self) {
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                let mut count = 0u8;
                for &(dr, dc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let nr = r as i32 + dr;
                    let nc = c as i32 + dc;
                    
                    if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                        if self.field[nr as usize][nc as usize] == Cell::Empty {
                            count += 1;
                        }
                    }
                }
                self.empty_neighbor_count[r][c] = count;
            }
        }
    }

    fn is_my_cell(&self, cell: Cell) -> bool {
        matches!(cell, Cell::MyPiece | Cell::MyLast)
    }

    fn is_opponent_cell(&self, cell: Cell) -> bool {
        matches!(cell, Cell::OpponentPiece | Cell::OpponentLast)
    }
    
    fn build_frontier(&self) -> Vec<(usize, usize)> {
        let mut frontier = Vec::new();
        
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.field[r][c] != Cell::Empty {
                    continue;
                }
                
                // Check if any 4-adjacent cell is mine
                for &(dr, dc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let nr = r as i32 + dr;
                    let nc = c as i32 + dc;
                    
                    if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                        if self.is_my_cell(self.field[nr as usize][nc as usize]) {
                            frontier.push((r, c));
                            break;
                        }
                    }
                }
            }
        }
        
        frontier
    }
    
    fn build_frontier2(&self, frontier: &[(usize, usize)]) -> Vec<(usize, usize)> {
        let mut frontier2 = Vec::new();
        let mut visited = HashSet::new();
        
        for &(r, c) in frontier {
            visited.insert((r, c));
        }
        
        for &(r, c) in frontier {
            for &(dr, dc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    let nru = nr as usize;
                    let ncu = nc as usize;
                    
                    if self.field[nru][ncu] == Cell::Empty && !visited.contains(&(nru, ncu)) {
                        visited.insert((nru, ncu));
                        frontier2.push((nru, ncu));
                    }
                }
            }
        }
        
        frontier2
    }
    
    #[inline]
    fn can_place_piece_fast(&self, piece: &Piece, origin_r: i32, origin_c: i32) -> bool {
        let mut overlaps = 0;
        
        for &(dr, dc) in &piece.ones {
            let r = origin_r + dr;
            let c = origin_c + dc;
            
            // Out of bounds
            if r < 0 || c < 0 || r >= self.field_height as i32 || c >= self.field_width as i32 {
                return false;
            }
            
            let cell = self.field[r as usize][c as usize];
            
            // Reject if opponent
            if self.is_opponent_cell(cell) {
                return false;
            }
            
            // Count overlaps with my cells
            if self.is_my_cell(cell) {
                overlaps += 1;
                if overlaps > 1 {
                    return false; // Early exit
                }
            }
        }
        
        overlaps == 1
    }

    fn evaluate_placement_fast(&self, piece: &Piece, origin_r: i32, origin_c: i32, filled_ratio: f64, is_large: bool, is_far: bool,
                               buffer: &Vec<Vec<Cell>>, buffer_dist_me: &Vec<Vec<i16>>, buffer_dist_opp: &Vec<Vec<i16>>) -> i32 {
        let mut claim_score = 0;
        let mut pressure = 0;
        let mut safety = 0;
        let mut center = 0;
        let mut contact_with_opp_walls = 0;
        let mut geodesic_toward = 0;
        
        // Covered cells
        let mut covered_cells = Vec::with_capacity(piece.ones.len());
        let mut new_my_seeds = Vec::new();
        
        for &(dr, dc) in &piece.ones {
            let r = origin_r + dr;
            let c = origin_c + dc;
            let ru = r as usize;
            let cu = c as usize;
            
            covered_cells.push((ru, cu));
            
            if self.field[ru][cu] == Cell::Empty {
                claim_score += 1;
                new_my_seeds.push((ru, cu));
            }
            
            // Use original distance maps for quick metrics
            let dopp = self.dist_opp[ru][cu];
            let dme = self.dist_me[ru][cu];
            
            if dopp < i16::MAX {
                pressure += (16 - dopp as i32).max(0);
            }
            if dme < i16::MAX {
                safety += (16 - dme as i32).max(0);
            }
            center += self.center_heat[ru][cu];
            geodesic_toward += self.geodesic_toward_heat[ru][cu];
            
            // Contact with opponent walls
            for &(ddr, ddc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nr = r + ddr;
                let nc = c + ddc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    if self.is_opponent_cell(self.field[nr as usize][nc as usize]) {
                        contact_with_opp_walls += 1;
                        break;
                    }
                }
            }
        }
        
        // Frontier liberties
        let mut visited = HashSet::new();
        for &(r, c) in &covered_cells {
            for &(dr, dc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    let nru = nr as usize;
                    let ncu = nc as usize;
                    
                    if self.field[nru][ncu] == Cell::Empty && !visited.contains(&(nru, ncu)) {
                        visited.insert((nru, ncu));
                    }
                }
            }
        }
        let frontier_liberties = visited.len() as i32;
        
        // Voronoi delta and seal risk only when really needed
        let (vor_delta, seal_risk) = if !is_large && filled_ratio > 0.5 {
            let vd = if !new_my_seeds.is_empty() && is_far {
                self.voronoi_delta_band(buffer, &new_my_seeds, 15, buffer_dist_me, buffer_dist_opp)
            } else {
                0
            };
            
            let sr = if filled_ratio > 0.7 {
                let my_frontier_after: Vec<(usize, usize)> = visited.into_iter().collect();
                let my_reach = self.reachable_count_from_frontier(buffer, &my_frontier_after);
                
                let opp_frontier = self.build_frontier_for_opponent(buffer);
                let opp_reach = self.reachable_count_from_frontier(buffer, &opp_frontier);
                (opp_reach as i32 - my_reach as i32).max(0)
            } else {
                0
            };
            
            (vd, sr)
        } else {
            (0, 0)
        };
        
        // Self-fragmentation with optimizations
        let self_fragmentation = if claim_score >= piece.ones.len() as i32 - 1 {
            0
        } else {
            let mut my_touched_cells = Vec::new();
            for &(r, c) in &covered_cells {
                for &(dr, dc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let nr = r as i32 + dr;
                    let nc = c as i32 + dc;
                    
                    if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                        if self.is_my_cell(self.field[nr as usize][nc as usize]) {
                            my_touched_cells.push((nr as usize, nc as usize));
                        }
                    }
                }
            }
            
            if my_touched_cells.len() <= 1 {
                0
            } else {
                self.count_components(&my_touched_cells)
            }
        };
        
        // Dynamic weights - tuned for terminator
        let (w_claim, w_liberties, w_pressure, w_center, w_safety, w_vor, w_geodesic_toward, w_contact, w_seal) = 
            if is_large || is_far {
                if filled_ratio >= 0.7 {
                    (80, 16, 12, 0, 2, 20, 0, -12, -10)
                } else if filled_ratio >= 0.4 {
                    (70, 18, 10, 0, 2, 20, 5, -8, -6)
                } else {
                    (70, 18, 10, 0, 0, 20, 5, -3, -4)
                }
            } else {
                // Medium/small maps - ultra aggressive expansion
                if filled_ratio < 0.4 {
                    (100, 40, 25, 0, 0, 0, 0, 0, 0)
                } else if filled_ratio < 0.7 {
                    (100, 35, 20, 0, 1, 0, 0, -12, 0)
                } else {
                    (100, 30, 15, 0, 2, 0, 0, -20, 0)
                }
            };
        
        w_claim * claim_score
            + w_liberties * frontier_liberties
            + w_pressure * pressure
            + w_center * center
            + w_safety * safety
            + w_vor * vor_delta
            + w_geodesic_toward * geodesic_toward
            + w_contact * contact_with_opp_walls
            + w_seal * seal_risk
            - 5 * self_fragmentation
    }
    
    fn count_components(&self, cells: &[(usize, usize)]) -> i32 {
        if cells.is_empty() {
            return 0;
        }
        
        let mut cell_set: HashSet<(usize, usize)> = cells.iter().cloned().collect();
        let mut components = 0;
        
        while !cell_set.is_empty() {
            let start = *cell_set.iter().next().unwrap();
            let mut queue = VecDeque::new();
            queue.push_back(start);
            cell_set.remove(&start);
            components += 1;
            
            while let Some((r, c)) = queue.pop_front() {
                for &(dr, dc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let nr = r as i32 + dr;
                    let nc = c as i32 + dc;
                    
                    if nr >= 0 && nc >= 0 {
                        let cell = (nr as usize, nc as usize);
                        if cell_set.contains(&cell) {
                            cell_set.remove(&cell);
                            queue.push_back(cell);
                        }
                    }
                }
            }
        }
        
        components
    }



    fn find_best_position(&self, piece: &Piece) -> Option<(usize, usize)> {
        let start_time = Instant::now();
        let budget_ms = 90;
        
        // Calculate filled ratio
        let mut my_count = 0;
        let mut opp_count = 0;
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.is_my_cell(self.field[r][c]) {
                    my_count += 1;
                } else if self.is_opponent_cell(self.field[r][c]) {
                    opp_count += 1;
                }
            }
        }
        let total_cells = self.field_height * self.field_width;
        let filled_ratio = (my_count + opp_count) as f64 / total_cells as f64;
        
        // Board characteristics
        let board_area = self.field_height * self.field_width;
        let is_large = board_area >= 4000;
        let separation = (self.my_centroid.0 - self.opp_centroid.0).abs() 
                       + (self.my_centroid.1 - self.opp_centroid.1).abs();
        let separation_threshold = (self.field_height + self.field_width) as i32 / 3;
        let is_far = separation >= separation_threshold;
        
        // Frontier generation - simplified for large maps
        let frontier = self.build_frontier();
        let frontier_cells: Vec<(usize, usize)> = if is_large {
            // For 100x100, just use primary frontier
            frontier
        } else if is_far {
            let frontier2 = self.build_frontier2(&frontier);
            frontier.into_iter().chain(frontier2.into_iter()).collect()
        } else {
            frontier
        };
        
        // Adaptive candidate cap - minimal for 100x100
        let cap = if is_large {
            (200usize).min(2 * piece.ones.len() * frontier_cells.len().min(50))
        } else if is_far {
            (800usize).min(4 * piece.ones.len() * frontier_cells.len().min(100))
        } else {
            (1500usize).min(8 * piece.ones.len() * frontier_cells.len().min(180))
        };
        
        // Generate and pre-order candidates
        let mut seen = HashSet::new();
        let mut pre_candidates = Vec::new();
        
        for &(fr, fc) in &frontier_cells {
            if pre_candidates.len() >= cap {
                break;
            }
            
            for &(dr, dc) in &piece.ones {
                if pre_candidates.len() >= cap {
                    break;
                }
                
                let origin_r = fr as i32 - dr;
                let origin_c = fc as i32 - dc;
                
                // Skip invalid positions
                if origin_r < 0 || origin_c < 0 
                    || origin_r >= self.field_height as i32 
                    || origin_c >= self.field_width as i32 {
                    continue;
                }
                
                if seen.contains(&(origin_r, origin_c)) {
                    continue;
                }
                seen.insert((origin_r, origin_c));
                
                if self.can_place_piece_fast(piece, origin_r, origin_c) {
                    // Compute cheap bound
                    let mut claim = 0;
                    let mut liberties = 0;
                    let mut lib_set = HashSet::new();
                    
                    for &(pdr, pdc) in &piece.ones {
                        let r = origin_r + pdr;
                        let c = origin_c + pdc;
                        if self.field[r as usize][c as usize] == Cell::Empty {
                            claim += 1;
                        }
                        
                        for &(ldr, ldc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                            let nr = r + ldr;
                            let nc = c + ldc;
                            if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                                if self.field[nr as usize][nc as usize] == Cell::Empty && !lib_set.contains(&(nr, nc)) {
                                    lib_set.insert((nr, nc));
                                    liberties += 1;
                                }
                            }
                        }
                    }
                    
                    let bound = 3 * claim + 2 * liberties;
                    pre_candidates.push((bound, origin_r, origin_c));
                }
            }
        }
        
        if pre_candidates.is_empty() {
            return None;
        }
        
        // Sort by bound descending
        pre_candidates.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        
        // Full evaluation on top candidates
        let mut candidates = Vec::new();
        let mut buffer = self.field.clone();
        let mut buffer_dist_me = vec![vec![i16::MAX; self.field_width]; self.field_height];
        let mut buffer_dist_opp = vec![vec![i16::MAX; self.field_width]; self.field_height];
        
        for (_, origin_r, origin_c) in pre_candidates.iter().take(cap) {
            // Apply move to buffer
            for r in 0..self.field_height {
                for c in 0..self.field_width {
                    buffer[r][c] = self.field[r][c];
                }
            }
            
            for &(dr, dc) in &piece.ones {
                let r = (*origin_r + dr) as usize;
                let c = (*origin_c + dc) as usize;
                if self.field[r][c] == Cell::Empty {
                    buffer[r][c] = Cell::MyPiece;
                }
            }
            
            // Build distance maps on buffer only for small/medium maps
            if !is_large {
                self.build_dist_maps_on(&buffer, &mut buffer_dist_me, &mut buffer_dist_opp);
            }
            
            let score = self.evaluate_placement_fast(piece, *origin_r, *origin_c, filled_ratio, is_large, is_far,
                                                     &buffer, &buffer_dist_me, &buffer_dist_opp);
            candidates.push((score, *origin_r, *origin_c));
        }
        
        // Sort by score
        candidates.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        
        // Look-ahead with time budget
        let k = if is_large {
            1  // No look-ahead for 100x100 maps
        } else if is_far {
            12.min(candidates.len())
        } else if board_area > 1000 {
            24.min(candidates.len())  // Moderate look-ahead
        } else {
            12.min(candidates.len())
        };
        
        let mut best_final_value = i32::MIN;
        let mut best_pos = (candidates[0].1, candidates[0].2);
        
        for i in 0..k {
            if start_time.elapsed().as_millis() > budget_ms as u128 {
                break;
            }
            
            let (my_score, origin_r, origin_c) = candidates[i];
            
            // Apply my move
            for r in 0..self.field_height {
                for c in 0..self.field_width {
                    buffer[r][c] = self.field[r][c];
                }
            }
            
            for &(dr, dc) in &piece.ones {
                let r = (origin_r + dr) as usize;
                let c = (origin_c + dc) as usize;
                if self.field[r][c] == Cell::Empty {
                    buffer[r][c] = Cell::MyPiece;
                }
            }
            
            // Fresh distance maps for opponent evaluation
            self.build_dist_maps_on(&buffer, &mut buffer_dist_me, &mut buffer_dist_opp);
            
            // Generate opponent candidates
            let opp_frontier = self.build_frontier_for_opponent(&buffer);
            let opp_frontier_cells: Vec<(usize, usize)> = if is_large || is_far {
                let opp_f2 = self.build_frontier2_for_opponent(&buffer, &opp_frontier);
                opp_frontier.into_iter().chain(opp_f2.into_iter()).collect()
            } else {
                opp_frontier
            };
            
            let mut opp_seen = HashSet::new();
            let mut opp_candidates = Vec::new();
            let opp_limit = if is_large || is_far { 64 } else { 48 };
            
            for &(ofr, ofc) in &opp_frontier_cells {
                if opp_candidates.len() >= opp_limit {
                    break;
                }
                
                for &(dr, dc) in &piece.ones {
                    if opp_candidates.len() >= opp_limit {
                        break;
                    }
                    
                    let o_origin_r = ofr as i32 - dr;
                    let o_origin_c = ofc as i32 - dc;
                    
                    // Skip invalid positions
                    if o_origin_r < 0 || o_origin_c < 0 
                        || o_origin_r >= self.field_height as i32 
                        || o_origin_c >= self.field_width as i32 {
                        continue;
                    }
                    
                    if opp_seen.contains(&(o_origin_r, o_origin_c)) {
                        continue;
                    }
                    opp_seen.insert((o_origin_r, o_origin_c));
                    
                    if self.can_place_piece_fast_for_opponent(&buffer, piece, o_origin_r, o_origin_c) {
                        let opp_score = self.evaluate_placement_for_opponent(&buffer, piece, o_origin_r, o_origin_c, 
                                                                             filled_ratio, is_large, is_far,
                                                                             &buffer_dist_me, &buffer_dist_opp);
                        opp_candidates.push(opp_score);
                    }
                }
            }
            
            let opp_best_score = opp_candidates.into_iter().max().unwrap_or(0);
            let final_value = my_score - opp_best_score;
            
            if final_value > best_final_value {
                best_final_value = final_value;
                best_pos = (origin_r, origin_c);
            }
        }
        
        Some((best_pos.0 as usize, best_pos.1 as usize))
    }
    
    fn build_frontier_for_opponent(&self, buffer: &[Vec<Cell>]) -> Vec<(usize, usize)> {
        let mut frontier = Vec::new();
        
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if buffer[r][c] != Cell::Empty {
                    continue;
                }
                
                for &(dr, dc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let nr = r as i32 + dr;
                    let nc = c as i32 + dc;
                    
                    if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                        if self.is_opponent_cell(buffer[nr as usize][nc as usize]) {
                            frontier.push((r, c));
                            break;
                        }
                    }
                }
            }
        }
        
        frontier
    }
    
    fn build_frontier2_for_opponent(&self, buffer: &[Vec<Cell>], frontier: &[(usize, usize)]) -> Vec<(usize, usize)> {
        let mut frontier2 = Vec::new();
        let mut visited = HashSet::new();
        
        for &(r, c) in frontier {
            visited.insert((r, c));
        }
        
        for &(r, c) in frontier {
            for &(dr, dc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    let nru = nr as usize;
                    let ncu = nc as usize;
                    
                    if buffer[nru][ncu] == Cell::Empty && !visited.contains(&(nru, ncu)) {
                        visited.insert((nru, ncu));
                        frontier2.push((nru, ncu));
                    }
                }
            }
        }
        
        frontier2
    }
    
    fn can_place_piece_fast_for_opponent(&self, buffer: &[Vec<Cell>], piece: &Piece, origin_r: i32, origin_c: i32) -> bool {
        let mut overlaps = 0;
        
        for &(dr, dc) in &piece.ones {
            let r = origin_r + dr;
            let c = origin_c + dc;
            
            if r < 0 || c < 0 || r >= self.field_height as i32 || c >= self.field_width as i32 {
                return false;
            }
            
            let cell = buffer[r as usize][c as usize];
            
            if self.is_my_cell(cell) {
                return false;
            }
            
            if self.is_opponent_cell(cell) {
                overlaps += 1;
                if overlaps > 1 {
                    return false;
                }
            }
        }
        
        overlaps == 1
    }
    
    fn evaluate_placement_for_opponent(&self, buffer: &[Vec<Cell>], piece: &Piece, origin_r: i32, origin_c: i32, 
                                       filled_ratio: f64, is_large: bool, is_far: bool,
                                       buffer_dist_me: &Vec<Vec<i16>>, _buffer_dist_opp: &Vec<Vec<i16>>) -> i32 {
        let mut claim_score = 0;
        let mut pressure = 0;
        let mut center = 0;
        let mut liberties_count = 0;
        
        let mut covered_cells = Vec::new();
        let mut lib_set = HashSet::new();
        
        for &(dr, dc) in &piece.ones {
            let r = origin_r + dr;
            let c = origin_c + dc;
            let ru = r as usize;
            let cu = c as usize;
            
            covered_cells.push((ru, cu));
            
            if buffer[ru][cu] == Cell::Empty {
                claim_score += 1;
            }
            
            // Opponent uses buffer distance maps with roles swapped
            let dme = buffer_dist_me[ru][cu];
            if dme < i16::MAX {
                pressure += (16 - dme as i32).max(0);
            }
            center += self.center_heat[ru][cu];
            
            // Count liberties
            for &(ldr, ldc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nr = r + ldr;
                let nc = c + ldc;
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    if buffer[nr as usize][nc as usize] == Cell::Empty && !lib_set.contains(&(nr, nc)) {
                        lib_set.insert((nr, nc));
                        liberties_count += 1;
                    }
                }
            }
        }
        
        // Dynamic weights (matching player)
        let (w_claim, w_liberties, w_pressure, w_center) = 
            if is_large || is_far {
                if filled_ratio >= 0.7 {
                    (80, 16, 8, 0)
                } else if filled_ratio >= 0.4 {
                    (70, 16, 6, 0)
                } else {
                    (70, 16, 6, 0)
                }
            } else {
                if filled_ratio < 0.2 {
                    (50, 12, 10, 6)
                } else if filled_ratio < 0.6 {
                    (50, 12, 10, 6)
                } else {
                    (70, 8, 4, 0)
                }
            };
        
        w_claim * claim_score + w_liberties * liberties_count + w_pressure * pressure + w_center * center
    }
}

fn preprocess_piece(shape: Vec<Vec<bool>>, height: usize, width: usize) -> Piece {
    let mut min_row = height;
    let mut min_col = width;
    let mut max_row = 0;
    let mut max_col = 0;
    let mut ones = Vec::new();
    
    // Find bounding box and collect filled cells
    for r in 0..height {
        for c in 0..width {
            if shape[r][c] {
                ones.push((r as i32, c as i32));
                min_row = min_row.min(r);
                min_col = min_col.min(c);
                max_row = max_row.max(r);
                max_col = max_col.max(c);
            }
        }
    }
    
    // If no filled cells, use defaults
    if ones.is_empty() {
        min_row = 0;
        min_col = 0;
        max_row = 0;
        max_col = 0;
    }
    
    Piece {
        shape,
        height,
        width,
        ones,
        min_row,
        min_col,
        max_row,
        max_col,
    }
}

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
        let piece = preprocess_piece(piece_shape, piece_height, piece_width);

        if let Some((row, col)) = game_state.find_best_position(&piece) {
            println!("{} {}", col, row);
            io::stdout().flush().unwrap();
        } else {
            println!("0 0");
            io::stdout().flush().unwrap();
        }
    }
}