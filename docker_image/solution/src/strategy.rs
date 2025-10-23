use crate::game_state::{GameState, Cell, Piece};
use std::collections::{HashSet, VecDeque};
use std::time::Instant;

impl GameState {
    pub fn find_best_position(&self, piece: &Piece) -> Option<(usize, usize)> {
        let start_time = Instant::now();
        let budget_ms = 90;
        
        let (filled_ratio, is_large, is_far) = self.get_board_characteristics();
        let frontier_cells = self.generate_frontier(is_large, is_far);
        let cap = self.get_candidate_cap(is_large, is_far);
        
        let pre_candidates = self.generate_pre_candidates(piece, &frontier_cells, cap)?;
        let mut candidates = self.evaluate_candidates(piece, &pre_candidates, cap, filled_ratio, is_large, is_far);
        
        self.minimax_search(piece, &mut candidates, filled_ratio, is_large, is_far, start_time, budget_ms)
    }
    
    fn get_board_characteristics(&self) -> (f64, bool, bool) {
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
        
        let board_area = self.field_height * self.field_width;
        let is_large = board_area >= 4000;
        let separation = (self.my_centroid.0 - self.opp_centroid.0).abs() 
                       + (self.my_centroid.1 - self.opp_centroid.1).abs();
        let separation_threshold = (self.field_height + self.field_width) as i32 / 3;
        let is_far = separation >= separation_threshold;
        
        (filled_ratio, is_large, is_far)
    }
    
    fn generate_frontier(&self, is_large: bool, is_far: bool) -> Vec<(usize, usize)> {
        let frontier = self.build_frontier();
        if is_large {
            frontier
        } else if is_far {
            let frontier2 = self.build_frontier2(&frontier);
            frontier.into_iter().chain(frontier2.into_iter()).collect()
        } else {
            frontier
        }
    }
    
    fn get_candidate_cap(&self, is_large: bool, is_far: bool) -> usize {
        if is_large {
            200
        } else if is_far {
            800
        } else {
            1500
        }
    }
    
    fn generate_pre_candidates(&self, piece: &Piece, frontier_cells: &[(usize, usize)], cap: usize) -> Option<Vec<(i32, i32, i32)>> {
        let mut seen = HashSet::new();
        let mut pre_candidates = Vec::new();
        
        for &(fr, fc) in frontier_cells {
            if pre_candidates.len() >= cap {
                break;
            }
            
            for &(dr, dc) in &piece.ones {
                if pre_candidates.len() >= cap {
                    break;
                }
                
                let origin_r = fr as i32 - dr;
                let origin_c = fc as i32 - dc;
                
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
                    let bound = self.compute_bound(piece, origin_r, origin_c);
                    pre_candidates.push((bound, origin_r, origin_c));
                }
            }
        }
        
        if pre_candidates.is_empty() {
            return None;
        }
        
        pre_candidates.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        Some(pre_candidates)
    }
    
    fn compute_bound(&self, piece: &Piece, origin_r: i32, origin_c: i32) -> i32 {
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
        
        3 * claim + 2 * liberties
    }
    
    fn evaluate_candidates(&self, piece: &Piece, pre_candidates: &[(i32, i32, i32)], cap: usize, 
                           filled_ratio: f64, is_large: bool, is_far: bool) -> Vec<(i32, i32, i32)> {
        let mut candidates = Vec::new();
        let mut buffer = self.field.clone();
        let mut buffer_dist_me = vec![vec![i16::MAX; self.field_width]; self.field_height];
        let mut buffer_dist_opp = vec![vec![i16::MAX; self.field_width]; self.field_height];
        
        for (_, origin_r, origin_c) in pre_candidates.iter().take(cap) {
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
            
            if !is_large {
                self.build_dist_maps_on(&buffer, &mut buffer_dist_me, &mut buffer_dist_opp);
            }
            
            let score = self.evaluate_placement_fast(piece, *origin_r, *origin_c, filled_ratio, is_large, is_far,
                                                     &buffer, &buffer_dist_me, &buffer_dist_opp);
            candidates.push((score, *origin_r, *origin_c));
        }
        
        candidates.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        candidates
    }
    
    fn minimax_search(&self, piece: &Piece, candidates: &[(i32, i32, i32)], filled_ratio: f64, 
                      is_large: bool, is_far: bool, start_time: Instant, budget_ms: u64) -> Option<(usize, usize)> {
        let board_area = self.field_height * self.field_width;
        let k = if is_large {
            1
        } else if is_far {
            12.min(candidates.len())
        } else if board_area > 1000 {
            24.min(candidates.len())
        } else {
            12.min(candidates.len())
        };
        
        let mut best_final_value = i32::MIN;
        let mut best_pos = (candidates[0].1, candidates[0].2);
        
        let mut buffer = self.field.clone();
        let mut buffer_dist_me = vec![vec![i16::MAX; self.field_width]; self.field_height];
        let mut buffer_dist_opp = vec![vec![i16::MAX; self.field_width]; self.field_height];
        
        for i in 0..k {
            if start_time.elapsed().as_millis() > budget_ms as u128 {
                break;
            }
            
            let (my_score, origin_r, origin_c) = candidates[i];
            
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
            
            self.build_dist_maps_on(&buffer, &mut buffer_dist_me, &mut buffer_dist_opp);
            
            let opp_best_score = self.evaluate_opponent_response(piece, &buffer, filled_ratio, is_large, is_far, &buffer_dist_me, &buffer_dist_opp);
            let final_value = my_score - opp_best_score;
            
            if final_value > best_final_value {
                best_final_value = final_value;
                best_pos = (origin_r, origin_c);
            }
        }
        
        Some((best_pos.0 as usize, best_pos.1 as usize))
    }
    
    fn evaluate_opponent_response(&self, piece: &Piece, buffer: &[Vec<Cell>], filled_ratio: f64, 
                                   is_large: bool, is_far: bool, buffer_dist_me: &[Vec<i16>], buffer_dist_opp: &[Vec<i16>]) -> i32 {
        let opp_frontier = self.build_frontier_for_opponent(buffer);
        let opp_frontier_cells: Vec<(usize, usize)> = if is_large || is_far {
            let opp_f2 = self.build_frontier2_for_opponent(buffer, &opp_frontier);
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
                
                if o_origin_r < 0 || o_origin_c < 0 
                    || o_origin_r >= self.field_height as i32 
                    || o_origin_c >= self.field_width as i32 {
                    continue;
                }
                
                if opp_seen.contains(&(o_origin_r, o_origin_c)) {
                    continue;
                }
                opp_seen.insert((o_origin_r, o_origin_c));
                
                if self.can_place_piece_fast_for_opponent(buffer, piece, o_origin_r, o_origin_c) {
                    let opp_score = self.evaluate_placement_for_opponent(buffer, piece, o_origin_r, o_origin_c, 
                                                                         filled_ratio, is_large, is_far,
                                                                         buffer_dist_me, buffer_dist_opp);
                    opp_candidates.push(opp_score);
                }
            }
        }
        
        opp_candidates.into_iter().max().unwrap_or(0)
    }
    
    fn build_frontier(&self) -> Vec<(usize, usize)> {
        let mut frontier = Vec::new();
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.field[r][c] != Cell::Empty {
                    continue;
                }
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
            if r < 0 || c < 0 || r >= self.field_height as i32 || c >= self.field_width as i32 {
                return false;
            }
            let cell = self.field[r as usize][c as usize];
            if self.is_opponent_cell(cell) {
                return false;
            }
            if self.is_my_cell(cell) {
                overlaps += 1;
                if overlaps > 1 {
                    return false;
                }
            }
        }
        overlaps == 1
    }
    
    pub fn voronoi_delta_band(&self, buffer: &[Vec<Cell>], new_my_seeds: &[(usize, usize)], radius: i16, 
                          dist_me: &[Vec<i16>], dist_opp: &[Vec<i16>]) -> i32 {
        let mut visited_me = vec![vec![false; self.field_width]; self.field_height];
        let mut visited_opp = vec![vec![false; self.field_width]; self.field_height];
        let mut queue = VecDeque::new();
        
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
    
    pub fn reachable_count_from_frontier(&self, buffer: &[Vec<Cell>], seeds: &[(usize, usize)]) -> usize {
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
    
    pub fn build_frontier_for_opponent(&self, buffer: &[Vec<Cell>]) -> Vec<(usize, usize)> {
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
}

impl GameState {
    pub fn evaluate_placement_fast(&self, piece: &Piece, origin_r: i32, origin_c: i32, filled_ratio: f64, is_large: bool, is_far: bool,
                               buffer: &[Vec<Cell>], buffer_dist_me: &[Vec<i16>], buffer_dist_opp: &[Vec<i16>]) -> i32 {
        let mut claim_score = 0;
        let mut pressure = 0;
        let mut safety = 0;
        let mut center = 0;
        let mut contact_with_opp_walls = 0;
        let mut geodesic_toward = 0;
        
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
                if filled_ratio < 0.4 {
                    (100, 40, 25, 0, 0, 0, 0, 0, 0)
                } else if filled_ratio < 0.7 {
                    (100, 35, 20, 0, 1, 0, 0, -12, 0)
                } else {
                    (100, 30, 15, 0, 2, 0, 0, -20, 0)
                }
            };
        
        w_claim * claim_score + w_liberties * frontier_liberties + w_pressure * pressure
            + w_center * center + w_safety * safety + w_vor * vor_delta
            + w_geodesic_toward * geodesic_toward + w_contact * contact_with_opp_walls
            + w_seal * seal_risk - 5 * self_fragmentation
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
    
    pub fn evaluate_placement_for_opponent(&self, buffer: &[Vec<Cell>], piece: &Piece, origin_r: i32, origin_c: i32, 
                                       filled_ratio: f64, is_large: bool, is_far: bool,
                                       buffer_dist_me: &[Vec<i16>], _buffer_dist_opp: &[Vec<i16>]) -> i32 {
        let mut claim_score = 0;
        let mut pressure = 0;
        let mut center = 0;
        let mut liberties_count = 0;
        let mut lib_set = HashSet::new();
        
        for &(dr, dc) in &piece.ones {
            let r = origin_r + dr;
            let c = origin_c + dc;
            let ru = r as usize;
            let cu = c as usize;
            
            if buffer[ru][cu] == Cell::Empty {
                claim_score += 1;
            }
            
            let dme = buffer_dist_me[ru][cu];
            if dme < i16::MAX {
                pressure += (16 - dme as i32).max(0);
            }
            center += self.center_heat[ru][cu];
            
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
